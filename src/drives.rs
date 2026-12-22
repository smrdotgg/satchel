//! The Drives ("This PC" on Windows) view: mounted disks and volumes with live usage bars.
//!
//! - **Windows:** every logical drive (`GetLogicalDrives`), with its type (`GetDriveTypeW`),
//!   volume label and file system (`GetVolumeInformationW`, skipped for network drives so a
//!   disconnected share never hangs), named as Explorer names them ("Local Disk (C:)",
//!   "Data (D:)", "Removable Disk (E:)"). Opened by default on Windows when no folder is given.
//! - **macOS:** the startup disk (`/`, named from `/Volumes`'s link to `/`, else "Macintosh HD")
//!   and mounted volumes in `/Volumes`.
//! - **Linux:** the root file system (`/`) plus user mounts (`/media`, `/run/media`, `/mnt`)
//!   and other local block-device mounts from `/proc/self/mounts`.
//!
//! **No caching, no polling.** Drives and their space are read fresh whenever the view opens or
//! refreshes (`⌘R`, or an OS mount/device event), never stored. Space queries run off the UI
//! thread through [`crate::volinfo::ask_drives`] (sharing the app's 4-thread volume pool, below
//! normal priority, skipping network drives) so first paint never waits and a slow or spun-down
//! disk never blocks the UI or other drives. Leaving the view cancels pending space answers.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::fs::{self, DiskSpace};
use crate::volinfo::{self, DrivesInbox};
use crate::volumes::Volume;

/// Sentinel path identifying the Drives / This PC view. Contains a NUL byte so it can never
/// collide with any real filesystem path on macOS, Windows or Linux, and any accidental OS call
/// on it fails immediately with `InvalidInput`.
pub const SENTINEL: &str = "\0satchel:drives";

/// Platform-appropriate title ("This PC" on Windows, "Drives" elsewhere).
pub const TITLE: &str = if cfg!(windows) { "This PC" } else { "Drives" };

/// Used-space fraction at or above which a drive's usage bar turns red (90%, matching Windows
/// Explorer's low-space warning threshold).
pub const LOW_SPACE_THRESHOLD: f32 = 0.90;

/// Returns the sentinel [`PathBuf`] for the Drives view.
pub fn path() -> PathBuf {
    PathBuf::from(SENTINEL)
}

/// True when `p` is the Drives view sentinel.
pub fn is_drives(p: &Path) -> bool {
    p == Path::new(SENTINEL)
}

/// True when a `start_folder` value in `settings.json` names the Drives view.
pub fn is_setting(s: &str) -> bool {
    matches!(s.trim().to_ascii_lowercase().as_str(), "drives" | "this_pc" | "this-pc" | "this pc" | "computer")
}

/// Broad kind of drive, for its icon, default name and whether space is queried automatically.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriveKind {
    Fixed,
    Removable,
    Optical,
    Network,
    RamDisk,
    Other,
}

/// One disk or mounted volume shown in the Drives view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drive {
    /// Display name, e.g. `"Local Disk (C:)"`, `"Windows (C:)"`, `"Macintosh HD"`, `"Root (/)"`.
    pub name: String,
    /// Lowercased name for instant filtering.
    pub lower: String,
    /// Root path opened when the drive is activated (`C:\`, `/`, `/Volumes/USB`, `/mnt/data`).
    pub path: PathBuf,
    pub kind: DriveKind,
    /// File system name when cheaply available (e.g. `"NTFS"`, `"ext4"`).
    pub fs_type: Option<String>,
    /// Total and free bytes once read; `None` while loading, unavailable, or skipped (network).
    pub space: Option<DiskSpace>,
    /// Whether the space query has finished (or was intentionally skipped, e.g. network drives).
    pub space_known: bool,
    /// Whether Eject is offered for this drive.
    pub eject: bool,
    /// Linux block device (`/dev/sdb1`), for `udisksctl`.
    pub device: Option<String>,
    /// Volume identity read with the list for ejectable drives (`volumes::identity`).
    pub id: Option<String>,
}

impl Drive {
    /// True when space is known and usage is at or above [`LOW_SPACE_THRESHOLD`] (red bar).
    pub fn is_low_space(&self) -> bool {
        self.space.is_some_and(|s| s.total > 0 && s.used_fraction() >= LOW_SPACE_THRESHOLD)
    }

    /// Fraction of capacity used (`0.0..=1.0`), when total capacity is known and non-zero.
    pub fn used_fraction(&self) -> Option<f32> {
        self.space.filter(|s| s.total > 0).map(DiskSpace::used_fraction)
    }

    /// Human-readable space line under the bar, matching Windows Explorer ("120 GB free of 500 GB").
    pub fn space_text(&self) -> String {
        if let Some(s) = self.space
            && s.total > 0
        {
            return format!("{} free of {}", fs::fmt_size(s.free), fs::fmt_size(s.total));
        }
        if self.kind == DriveKind::Network {
            return "Network drive".into();
        }
        if !self.space_known {
            return String::new();
        }
        if self.kind == DriveKind::Optical {
            return "No disc inserted".into();
        }
        "Space unavailable".into()
    }

    /// Short subtitle for the drive when its path isn't already in its name (e.g. `/mnt/local`).
    pub fn subtitle(&self) -> Option<String> {
        if cfg!(windows) {
            return self.fs_type.clone();
        }
        let p = self.path.to_string_lossy();
        if self.name.contains(p.as_ref()) { self.fs_type.clone() } else { Some(p.into_owned()) }
    }

    /// Converts to a [`Volume`] for `State::eject`.
    pub fn to_volume(&self) -> Volume {
        Volume { name: self.name.clone(), path: self.path.clone(), eject: self.eject, device: self.device.clone(), id: self.id.clone() }
    }
}

/// Live state of a pane showing the Drives view.
pub struct Drives {
    pub items: Vec<Drive>,
    /// Indices into `items` passing the current filter.
    pub visible: Vec<usize>,
    /// The cursor, an index into `visible`: the selected drive, unless `none`.
    pub sel: usize,
    /// Nothing is selected (a click in empty space). The cursor stays, for the arrow keys.
    pub none: bool,
    /// Where asynchronous per-drive space queries land.
    pub inbox: Arc<DrivesInbox>,
}

impl Drop for Drives {
    fn drop(&mut self) {
        self.inbox.forget();
    }
}

impl Drives {
    pub fn new(items: Vec<Drive>, waker: Option<rune::Waker>) -> Drives {
        let inbox = Arc::new(DrivesInbox::default());
        if let Some(w) = waker {
            inbox.set_waker(w);
        }
        let visible = (0..items.len()).collect();
        Drives { items, visible, sel: 0, none: false, inbox }
    }

    /// Starts non-blocking space queries for every non-network drive in `items`.
    pub fn ask_spaces(&mut self) {
        let mut paths = Vec::new();
        for d in &mut self.items {
            if d.kind == DriveKind::Network {
                d.space = None;
                d.space_known = true;
            } else {
                d.space_known = false;
                paths.push(d.path.clone());
            }
        }
        if paths.is_empty() {
            self.inbox.forget();
        } else {
            volinfo::ask_drives(&self.inbox, paths);
        }
    }

    /// Lands any space answers that arrived since the last poll. True when anything changed.
    pub fn poll_spaces(&mut self) -> bool {
        let answers = self.inbox.take_all();
        if answers.is_empty() {
            return false;
        }
        let mut changed = false;
        for (path, space) in answers {
            for d in &mut self.items {
                if d.path == path && (!d.space_known || d.space != space) {
                    d.space = space;
                    d.space_known = true;
                    changed = true;
                }
            }
        }
        changed
    }

    /// True while any drive is still waiting for its space query to answer.
    #[cfg(test)]
    pub fn spaces_pending(&self) -> bool {
        self.items.iter().any(|d| !d.space_known)
    }

    /// The selected drive, if any.
    pub fn selected(&self) -> Option<&Drive> {
        self.visible.get(self.sel).filter(|_| !self.none).and_then(|&i| self.items.get(i))
    }

    /// Filters visible drives by `query` (case-insensitive substring match on name or path),
    /// keeping selection on `keep` (a drive's path) when it still matches. With nothing selected,
    /// only a query selects a drive: clearing one, or a refresh, doesn't.
    pub fn refilter(&mut self, query: &str, keep: Option<&Path>) {
        let q = query.trim().to_lowercase();
        self.visible = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, d)| q.is_empty() || d.lower.contains(&q) || d.path.to_string_lossy().to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect();
        let by_path = keep.and_then(|k| self.visible.iter().position(|&i| self.items[i].path == k));
        let by_prefix = || (!q.is_empty()).then(|| self.visible.iter().position(|&i| self.items[i].lower.starts_with(&q))).flatten();
        self.none &= q.is_empty() && by_path.is_none();
        self.sel = by_path.or_else(by_prefix).unwrap_or(0);
    }

    pub fn select(&mut self, i: usize) {
        if !self.visible.is_empty() {
            self.sel = i.min(self.visible.len() - 1);
            self.none = false;
        }
    }

    /// Selects nothing.
    pub fn deselect(&mut self) {
        self.none = true;
    }

    pub fn step(&mut self, cols: usize, dx: isize, dy: isize) {
        if self.visible.is_empty() {
            return;
        }
        self.select(crate::grid::step(self.sel, cols.max(1), self.visible.len(), dx, dy));
    }
}

/// Lists the drives on this machine. Touches the OS/disk: call on a worker.
pub fn list() -> Vec<Drive> {
    #[cfg(windows)]
    let mut v = win::list();
    #[cfg(target_os = "macos")]
    let mut v = mac_list();
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut v = linux_list();
    for d in v.iter_mut().filter(|d| d.eject && d.id.is_none()) {
        d.id = crate::volumes::identity(&d.path);
    }
    v
}

// ---- Windows ------------------------------------------------------------------------------

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub const DRIVE_REMOVABLE: u32 = 2;
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub const DRIVE_FIXED: u32 = 3;
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub const DRIVE_REMOTE: u32 = 4;
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub const DRIVE_CDROM: u32 = 5;
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub const DRIVE_RAMDISK: u32 = 6;

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub fn windows_drive_kind(raw: u32) -> DriveKind {
    match raw {
        DRIVE_FIXED => DriveKind::Fixed,
        DRIVE_REMOVABLE => DriveKind::Removable,
        DRIVE_CDROM => DriveKind::Optical,
        DRIVE_REMOTE => DriveKind::Network,
        DRIVE_RAMDISK => DriveKind::RamDisk,
        _ => DriveKind::Other,
    }
}

/// Formats a Windows drive's display name as Explorer does: `"{label} (C:)"` when labeled,
/// else `"Local Disk (C:)"`, `"Removable Disk (E:)"`, `"CD/DVD Drive (F:)"`, `"Network Drive (Z:)"`.
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub fn windows_drive_name(letter: char, kind: DriveKind, label: Option<&str>) -> String {
    if let Some(s) = label.map(str::trim).filter(|s| !s.is_empty()) {
        return format!("{s} ({letter}:)");
    }
    let fallback = match kind {
        DriveKind::Fixed => "Local Disk",
        DriveKind::Removable => "Removable Disk",
        DriveKind::Optical => "CD/DVD Drive",
        DriveKind::Network => "Network Drive",
        DriveKind::RamDisk => "RAM Disk",
        DriveKind::Other => "Drive",
    };
    format!("{fallback} ({letter}:)")
}

/// Pure Windows drive builder, tested on every platform.
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub fn from_windows_drives(
    mask: u32,
    raw_kind: impl Fn(char) -> u32,
    info: impl Fn(char, DriveKind) -> (Option<String>, Option<String>),
) -> Vec<Drive> {
    ('A'..='Z')
        .enumerate()
        .filter(|(i, _)| mask & (1 << i) != 0)
        .map(|(_, letter)| {
            let kind = windows_drive_kind(raw_kind(letter));
            let (label, fs_type) = if kind == DriveKind::Network { (None, None) } else { info(letter, kind) };
            let name = windows_drive_name(letter, kind, label.as_deref());
            let lower = name.to_lowercase();
            Drive {
                name,
                lower,
                path: PathBuf::from(format!("{letter}:\\")),
                kind,
                fs_type: fs_type.filter(|s| !s.trim().is_empty()),
                space: None,
                space_known: kind == DriveKind::Network,
                eject: matches!(kind, DriveKind::Removable | DriveKind::Optical),
                device: None,
                id: None,
            }
        })
        .collect()
}

#[cfg(windows)]
mod win {
    use super::{Drive, from_windows_drives};
    use crate::ffi::wide;
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};

    pub fn list() -> Vec<Drive> {
        // Avoid "Please insert a disk" system dialogs for empty card readers or optical drives.
        // SAFETY: sets this thread's error mode only; old mode is not needed.
        unsafe {
            windows_sys::Win32::System::Diagnostics::Debug::SetThreadErrorMode(
                windows_sys::Win32::System::Diagnostics::Debug::SEM_FAILCRITICALERRORS,
                std::ptr::null_mut(),
            )
        };
        // SAFETY: takes no arguments and returns a drive bitmask.
        let mask = unsafe { GetLogicalDrives() };
        from_windows_drives(
            mask,
            // SAFETY: NUL-terminated root path.
            |l| unsafe { GetDriveTypeW(wide(format!("{l}:\\")).as_ptr()) },
            |l, _| {
                let mut label = [0u16; 261];
                let mut fs_name = [0u16; 64];
                // SAFETY: NUL-terminated root path and valid output buffers of the given lengths.
                let ok = unsafe {
                    GetVolumeInformationW(
                        wide(format!("{l}:\\")).as_ptr(),
                        label.as_mut_ptr(),
                        label.len() as u32,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        fs_name.as_mut_ptr(),
                        fs_name.len() as u32,
                    )
                };
                if ok == 0 {
                    return (None, None);
                }
                let to_str = |buf: &[u16]| {
                    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                    let s = String::from_utf16_lossy(&buf[..n]);
                    (!s.trim().is_empty()).then_some(s)
                };
                (to_str(&label), to_str(&fs_name))
            },
        )
    }
}

// ---- macOS --------------------------------------------------------------------------------

/// Builds macOS's Drives list from the boot volume name and mounted `/Volumes` entries.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
pub fn from_mac_volumes(boot_name: Option<String>, mounted: Vec<Volume>) -> Vec<Drive> {
    let boot = boot_name.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "Macintosh HD".into());
    let mut out = vec![Drive {
        lower: boot.to_lowercase(),
        name: boot,
        path: PathBuf::from("/"),
        kind: DriveKind::Fixed,
        fs_type: None,
        space: None,
        space_known: false,
        eject: false,
        device: None,
        id: None,
    }];
    for v in mounted {
        let lower = v.name.to_lowercase();
        out.push(Drive {
            name: v.name,
            lower,
            path: v.path,
            kind: DriveKind::Removable,
            fs_type: None,
            space: None,
            space_known: false,
            eject: v.eject,
            device: v.device,
            id: v.id,
        });
    }
    out
}

#[cfg(target_os = "macos")]
fn mac_list() -> Vec<Drive> {
    let boot_name = std::fs::read_dir("/Volumes").ok().and_then(|rd| {
        rd.flatten().find_map(|de| {
            let link = de.file_type().ok()?.is_symlink();
            (link && std::fs::read_link(de.path()).is_ok_and(|t| t == Path::new("/")))
                .then(|| de.file_name().to_string_lossy().into_owned())
        })
    });
    let mounted = crate::volumes::list();
    from_mac_volumes(boot_name, mounted)
}

// ---- Linux --------------------------------------------------------------------------------

#[cfg_attr(not(any(all(unix, not(target_os = "macos")), test)), allow(dead_code))]
const LINUX_NET_FS: &[&str] = &["nfs", "nfs4", "cifs", "smb3", "smbfs", "sshfs", "fuse.sshfs", "davfs", "9p", "glusterfs", "ceph"];

#[cfg_attr(not(any(all(unix, not(target_os = "macos")), test)), allow(dead_code))]
const LINUX_SKIP_PREFIXES: &[&str] =
    &["/boot", "/dev", "/etc", "/lib", "/proc", "/run", "/snap", "/sys", "/usr", "/var/lib/containerd", "/var/lib/docker", "/var/snap"];

#[cfg_attr(not(any(all(unix, not(target_os = "macos")), test)), allow(dead_code))]
const LINUX_PSEUDO_FS: &[&str] = &[
    "autofs",
    "binfmt_misc",
    "bpf",
    "cgroup",
    "cgroup2",
    "configfs",
    "debugfs",
    "devpts",
    "devtmpfs",
    "efivarfs",
    "fusectl",
    "hugetlbfs",
    "mqueue",
    "nsfs",
    "overlay",
    "proc",
    "pstore",
    "securityfs",
    "squashfs",
    "sysfs",
    "tmpfs",
    "tracefs",
];

/// Builds Linux's Drives list from `/proc/self/mounts` text: `/` first, then user mounts
/// (`/media`, `/run/media`, `/mnt`) and any other real local block-device mounts.
#[cfg_attr(not(any(all(unix, not(target_os = "macos")), test)), allow(dead_code))]
pub fn from_linux_mounts(text: &str, user: &str) -> Vec<Drive> {
    let mut out: Vec<Drive> = Vec::new();
    let mut root_dev: Option<String> = None;
    let mut root_fs: Option<String> = None;
    // Track extra local block-device mounts not under /media or /mnt.
    let mut extra: Vec<(PathBuf, String, Option<String>, Option<String>)> = Vec::new();
    let mut fs_by_path: std::collections::HashMap<PathBuf, String> = std::collections::HashMap::new();

    for line in text.lines() {
        let mut f = line.split_whitespace();
        let (Some(dev_raw), Some(at_raw), Some(fs_kind)) = (f.next(), f.next(), f.next()) else { continue };
        let path_bytes = crate::mounts::unescape_bytes(at_raw);
        #[cfg(unix)]
        let path = PathBuf::from(<std::ffi::OsString as std::os::unix::ffi::OsStringExt>::from_vec(path_bytes));
        #[cfg(not(unix))]
        let path = PathBuf::from(String::from_utf8_lossy(&path_bytes).into_owned());
        let dev = crate::volumes::unescape_mount(dev_raw);
        fs_by_path.insert(path.clone(), fs_kind.to_string());

        if path == Path::new("/") {
            root_dev = dev;
            root_fs = Some(fs_kind.to_string());
            continue;
        }
        if LINUX_PSEUDO_FS.contains(&fs_kind) {
            continue;
        }
        let is_block = dev.as_deref().is_some_and(|d| d.starts_with("/dev/") && !d.starts_with("/dev/loop"));
        if !is_block {
            continue;
        }
        let p_str = path.to_string_lossy();
        if LINUX_SKIP_PREFIXES.iter().any(|pre| p_str == *pre || p_str.starts_with(&format!("{pre}/"))) {
            continue;
        }
        // User mounts under /media, /run/media, /mnt are handled by volumes::from_mounts below.
        if p_str.starts_with("/media/") || p_str.starts_with("/run/media/") || p_str.starts_with("/mnt/") {
            continue;
        }
        extra.retain(|(p, _, _, _)| *p != path);
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p_str.into_owned());
        extra.push((path, name, dev, Some(fs_kind.to_string())));
    }

    // Root filesystem first.
    let root_name = "Root (/)".to_string();
    out.push(Drive {
        lower: root_name.to_lowercase(),
        name: root_name,
        path: PathBuf::from("/"),
        kind: DriveKind::Fixed,
        fs_type: root_fs,
        space: None,
        space_known: false,
        eject: false,
        device: root_dev.clone(),
        id: None,
    });

    // User mounts from /media, /run/media, /mnt.
    for v in crate::volumes::from_mounts(text, user) {
        let fs_kind = fs_by_path.get(&v.path).cloned();
        let kind = if fs_kind.as_deref().is_some_and(|k| LINUX_NET_FS.contains(&k)) {
            DriveKind::Network
        } else if fs_kind.as_deref() == Some("iso9660") || fs_kind.as_deref() == Some("udf") {
            DriveKind::Optical
        } else if v.eject {
            DriveKind::Removable
        } else {
            DriveKind::Fixed
        };
        let lower = v.name.to_lowercase();
        out.push(Drive {
            name: v.name,
            lower,
            path: v.path,
            kind,
            fs_type: fs_kind,
            space: None,
            space_known: kind == DriveKind::Network,
            eject: v.eject,
            device: v.device,
            id: v.id,
        });
    }

    // Other real local block-device partitions (e.g. separate /home or /data), skipping bind
    // mounts of the root device.
    for (path, name, dev, fs_type) in extra {
        if dev.is_some() && dev == root_dev {
            continue;
        }
        if out.iter().any(|d| d.path == path) {
            continue;
        }
        let lower = name.to_lowercase();
        out.push(Drive {
            name,
            lower,
            path,
            kind: DriveKind::Fixed,
            fs_type,
            space: None,
            space_known: false,
            eject: false,
            device: dev,
            id: None,
        });
    }

    out
}

#[cfg(all(unix, not(target_os = "macos")))]
fn linux_list() -> Vec<Drive> {
    let user = std::env::var("USER")
        .ok()
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| fs::home().file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
    match std::fs::read_to_string("/proc/self/mounts") {
        Ok(text) => from_linux_mounts(&text, &user),
        Err(_) => from_linux_mounts("", &user),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_drives_name_unlabeled_and_labeled_like_explorer() {
        // C (fixed unlabeled), D (fixed labeled), E (removable unlabeled), F (optical), Z (network)
        let mask = (1 << 2) | (1 << 3) | (1 << 4) | (1 << 5) | (1 << 25);
        let kind = |l: char| match l {
            'C' | 'D' => DRIVE_FIXED,
            'E' => DRIVE_REMOVABLE,
            'F' => DRIVE_CDROM,
            'Z' => DRIVE_REMOTE,
            _ => 0,
        };
        let info = |l: char, _k: DriveKind| match l {
            'C' => (None, Some("NTFS".into())),
            'D' => (Some("Games".into()), Some("NTFS".into())),
            'E' => (Some("  ".into()), Some("exFAT".into())),
            'F' => (None, None),
            _ => panic!("network drive should never have GetVolumeInformation called"),
        };
        let drives = from_windows_drives(mask, kind, info);
        let summary: Vec<(&str, &str, DriveKind, bool, bool)> =
            drives.iter().map(|d| (d.name.as_str(), d.path.to_str().unwrap(), d.kind, d.eject, d.space_known)).collect();
        assert_eq!(
            summary,
            [
                ("Local Disk (C:)", "C:\\", DriveKind::Fixed, false, false),
                ("Games (D:)", "D:\\", DriveKind::Fixed, false, false),
                ("Removable Disk (E:)", "E:\\", DriveKind::Removable, true, false),
                ("CD/DVD Drive (F:)", "F:\\", DriveKind::Optical, true, false),
                ("Network Drive (Z:)", "Z:\\", DriveKind::Network, false, true),
            ]
        );
        assert_eq!(drives[0].fs_type.as_deref(), Some("NTFS"));
        assert_eq!(drives[4].space_text(), "Network drive");
    }

    #[test]
    fn low_space_threshold_switches_at_ninety_percent() {
        let mk = |total: u64, free: u64| Drive {
            name: "Local Disk (C:)".into(),
            lower: "local disk (c:)".into(),
            path: PathBuf::from(r"C:\"),
            kind: DriveKind::Fixed,
            fs_type: Some("NTFS".into()),
            space: Some(DiskSpace { total, free }),
            space_known: true,
            eject: false,
            device: None,
            id: None,
        };
        let ok = mk(1000, 101); // 89.9% used -> blue
        assert!(!ok.is_low_space());
        assert!(ok.used_fraction().unwrap() < LOW_SPACE_THRESHOLD);

        let edge = mk(1000, 100); // 90.0% used -> red
        assert!(edge.is_low_space());
        assert!(edge.used_fraction().unwrap() >= LOW_SPACE_THRESHOLD);

        let full = mk(500_000_000_000, 20_000_000_000); // 96% used -> red
        assert!(full.is_low_space());
        assert_eq!(full.space_text(), "20 GB free of 500 GB");

        let empty_cap = mk(0, 0);
        assert!(!empty_cap.is_low_space());
        assert_eq!(empty_cap.used_fraction(), None);
    }

    #[test]
    fn linux_mounts_include_root_user_mounts_and_extra_partitions() {
        let mounts = "\
sysfs /sys sysfs rw 0 0
proc /proc proc rw 0 0
/dev/nvme1n1p2 / ext4 rw 0 0
/dev/nvme1n1p16 /boot ext4 rw 0 0
/dev/nvme1n1p15 /boot/efi vfat rw 0 0
/dev/nvme0n1 /mnt/local ext4 rw 0 0
/dev/sdb1 /media/smr/USB\\040Stick vfat rw 0 0
nas:/export /mnt/nas nfs4 rw 0 0
/dev/nvme2n1p1 /data xfs rw 0 0
/dev/nvme1n1p2 /var/bind ext4 rw 0 0
/dev/loop0 /snap/core/1 squashfs ro 0 0
";
        let drives = from_linux_mounts(mounts, "smr");
        let got: Vec<(&str, &str, DriveKind, bool)> =
            drives.iter().map(|d| (d.name.as_str(), d.path.to_str().unwrap(), d.kind, d.eject)).collect();
        assert_eq!(
            got,
            [
                ("Root (/)", "/", DriveKind::Fixed, false),
                ("local", "/mnt/local", DriveKind::Fixed, false),
                ("USB Stick", "/media/smr/USB Stick", DriveKind::Removable, true),
                ("nas", "/mnt/nas", DriveKind::Network, false),
                ("data", "/data", DriveKind::Fixed, false),
            ]
        );
    }

    #[test]
    fn mac_volumes_put_startup_disk_first() {
        let mounted = vec![Volume { name: "Backup".into(), path: "/Volumes/Backup".into(), eject: true, device: None, id: None }];
        let drives = from_mac_volumes(Some("Macintosh HD".into()), mounted);
        assert_eq!(drives.len(), 2);
        assert_eq!((drives[0].name.as_str(), drives[0].path.as_os_str(), drives[0].eject), ("Macintosh HD", "/".as_ref(), false));
        assert_eq!((drives[1].name.as_str(), drives[1].path.as_os_str(), drives[1].eject), ("Backup", "/Volumes/Backup".as_ref(), true));
    }

    #[test]
    fn drives_filter_and_navigation() {
        let items = from_windows_drives(
            (1 << 2) | (1 << 3) | (1 << 4),
            |_| DRIVE_FIXED,
            |l, _| match l {
                'D' => (Some("Data".into()), None),
                'E' => (Some("Backup".into()), None),
                _ => (None, None),
            },
        );
        let mut d = Drives::new(items, None);
        assert_eq!(d.visible.len(), 3);
        assert_eq!(d.selected().unwrap().name, "Local Disk (C:)");
        d.step(2, 1, 0);
        assert_eq!(d.selected().unwrap().name, "Data (D:)");
        d.refilter("back", None);
        assert_eq!(d.visible.len(), 1);
        assert_eq!(d.selected().unwrap().name, "Backup (E:)");
        d.refilter("", Some(Path::new(r"E:\")));
        assert_eq!(d.visible.len(), 3);
        assert_eq!(d.selected().unwrap().name, "Backup (E:)");
    }

    #[test]
    fn drives_deselect_until_something_selects_again() {
        let mut d = Drives::new(from_windows_drives((1 << 2) | (1 << 3) | (1 << 4), |_| DRIVE_FIXED, |_, _| (None, None)), None);
        let name = |d: &Drives| d.selected().map(|x| x.name.clone());
        d.select(1);
        d.deselect();
        assert_eq!(name(&d), None);
        // The arrows carry on from the cursor.
        d.step(3, 1, 0);
        assert_eq!(name(&d).as_deref(), Some("Local Disk (E:)"));
        // At the edge, where the cursor can't move, an arrow still selects.
        d.deselect();
        d.step(3, 1, 0);
        assert_eq!(name(&d).as_deref(), Some("Local Disk (E:)"));
        // Nothing stays nothing without a query; a query selects its match, and clearing it
        // keeps that.
        d.deselect();
        d.refilter("", None);
        assert_eq!(name(&d), None);
        d.refilter("d:", None);
        assert_eq!(name(&d).as_deref(), Some("Local Disk (D:)"));
        d.refilter("", Some(Path::new(r"D:\")));
        assert_eq!(name(&d).as_deref(), Some("Local Disk (D:)"));
    }

    #[test]
    fn sentinel_is_never_a_real_path_and_settings_match() {
        let p = path();
        assert!(is_drives(&p));
        assert!(!p.is_absolute());
        assert!(!p.is_dir());
        assert!(p.parent().is_none_or(|parent| parent.as_os_str().is_empty()));
        assert!(p.to_str().is_some_and(|s| s.contains('\0')));
        assert!(is_setting("drives") && is_setting("This PC") && is_setting("this_pc") && is_setting("computer"));
        assert!(!is_setting("~") && !is_setting("/"));
    }
}

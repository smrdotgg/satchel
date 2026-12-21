//! In-app updates: check GitHub Releases on demand, show the current and latest versions,
//! download the platform package over HTTPS with progress, verify and extract it with Satchel's
//! own archive reader, atomically swap the app on disk, and restart.
//!
//! **NORTHSTAR compliant:**
//! - **No polling, no startup cost:** nothing runs on a timer or at cold start. Network and
//!   disk work start only when the user clicks the version badge or runs "Check for Updates…".
//! - **No caching:** every check queries GitHub Releases fresh; downloaded archives live in a
//!   temporary folder only during installation and are removed immediately after.
//! - **Safe & atomic:** never overwrites silently. Requires explicit user click to install,
//!   stages the new binary beside the running one, swaps with rollback on error, and cleans up
//!   Windows' `satchel.exe.old` on the next launch (off the UI thread).

use std::cmp::Ordering;
use std::io::{self, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender};

use rune::{Key, KeyEvent, Tx};

use crate::app::State;
use crate::fs;

/// GitHub Releases API endpoint for `smrdotgg/satchel` (includes pre-releases, newest first).
pub const RELEASES_API: &str = "https://api.github.com/repos/smrdotgg/satchel/releases?per_page=10";
/// Human-facing releases page opened by "Open Releases" / "Release Notes".
pub const RELEASES_PAGE: &str = "https://github.com/smrdotgg/satchel/releases";

/// This build's version string (from `SATCHEL_BUILD_VERSION` when set, else `Cargo.toml`).
pub fn current_version() -> &'static str {
    option_env!("SATCHEL_BUILD_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}

// ---- SemVer -------------------------------------------------------------------------------

/// Parsed Semantic Version (`major.minor.patch[-pre.1.2]`), ignoring `+build` metadata per
/// SemVer 2.0.0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre: Vec<PreId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreId {
    Num(u64),
    Text(String),
}

impl Ord for PreId {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (PreId::Num(a), PreId::Num(b)) => a.cmp(b),
            (PreId::Num(_), PreId::Text(_)) => Ordering::Less,
            (PreId::Text(_), PreId::Num(_)) => Ordering::Greater,
            (PreId::Text(a), PreId::Text(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for PreId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch).cmp(&(other.major, other.minor, other.patch)).then_with(|| {
            match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                // A release without pre-release identifiers has higher precedence than one with them.
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => self.pre.cmp(&other.pre),
            }
        })
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl SemVer {
    /// Parses `"v0.1.0-alpha.8"` or `"0.2.3+meta"`. Returns `None` for non-version tags.
    pub fn parse(raw: &str) -> Option<SemVer> {
        let s = raw.trim();
        let s = s.strip_prefix('v').or_else(|| s.strip_prefix('V')).unwrap_or(s);
        let s = s.split('+').next()?;
        let (core, pre_str) = match s.split_once('-') {
            Some((c, p)) => (c, Some(p)),
            None => (s, None),
        };
        let mut parts = core.split('.');
        let major = parts.next()?.parse::<u64>().ok()?;
        let minor = parts.next()?.parse::<u64>().ok()?;
        let patch = parts.next().map_or(Some(0), |p| p.parse::<u64>().ok())?;
        if parts.next().is_some() {
            return None;
        }
        let pre = match pre_str {
            None => Vec::new(),
            Some(p) => {
                if p.is_empty() {
                    return None;
                }
                p.split('.')
                    .map(|id| match id.parse::<u64>() {
                        Ok(n) => PreId::Num(n),
                        Err(_) => PreId::Text(id.to_string()),
                    })
                    .collect()
            }
        };
        Some(SemVer { major, minor, patch, pre })
    }
}

// ---- Release metadata & matching ----------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub tag: String,
    pub name: String,
    pub html_url: String,
    pub body: String,
    pub draft: bool,
    pub prerelease: bool,
    pub published_at: String,
    pub assets: Vec<Asset>,
}

/// Platform target for picking the right release package.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub os: &'static str,
    pub arch: &'static str,
}

impl Target {
    pub fn current() -> Target {
        let os = if cfg!(windows) {
            "windows"
        } else if cfg!(target_os = "macos") {
            "macos"
        } else {
            "linux"
        };
        let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { "x86_64" };
        Target { os, arch }
    }

    /// Whether release asset `name` is the package for this platform.
    pub fn matches_asset(self, name: &str) -> bool {
        let lower = name.to_ascii_lowercase();
        match self.os {
            "windows" => lower.ends_with(&format!("-windows-{}.zip", self.arch)),
            "macos" => lower.ends_with("-macos-universal.zip") || lower.ends_with(&format!("-macos-{}.zip", self.arch)),
            "linux" => lower.ends_with(&format!("-linux-{}.tar.gz", self.arch)),
            _ => false,
        }
    }
}

/// An available update picked for this platform.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AvailableRelease {
    pub version: String,
    pub tag: String,
    pub title: String,
    pub html_url: String,
    pub notes: String,
    pub prerelease: bool,
    pub published: String,
    pub asset: Option<Asset>,
}

/// Result of checking GitHub Releases against `current`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckOutcome {
    UpToDate { latest: Option<String>, url: String },
    Available(AvailableRelease),
}

/// Selects the newest applicable release from `releases` for `current` and `target`.
pub fn pick_release(releases: &[Release], current: &str, include_prereleases: bool, target: Target) -> CheckOutcome {
    let cur = SemVer::parse(current).unwrap_or(SemVer { major: 0, minor: 0, patch: 0, pre: Vec::new() });
    let mut best: Option<(SemVer, &Release)> = None;
    for r in releases {
        if r.draft || (!include_prereleases && r.prerelease) {
            continue;
        }
        if !r.tag.starts_with('v') && !r.tag.starts_with('V') {
            continue;
        }
        let Some(ver) = SemVer::parse(&r.tag) else { continue };
        if best.as_ref().is_none_or(|(b, _)| ver > *b) {
            best = Some((ver, r));
        }
    }
    let Some((ver, rel)) = best else {
        return CheckOutcome::UpToDate { latest: None, url: RELEASES_PAGE.into() };
    };
    let clean_ver = rel.tag.trim_start_matches(['v', 'V']).to_string();
    let url = if rel.html_url.starts_with("https://") { rel.html_url.clone() } else { RELEASES_PAGE.into() };
    if ver <= cur {
        return CheckOutcome::UpToDate { latest: Some(clean_ver), url };
    }
    let asset = rel.assets.iter().find(|a| target.matches_asset(&a.name) && is_safe_download_url(&a.url)).cloned();
    CheckOutcome::Available(AvailableRelease {
        version: clean_ver,
        tag: rel.tag.clone(),
        title: if rel.name.trim().is_empty() { rel.tag.clone() } else { rel.name.clone() },
        html_url: url,
        notes: trim_notes(&rel.body),
        prerelease: rel.prerelease,
        published: rel.published_at.split('T').next().unwrap_or("").to_string(),
        asset,
    })
}

/// Only HTTPS URLs on GitHub's release domains are accepted for downloads.
pub fn is_safe_download_url(url: &str) -> bool {
    url.starts_with("https://github.com/") || url.starts_with("https://objects.githubusercontent.com/")
}

fn trim_notes(body: &str) -> String {
    let lines: Vec<&str> = body.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()).take(10).collect();
    let mut s = lines.join("\n");
    if s.len() > 800 {
        let mut end = 800;
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        s.truncate(end);
        s.push('…');
    }
    s
}

// ---- Minimal zero-dependency JSON parser for GitHub Releases ------------------------------

#[derive(Debug, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(entries) => entries.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }
    fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }
    fn as_u64(&self) -> Option<u64> {
        match self {
            Json::Num(n) if *n >= 0.0 && n.is_finite() => Some(*n as u64),
            _ => None,
        }
    }
    fn as_arr(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(v) => Some(v.as_slice()),
            _ => None,
        }
    }
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Parser<'a> {
    fn skip_ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\r' | b'\n') {
            self.i += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > 64 {
            return Err("JSON nested too deeply".into());
        }
        self.skip_ws();
        match self.peek().ok_or("unexpected end of JSON")? {
            b'"' => self.string().map(Json::Str),
            b'{' => self.object(depth + 1),
            b'[' => self.array(depth + 1),
            b't' => self.lit(b"true", Json::Bool(true)),
            b'f' => self.lit(b"false", Json::Bool(false)),
            b'n' => self.lit(b"null", Json::Null),
            b'-' | b'0'..=b'9' => self.number(),
            c => Err(format!("unexpected byte 0x{c:02x} in JSON")),
        }
    }

    fn lit(&mut self, want: &[u8], out: Json) -> Result<Json, String> {
        if self.b.get(self.i..self.i + want.len()) == Some(want) {
            self.i += want.len();
            Ok(out)
        } else {
            Err("invalid JSON literal".into())
        }
    }

    fn number(&mut self) -> Result<Json, String> {
        let start = self.i;
        while self.i < self.b.len() && matches!(self.b[self.i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
            self.i += 1;
        }
        let s = std::str::from_utf8(&self.b[start..self.i]).map_err(|_| "invalid number")?;
        s.parse::<f64>().map(Json::Num).map_err(|_| "invalid number".into())
    }

    fn hex4(&mut self) -> Result<u16, String> {
        let slice = self.b.get(self.i..self.i + 4).ok_or("truncated \\u escape")?;
        self.i += 4;
        let s = std::str::from_utf8(slice).map_err(|_| "invalid \\u escape")?;
        u16::from_str_radix(s, 16).map_err(|_| "invalid \\u escape".into())
    }

    fn string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return Err("expected string".into());
        }
        self.i += 1;
        let mut out = String::new();
        while self.i < self.b.len() {
            let start = self.i;
            while self.i < self.b.len() && !matches!(self.b[self.i], b'"' | b'\\') {
                self.i += 1;
            }
            out.push_str(std::str::from_utf8(&self.b[start..self.i]).map_err(|_| "invalid UTF-8 in JSON string")?);
            match self.peek().ok_or("unterminated JSON string")? {
                b'"' => {
                    self.i += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.i += 1;
                    match self.peek().ok_or("unterminated escape")? {
                        b'"' => {
                            out.push('"');
                            self.i += 1;
                        }
                        b'\\' => {
                            out.push('\\');
                            self.i += 1;
                        }
                        b'/' => {
                            out.push('/');
                            self.i += 1;
                        }
                        b'b' => {
                            out.push('\x08');
                            self.i += 1;
                        }
                        b'f' => {
                            out.push('\x0c');
                            self.i += 1;
                        }
                        b'n' => {
                            out.push('\n');
                            self.i += 1;
                        }
                        b'r' => {
                            out.push('\r');
                            self.i += 1;
                        }
                        b't' => {
                            out.push('\t');
                            self.i += 1;
                        }
                        b'u' => {
                            self.i += 1;
                            let u = self.hex4()?;
                            if (0xD800..=0xDBFF).contains(&u) && self.b.get(self.i..self.i + 2) == Some(b"\\u") {
                                self.i += 2;
                                let lo = self.hex4()?;
                                if (0xDC00..=0xDFFF).contains(&lo) {
                                    let cp = 0x10000 + (((u as u32 - 0xD800) << 10) | (lo as u32 - 0xDC00));
                                    out.push(char::from_u32(cp).unwrap_or(char::REPLACEMENT_CHARACTER));
                                } else {
                                    out.push(char::REPLACEMENT_CHARACTER);
                                }
                            } else {
                                out.push(char::from_u32(u as u32).unwrap_or(char::REPLACEMENT_CHARACTER));
                            }
                        }
                        _ => return Err("unknown JSON escape".into()),
                    }
                }
                _ => unreachable!(),
            }
        }
        Err("unterminated JSON string".into())
    }

    fn array(&mut self, depth: usize) -> Result<Json, String> {
        self.i += 1; // '['
        let mut out = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.i += 1;
            return Ok(Json::Arr(out));
        }
        loop {
            out.push(self.value(depth)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.i += 1,
                Some(b']') => {
                    self.i += 1;
                    return Ok(Json::Arr(out));
                }
                _ => return Err("expected ',' or ']' in JSON array".into()),
            }
        }
    }

    fn object(&mut self, depth: usize) -> Result<Json, String> {
        self.i += 1; // '{'
        let mut out = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.i += 1;
            return Ok(Json::Obj(out));
        }
        loop {
            self.skip_ws();
            let k = self.string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err("expected ':' in JSON object".into());
            }
            self.i += 1;
            let v = self.value(depth)?;
            out.push((k, v));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.i += 1,
                Some(b'}') => {
                    self.i += 1;
                    return Ok(Json::Obj(out));
                }
                _ => return Err("expected ',' or '}' in JSON object".into()),
            }
        }
    }
}

/// Parses GitHub's `/repos/.../releases` JSON array.
pub fn parse_releases(json: &str) -> Result<Vec<Release>, String> {
    let mut p = Parser { b: json.as_bytes(), i: 0 };
    let val = p.value(0)?;
    let arr = val.as_arr().ok_or_else(|| {
        if let Some(msg) = val.get("message").and_then(Json::as_str) {
            format!("GitHub API: {msg}")
        } else {
            "unexpected response from GitHub Releases".into()
        }
    })?;
    let mut out = Vec::new();
    for item in arr {
        let Some(tag) = item.get("tag_name").and_then(Json::as_str) else { continue };
        let assets = item
            .get("assets")
            .and_then(Json::as_arr)
            .map(|list| {
                list.iter()
                    .filter_map(|a| {
                        Some(Asset {
                            name: a.get("name")?.as_str()?.to_string(),
                            url: a.get("browser_download_url")?.as_str()?.to_string(),
                            size: a.get("size").and_then(Json::as_u64).unwrap_or(0),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        out.push(Release {
            tag: tag.to_string(),
            name: item.get("name").and_then(Json::as_str).unwrap_or("").to_string(),
            html_url: item.get("html_url").and_then(Json::as_str).unwrap_or("").to_string(),
            body: item.get("body").and_then(Json::as_str).unwrap_or("").to_string(),
            draft: item.get("draft").and_then(Json::as_bool).unwrap_or(false),
            prerelease: item.get("prerelease").and_then(Json::as_bool).unwrap_or(false),
            published_at: item.get("published_at").and_then(Json::as_str).unwrap_or("").to_string(),
            assets,
        });
    }
    Ok(out)
}

// ---- Network & install worker -------------------------------------------------------------

fn configure_hidden(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

fn curl_bin() -> &'static str {
    if cfg!(windows) { "curl.exe" } else { "curl" }
}

fn fetch_json(url: &str, stop: &AtomicBool) -> Result<String, String> {
    if stop.load(Relaxed) {
        return Err("Cancelled".into());
    }
    let ua = format!("satchel/{}", current_version());
    let mut cmd = Command::new(curl_bin());
    configure_hidden(&mut cmd);
    cmd.args([
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "-fsSL",
        "--max-time",
        "15",
        "-H",
        "Accept: application/vnd.github+json",
        "-H",
        &format!("User-Agent: {ua}"),
        url,
    ])
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());

    let child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) if !cfg!(windows) => {
            // Linux fallback: wget.
            let mut w = Command::new("wget");
            w.args(["-qO-", "--timeout=15", "--https-only", &format!("--user-agent={ua}"), url])
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            w.spawn().map_err(|_| format!("Couldn't start curl ({e}) or wget to check for updates"))?
        }
        Err(e) => return Err(format!("Couldn't start {}: {e}", curl_bin())),
    };
    wait_output_cancellable(child, stop)
}

fn wait_output_cancellable(mut child: std::process::Child, stop: &AtomicBool) -> Result<String, String> {
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let out_t = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(s) = stdout {
            let _ = s.take(4 * 1024 * 1024).read_to_end(&mut buf);
        }
        buf
    });
    let err_t = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(s) = stderr {
            let _ = s.take(64 * 1024).read_to_end(&mut buf);
        }
        buf
    });
    loop {
        if stop.load(Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Cancelled".into());
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                let out = out_t.join().unwrap_or_default();
                let err = err_t.join().unwrap_or_default();
                if status.success() {
                    return String::from_utf8(out).map_err(|_| "GitHub returned non-UTF-8 data".into());
                }
                let msg = String::from_utf8_lossy(&err).trim().to_string();
                return Err(if msg.is_empty() { format!("Request failed ({status})") } else { msg });
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(25)),
            Err(e) => return Err(format!("Couldn't wait for update check: {e}")),
        }
    }
}

fn download_file(url: &str, dest: &Path, stop: &AtomicBool, done: &AtomicU64, waker: &Option<rune::Waker>) -> Result<(), String> {
    if !is_safe_download_url(url) {
        return Err("Refused download URL outside github.com".into());
    }
    let ua = format!("satchel/{}", current_version());
    let mut cmd = Command::new(curl_bin());
    configure_hidden(&mut cmd);
    cmd.args(["--proto", "=https", "--proto-redir", "=https", "-fsSL", "--max-time", "300", "-H", &format!("User-Agent: {ua}"), "-o"])
        .arg(dest)
        .arg(url)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) if !cfg!(windows) => {
            let mut w = Command::new("wget");
            w.args(["-q", "--timeout=300", "--https-only", &format!("--user-agent={ua}"), "-O"])
                .arg(dest)
                .arg(url)
                .stdout(Stdio::null())
                .stderr(Stdio::piped());
            w.spawn().map_err(|_| format!("Couldn't start curl ({e}) or wget to download the update"))?
        }
        Err(e) => return Err(format!("Couldn't start {}: {e}", curl_bin())),
    };

    let mut last_bytes = 0u64;
    loop {
        if stop.load(Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Cancelled".into());
        }
        if let Ok(m) = std::fs::metadata(dest) {
            let n = m.len();
            if n != last_bytes {
                last_bytes = n;
                done.store(n, Relaxed);
                if let Some(w) = waker {
                    w();
                }
            }
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                if status.success() {
                    if let Ok(m) = std::fs::metadata(dest) {
                        done.store(m.len(), Relaxed);
                    }
                    return Ok(());
                }
                let mut err = String::new();
                if let Some(mut s) = child.stderr.take() {
                    let _ = s.read_to_string(&mut err);
                }
                let msg = err.trim();
                return Err(if msg.is_empty() { format!("Download failed ({status})") } else { msg.to_string() });
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(80)),
            Err(e) => return Err(format!("Download error: {e}")),
        }
    }
}

/// Extracts `satchel.exe` from a Windows release ZIP into `out_path` using Satchel's CRC-checked
/// ZIP reader (`crate::archive::zip`).
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub(crate) fn extract_exe_from_zip(zip_path: &Path, out_path: &Path, stop: &AtomicBool) -> Result<(), String> {
    let f = std::fs::File::open(zip_path).map_err(|e| format!("Couldn't open update archive: {e}"))?;
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    let check = || stop.load(Relaxed);
    let listing = crate::archive::zip::list(&f, len, &check).map_err(|e| format!("Invalid update archive: {e}"))?;
    let idx = listing
        .entries
        .iter()
        .position(|e| {
            matches!(e.kind, crate::archive::Kind::File { .. })
                && Path::new(&e.name).file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("satchel.exe"))
        })
        .ok_or("Update archive doesn't contain satchel.exe")?;
    let mut data = listing.open(&f, idx).map_err(|e| format!("Couldn't read satchel.exe from archive: {e}"))?;
    let mut out = std::fs::File::create(out_path).map_err(|e| format!("Couldn't stage update at {}: {e}", fs::pretty(out_path)))?;
    io::copy(&mut data, &mut out).map_err(|e| format!("Couldn't write staged update: {e}"))?;
    out.flush().map_err(|e| format!("Couldn't flush staged update: {e}"))?;
    data.finish().map_err(|e| format!("Update archive verification failed: {e}"))?;
    Ok(())
}

/// Extracts the `satchel` binary from a Linux release `.tar.gz` into `out_path` using Satchel's
/// CRC-checked gzip+tar reader (`crate::archive::tar`).
#[cfg_attr(not(any(all(unix, not(target_os = "macos")), test)), allow(dead_code))]
pub(crate) fn extract_bin_from_targz(tar_path: &Path, out_path: &Path, stop: &AtomicBool) -> Result<(), String> {
    let f = std::fs::File::open(tar_path).map_err(|e| format!("Couldn't open update archive: {e}"))?;
    let gz = crate::archive::tar::Gz::new(BufReader::with_capacity(64 * 1024, f));
    let last = gz.last();
    let mut rd = crate::archive::tar::Reader::new(gz);
    let check = || stop.load(Relaxed);
    let mut found = false;
    while let Some(entry) = rd.next_with(&check).map_err(|e| format!("Invalid update archive: {e}"))? {
        if matches!(entry.kind, crate::archive::Kind::File { .. }) && Path::new(&entry.name).file_name().is_some_and(|n| n == "satchel") {
            let mut out = std::fs::File::create(out_path).map_err(|e| format!("Couldn't stage update at {}: {e}", fs::pretty(out_path)))?;
            let mut buf = [0u8; 64 * 1024];
            loop {
                if check() {
                    return Err("Cancelled".into());
                }
                let n = rd.read_data(&mut buf).map_err(|e| format!("Couldn't extract satchel: {e}"))?;
                if n == 0 {
                    break;
                }
                out.write_all(&buf[..n]).map_err(|e| format!("Couldn't write staged update: {e}"))?;
            }
            out.flush().map_err(|e| format!("Couldn't flush staged update: {e}"))?;
            found = true;
            break;
        }
    }
    if !found {
        return Err("Update archive doesn't contain the satchel binary".into());
    }
    // Verify the gzip member's CRC and length before accepting the extracted binary.
    last.set(true);
    rd.drain(&check).map_err(|e| format!("Update archive verification failed: {e}"))?;
    Ok(())
}

/// Atomically replaces `exe` with `staged` on Windows by renaming the running exe to `.old`
/// first (Windows permits renaming a running executable in the same directory) and rolling back
/// if the swap fails.
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub(crate) fn swap_windows_exe(exe: &Path, staged: &Path) -> Result<(), String> {
    let old = old_exe_path(exe);
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old).map_err(|e| format!("Couldn't move current executable aside: {e}"))?;
    if let Err(e) = std::fs::rename(staged, exe) {
        let _ = std::fs::rename(&old, exe);
        return Err(format!("Couldn't place new executable: {e}"));
    }
    Ok(())
}

/// Path used for the previous executable during a Windows in-place update (`satchel.exe.old`).
pub fn old_exe_path(exe: &Path) -> PathBuf {
    let mut name = exe.as_os_str().to_os_string();
    name.push(".old");
    PathBuf::from(name)
}

/// Best-effort cleanup of a previous Windows update's `satchel.exe.old`, run on the boot thread.
pub fn cleanup_old_exe() {
    #[cfg(windows)]
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(old_exe_path(&exe));
    }
}

/// Detects the `.app` bundle containing `exe` on macOS (`…/Satchel.app/Contents/MacOS/satchel`).
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
pub(crate) fn mac_app_bundle(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    (macos.file_name()? == "MacOS" && contents.file_name()? == "Contents" && app.extension()? == "app").then(|| app.to_path_buf())
}

/// Installs the downloaded package `archive` over the current Satchel installation.
fn install_downloaded(archive: &Path, stop: &AtomicBool) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("Couldn't locate current executable: {e}"))?;
    let exe_dir = exe.parent().ok_or("Couldn't find Satchel's install folder")?;

    #[cfg(windows)]
    {
        let staged = exe_dir.join("satchel.exe.new");
        let _ = std::fs::remove_file(&staged);
        if let Err(e) = extract_exe_from_zip(archive, &staged, stop) {
            let _ = std::fs::remove_file(&staged);
            return Err(e);
        }
        if let Err(e) = swap_windows_exe(&exe, &staged) {
            let _ = std::fs::remove_file(&staged);
            return Err(e);
        }
        Ok(exe)
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use std::os::unix::fs::PermissionsExt;
        let staged = exe_dir.join(format!(".satchel.update.{}.new", std::process::id()));
        let _ = std::fs::remove_file(&staged);
        if let Err(e) = extract_bin_from_targz(archive, &staged, stop) {
            let _ = std::fs::remove_file(&staged);
            return Err(e);
        }
        std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("Couldn't mark updated binary executable: {e}"))?;
        if let Err(e) = std::fs::rename(&staged, &exe) {
            let _ = std::fs::remove_file(&staged);
            return Err(format!("Couldn't replace {} (check write permissions): {e}", fs::pretty(&exe)));
        }
        Ok(exe)
    }

    #[cfg(target_os = "macos")]
    {
        let stage_dir = archive.parent().unwrap_or_else(|| Path::new("/tmp")).join("unpacked");
        let _ = std::fs::remove_dir_all(&stage_dir);
        std::fs::create_dir_all(&stage_dir).map_err(|e| format!("Couldn't create staging dir: {e}"))?;
        let status = Command::new("/usr/bin/ditto")
            .args(["-x", "-k"])
            .arg(archive)
            .arg(&stage_dir)
            .status()
            .map_err(|e| format!("Couldn't run ditto to unpack update: {e}"))?;
        if !status.success() {
            return Err("Couldn't unpack macOS update archive".into());
        }
        if stop.load(Relaxed) {
            return Err("Cancelled".into());
        }
        let new_app = stage_dir.join("Satchel.app");
        if !new_app.is_dir() {
            return Err("Update archive doesn't contain Satchel.app".into());
        }
        if let Some(app) = mac_app_bundle(&exe) {
            let parent = app.parent().ok_or("Couldn't find Applications folder")?;
            let staged_app = parent.join(format!(".Satchel.app.new.{}", std::process::id()));
            let old_app = parent.join(format!(".Satchel.app.old.{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&staged_app);
            let _ = std::fs::remove_dir_all(&old_app);
            let cp = Command::new("/usr/bin/ditto")
                .arg(&new_app)
                .arg(&staged_app)
                .status()
                .map_err(|e| format!("Couldn't copy updated Satchel.app: {e}"))?;
            if !cp.success() {
                let _ = std::fs::remove_dir_all(&staged_app);
                return Err(format!("Couldn't write into {} (check permissions)", fs::pretty(parent)));
            }
            if let Err(e) = std::fs::rename(&app, &old_app) {
                let _ = std::fs::remove_dir_all(&staged_app);
                return Err(format!("Couldn't move current Satchel.app aside: {e}"));
            }
            if let Err(e) = std::fs::rename(&staged_app, &app) {
                let _ = std::fs::rename(&old_app, &app);
                let _ = std::fs::remove_dir_all(&staged_app);
                return Err(format!("Couldn't install new Satchel.app: {e}"));
            }
            let _ = std::fs::remove_dir_all(&old_app);
            Ok(app)
        } else {
            use std::os::unix::fs::PermissionsExt;
            let bin = new_app.join("Contents/MacOS/satchel");
            let staged = exe_dir.join(format!(".satchel.update.{}.new", std::process::id()));
            std::fs::copy(&bin, &staged).map_err(|e| format!("Couldn't stage binary: {e}"))?;
            std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755))
                .map_err(|e| format!("Couldn't mark binary executable: {e}"))?;
            if let Err(e) = std::fs::rename(&staged, &exe) {
                let _ = std::fs::remove_file(&staged);
                return Err(format!("Couldn't replace {}: {e}", fs::pretty(&exe)));
            }
            Ok(exe)
        }
    }
}

/// Launches the updated Satchel binary/bundle.
fn relaunch(target: &Path) -> Result<(), String> {
    if rune::tooling::headless_run().is_some() || cfg!(test) {
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    if target.extension().is_some_and(|e| e == "app") {
        Command::new("open").args(["-n"]).arg(target).spawn().map_err(|e| e.to_string())?;
        return Ok(());
    }
    Command::new(target).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

// ---- UI state machine ---------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Checking,
    UpToDate { latest: Option<String>, url: String },
    Available(AvailableRelease),
    Downloading { release: AvailableRelease, done: u64, total: u64 },
    Installing { version: String },
    ReadyToRestart { version: String, launch_target: PathBuf },
    Error { message: String, url: String },
}

enum Event {
    Checked(Result<CheckOutcome, String>),
    Installing(String),
    Installed(Result<(String, PathBuf), String>),
}

/// The Updates modal's live state while open. Dropping it cancels any in-flight check or download.
pub struct UpdateBox {
    pub phase: Phase,
    stop: Arc<AtomicBool>,
    progress: Arc<AtomicU64>,
    rx: Option<Receiver<Event>>,
}

impl Drop for UpdateBox {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

impl UpdateBox {
    fn start_check(include_prereleases: bool, waker: Option<rune::Waker>) -> UpdateBox {
        let stop = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(AtomicU64::new(0));
        let (tx, rx) = std::sync::mpsc::channel();
        let stop_w = stop.clone();
        let cur = current_version().to_string();
        let target = Target::current();
        if !cfg!(test) && rune::tooling::headless_run().is_none() {
            let _ = std::thread::Builder::new().name("satchel-update".into()).spawn(move || {
                let res = fetch_json(RELEASES_API, &stop_w)
                    .and_then(|j| parse_releases(&j))
                    .map(|rels| pick_release(&rels, &cur, include_prereleases, target));
                send_event(&tx, &waker, Event::Checked(res));
            });
        }
        UpdateBox { phase: Phase::Checking, stop, progress, rx: Some(rx) }
    }

    /// Test helper: constructs an `UpdateBox` directly in `phase` without touching the network.
    #[cfg(test)]
    pub(crate) fn for_test(phase: Phase) -> UpdateBox {
        UpdateBox { phase, stop: Arc::default(), progress: Arc::default(), rx: None }
    }
}

fn send_event(tx: &Sender<Event>, waker: &Option<rune::Waker>, ev: Event) {
    if tx.send(ev).is_ok()
        && let Some(w) = waker
    {
        w();
    }
}

impl State {
    /// Opens the Updates modal and checks GitHub Releases on a background thread.
    pub fn open_updates(&mut self) {
        self.close_overlays(&mut Tx::default());
        self.updates = Some(UpdateBox::start_check(self.settings.updates_include_prereleases, self.waker.clone()));
    }

    pub fn close_updates(&mut self) {
        self.updates = None;
    }

    /// Re-runs the update check inside the open modal.
    pub fn check_updates_again(&mut self) {
        self.updates = Some(UpdateBox::start_check(self.settings.updates_include_prereleases, self.waker.clone()));
    }

    /// Starts downloading and installing the available update on a background thread.
    pub fn install_update(&mut self) {
        let Some(u) = &mut self.updates else { return };
        let Phase::Available(rel) = u.phase.clone() else { return };
        let Some(asset) = rel.asset.clone() else {
            u.phase =
                Phase::Error { message: "No prebuilt package for this platform was found in that release.".into(), url: rel.html_url };
            return;
        };
        u.stop.store(true, Relaxed);
        let stop = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(AtomicU64::new(0));
        let (tx, rx) = std::sync::mpsc::channel();
        u.stop = stop.clone();
        u.progress = progress.clone();
        u.rx = Some(rx);
        u.phase = Phase::Downloading { release: rel.clone(), done: 0, total: asset.size };
        let waker = self.waker.clone();
        let _ = std::thread::Builder::new().name("satchel-update".into()).spawn(move || {
            let tmp_dir = std::env::temp_dir().join(format!("satchel-update-{}-{}", std::process::id(), crate::folder::next_request()));
            if let Err(e) = std::fs::create_dir_all(&tmp_dir) {
                send_event(&tx, &waker, Event::Installed(Err(format!("Couldn't create temp folder: {e}"))));
                return;
            }
            let archive = tmp_dir.join(&asset.name);
            let res = download_file(&asset.url, &archive, &stop, &progress, &waker).and_then(|()| {
                send_event(&tx, &waker, Event::Installing(rel.version.clone()));
                install_downloaded(&archive, &stop).map(|target| (rel.version.clone(), target))
            });
            let _ = std::fs::remove_dir_all(&tmp_dir);
            send_event(&tx, &waker, Event::Installed(res));
        });
    }

    /// Launches the newly installed Satchel and quits this instance.
    pub fn restart_after_update(&mut self, tx: &mut Tx) {
        if self.busy() {
            self.note = Some("Wait for the file operation to finish (or cancel it with Esc), then restart".into());
            return;
        }
        let Some(Phase::ReadyToRestart { launch_target, .. }) = self.updates.as_ref().map(|u| u.phase.clone()) else {
            return;
        };
        match relaunch(&launch_target) {
            Ok(()) => tx.quit(),
            Err(e) => {
                if let Some(u) = &mut self.updates {
                    u.phase = Phase::Error {
                        message: format!("Update installed, but couldn't relaunch automatically ({e}). Close and reopen Satchel."),
                        url: RELEASES_PAGE.into(),
                    };
                }
            }
        }
    }

    /// Keyboard handling while the Updates modal is open.
    pub fn update_key(&mut self, ev: &KeyEvent, tx: &mut Tx) -> bool {
        tx.instant();
        let Some(u) = &self.updates else { return false };
        match ev.key {
            Key::Escape => self.close_updates(),
            Key::Enter => match &u.phase {
                Phase::Available(r) if r.asset.is_some() => self.install_update(),
                Phase::Available(r) => {
                    let _ = tx.open_url(&r.html_url);
                }
                Phase::ReadyToRestart { .. } => self.restart_after_update(tx),
                Phase::UpToDate { .. } => self.close_updates(),
                Phase::Error { .. } => self.check_updates_again(),
                Phase::Checking | Phase::Downloading { .. } | Phase::Installing { .. } => {}
            },
            _ => {}
        }
        true
    }

    /// Polls the open Updates modal for worker progress/results. True when anything changed.
    pub(crate) fn poll_updates(&mut self) -> bool {
        let Some(u) = &mut self.updates else { return false };
        let mut changed = false;
        if let Phase::Downloading { done, .. } = &mut u.phase {
            let cur = u.progress.load(Relaxed);
            if cur != *done {
                *done = cur;
                changed = true;
            }
        }
        let events: Vec<Event> = u.rx.as_ref().map(|rx| rx.try_iter().collect()).unwrap_or_default();
        for ev in events {
            changed = true;
            match ev {
                Event::Checked(Ok(CheckOutcome::UpToDate { latest, url })) => {
                    u.phase = Phase::UpToDate { latest, url };
                    u.rx = None;
                }
                Event::Checked(Ok(CheckOutcome::Available(r))) => {
                    u.phase = Phase::Available(r);
                    u.rx = None;
                }
                Event::Checked(Err(e)) => {
                    u.phase = Phase::Error { message: e, url: RELEASES_PAGE.into() };
                    u.rx = None;
                }
                Event::Installing(version) => {
                    u.phase = Phase::Installing { version };
                }
                Event::Installed(Ok((version, launch_target))) => {
                    u.phase = Phase::ReadyToRestart { version, launch_target };
                    u.rx = None;
                }
                Event::Installed(Err(e)) => {
                    let url = match &u.phase {
                        Phase::Downloading { release, .. } => release.html_url.clone(),
                        _ => RELEASES_PAGE.into(),
                    };
                    u.phase = Phase::Error { message: e, url };
                    u.rx = None;
                }
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_ordering_handles_prereleases_and_numeric_ids() {
        let v = |s: &str| SemVer::parse(s).unwrap();
        assert!(v("v0.1.0-alpha.8") < v("v0.1.0-alpha.9"));
        assert!(v("v0.1.0-alpha.9") < v("v0.1.0-alpha.10"));
        assert!(v("v0.1.0-alpha.10") < v("v0.1.0"));
        assert!(v("0.1.0") < v("0.1.1"));
        assert!(v("0.1.9") < v("0.2.0"));
        assert_eq!(v("v0.1.0+abc"), v("0.1.0"));
        assert_eq!(SemVer::parse("coldstart-probe-2"), None);
    }

    #[test]
    fn github_releases_json_parses_and_picks_right_platform_asset() {
        let json = r#"[
            {
                "tag_name": "coldstart-probe-2",
                "name": "Probe",
                "draft": false,
                "prerelease": true,
                "html_url": "https://github.com/smrdotgg/satchel/releases/tag/coldstart-probe-2",
                "body": "",
                "published_at": "2026-11-12T00:00:00Z",
                "assets": []
            },
            {
                "tag_name": "v0.2.0-beta.1",
                "name": "Satchel 0.2.0-beta.1",
                "draft": false,
                "prerelease": true,
                "html_url": "https://github.com/smrdotgg/satchel/releases/tag/v0.2.0-beta.1",
                "body": "- Added Drives view\n- Added \"in-app\" updates \u2713",
                "published_at": "2026-12-21T19:00:00Z",
                "assets": [
                    {"name": "satchel-0.2.0-windows-x86_64.zip", "browser_download_url": "https://github.com/smrdotgg/satchel/releases/download/v0.2.0-beta.1/satchel-0.2.0-windows-x86_64.zip", "size": 8400000},
                    {"name": "Satchel-0.2.0-macos-universal.zip", "browser_download_url": "https://github.com/smrdotgg/satchel/releases/download/v0.2.0-beta.1/Satchel-0.2.0-macos-universal.zip", "size": 12000000},
                    {"name": "satchel-0.2.0-linux-x86_64.tar.gz", "browser_download_url": "https://github.com/smrdotgg/satchel/releases/download/v0.2.0-beta.1/satchel-0.2.0-linux-x86_64.tar.gz", "size": 9100000}
                ]
            },
            {
                "tag_name": "v0.1.0-alpha.8",
                "name": "Satchel 0.1.0-alpha.8",
                "draft": false,
                "prerelease": true,
                "html_url": "https://github.com/smrdotgg/satchel/releases/tag/v0.1.0-alpha.8",
                "body": "Old release",
                "published_at": "2026-11-14T15:00:00Z",
                "assets": []
            }
        ]"#;
        let rels = parse_releases(json).unwrap();
        assert_eq!(rels.len(), 3);
        let win = Target { os: "windows", arch: "x86_64" };
        match pick_release(&rels, "0.1.0", true, win) {
            CheckOutcome::Available(r) => {
                assert_eq!(r.version, "0.2.0-beta.1");
                assert!(r.prerelease);
                assert!(r.notes.contains("in-app") && r.notes.contains('✓'));
                assert_eq!(r.asset.as_ref().unwrap().name, "satchel-0.2.0-windows-x86_64.zip");
                assert_eq!(r.asset.as_ref().unwrap().size, 8_400_000);
            }
            other => panic!("expected Available, got {other:?}"),
        }
        // Excluding pre-releases skips beta.1 and reports up to date.
        assert_eq!(pick_release(&rels, "0.1.0", false, win), CheckOutcome::UpToDate { latest: None, url: RELEASES_PAGE.into() });
        // Same version reports up to date.
        assert!(matches!(pick_release(&rels, "0.2.0-beta.1", true, win), CheckOutcome::UpToDate { .. }));
        // macOS and Linux pick their own packages.
        let mac = Target { os: "macos", arch: "arm64" };
        if let CheckOutcome::Available(r) = pick_release(&rels, "0.1.0", true, mac) {
            assert_eq!(r.asset.unwrap().name, "Satchel-0.2.0-macos-universal.zip");
        } else {
            panic!("mac available");
        }
        let lin = Target { os: "linux", arch: "x86_64" };
        if let CheckOutcome::Available(r) = pick_release(&rels, "0.1.0", true, lin) {
            assert_eq!(r.asset.unwrap().name, "satchel-0.2.0-linux-x86_64.tar.gz");
        } else {
            panic!("linux available");
        }
    }

    #[test]
    fn extracts_windows_exe_from_zip_and_swaps_with_old_backup() {
        let dir = std::env::temp_dir().join(format!("satchel-update-zip-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let zip_path = dir.join("satchel-0.2.0-windows-x86_64.zip");
        let payload = b"MZ-new-satchel-binary-bytes";
        {
            let f = std::fs::File::create(&zip_path).unwrap();
            let mut w = crate::archive::zip::Writer::new(f, 3);
            let src = dir.join("src.exe");
            std::fs::write(&src, payload).unwrap();
            let mut sf = std::fs::File::open(&src).unwrap();
            w.file(b"satchel-0.2.0-windows-x86_64/satchel.exe", true, &mut sf, payload.len() as u64, None, 0o755, true, &mut |_| true)
                .unwrap();
            w.finish().unwrap();
        }
        let cur = dir.join("satchel.exe");
        let staged = dir.join("satchel.exe.new");
        std::fs::write(&cur, b"old-binary").unwrap();
        extract_exe_from_zip(&zip_path, &staged, &AtomicBool::new(false)).unwrap();
        assert_eq!(std::fs::read(&staged).unwrap(), payload);
        swap_windows_exe(&cur, &staged).unwrap();
        assert_eq!(std::fs::read(&cur).unwrap(), payload);
        assert_eq!(std::fs::read(old_exe_path(&cur)).unwrap(), b"old-binary");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extracts_linux_binary_from_targz() {
        let dir = std::env::temp_dir().join(format!("satchel-update-targz-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let tgz = dir.join("satchel-0.2.0-linux-x86_64.tar.gz");
        let payload = b"\x7fELF-new-satchel-linux-bin";
        let mut tar = Vec::new();
        crate::archive::tests::tar_entry(&mut tar, "satchel-0.2.0-linux-x86_64/README.md", b'0', b"readme", "");
        crate::archive::tests::tar_entry(&mut tar, "satchel-0.2.0-linux-x86_64/satchel", b'0', payload, "");
        tar.extend_from_slice(&[0u8; 1024]);
        {
            let f = std::fs::File::create(&tgz).unwrap();
            let mut enc = flate2::write::GzEncoder::new(f, flate2::Compression::fast());
            enc.write_all(&tar).unwrap();
            enc.finish().unwrap();
        }
        let staged = dir.join("satchel.new");
        extract_bin_from_targz(&tgz, &staged, &AtomicBool::new(false)).unwrap();
        assert_eq!(std::fs::read(&staged).unwrap(), payload);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mac_app_bundle_detects_bundle_root() {
        assert_eq!(
            mac_app_bundle(Path::new("/Applications/Satchel.app/Contents/MacOS/satchel")),
            Some(PathBuf::from("/Applications/Satchel.app"))
        );
        assert_eq!(mac_app_bundle(Path::new("/usr/local/bin/satchel")), None);
    }
}

//! The settings file: preferences and keybindings in one JSON file (NORTHSTAR: "Settings and
//! keybindings in one config file"), written by the Settings page (`settings.rs`) and by hand,
//! and meant to be kept with your dotfiles. It's user data, so storing it is allowed.
//!
//! - macOS `~/Library/Application Support/Satchel/settings.json`, Windows
//!   `%APPDATA%\Satchel\settings.json`, elsewhere `$XDG_CONFIG_HOME/satchel/settings.json`
//!   (default `~/.config/satchel/settings.json`). `RUNE_DIRS_ROOT` moves it under
//!   `<root>/config/` for tests (Rune's `dirs`).
//! - Read once at startup, on the thread that reads the first folder (`app::read_first_folder`),
//!   so it overlaps the platform's launch; the window waits for it only briefly
//!   (`app::FIRST_PAINT_WAIT`) and applies it when it lands. Nothing watches it: "Reload
//!   Settings" reads it again, on a worker. Only a regular file up to [`MAX_BYTES`] is read,
//!   without ever blocking on the open (`read_text`).
//! - Errors never stop Satchel: each is reported with its line, everything valid applies, and the
//!   rest keeps its default. Comments and trailing commas are fine (`json.rs`). `null` is "not
//!   set": the default.
//! - Keybindings: `"keys"` maps a command id to its chords, which replace the defaults (`[]`
//!   unbinds; a list whose every chord is a typo keeps the defaults). A chord bound to two
//!   commands goes to the one bound later: a binding in the file takes the chord from another
//!   command's defaults, and a later line takes it from an earlier line, which is reported.
//!   Chords are compared as they'll be pressed here, so off macOS `cmd+g` and `ctrl+g` are one
//!   chord. Later wins everywhere (as in VS Code and Vim), so adding a line at the bottom always
//!   does what it says.
//! - **Written** ([`write`], on [`Writer`]'s thread) one setting at a time, in place: comments,
//!   order and anything Satchel doesn't know stay. A file with a mistake in it isn't written. A
//!   link to the file (as dotfile managers make) stays a link; what it points to is written.
//! - **`config.toml`**, the settings file up to v0.1.0-alpha.11, is read while there's no
//!   `settings.json`. The first change makes `settings.json` with what it says, and from then
//!   on only that is read; `config.toml` is left as it was.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};

use rune::{Chord, KeyPlatform};
use toml_edit::{Document, Item, TableLike, Value};

use crate::commands::{self, Cmd, Keymap};
use crate::fs::{self, Sort, SortKey};
use crate::json::{self, Field, Kind, Node};
use crate::persist;

/// What the settings file sets, beyond keys. Defaults are what Satchel does without one.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Show hidden files when a window opens.
    pub show_hidden: bool,
    pub sort: Sort,
    /// The folder to open when none is named on the command line.
    pub start_folder: Option<PathBuf>,
    /// Sidebar places, replacing the automatic list.
    pub places: Option<Vec<PathBuf>>,
    /// `jump.enabled`: record visited folders for Jump to Folder.
    pub jump_enabled: bool,
    /// `jump.exclude`: globs of folders never recorded.
    pub jump_exclude: Vec<String>,
    /// `select.case_sensitive`: how Select by Pattern compares; `None` is the platform's way.
    pub case_sensitive: Option<bool>,
    /// `search.cross_devices`: a search walks into other file systems mounted inside it.
    pub search_cross_devices: bool,
    /// `view.default`: how new tabs show their folder.
    pub view_default: crate::grid::ViewMode,
    /// `view.icon_size`: how big the icon view's icons start.
    pub icon_size: crate::grid::IconSize,
    /// `updates.include_prereleases`: offer pre-releases (alpha/beta) when checking for updates.
    pub updates_include_prereleases: bool,
    /// `mouse.click_on_press`: a click acts as the button goes down, not as it comes up.
    pub click_on_press: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            show_hidden: false,
            sort: Sort::new(SortKey::Name, false),
            start_folder: None,
            places: None,
            jump_enabled: true,
            jump_exclude: Vec::new(),
            case_sensitive: None,
            search_cross_devices: false,
            view_default: crate::grid::ViewMode::List,
            icon_size: crate::grid::IconSize::Medium,
            updates_include_prereleases: true,
            click_on_press: true,
        }
    }
}

#[derive(Clone)]
pub struct Config {
    pub settings: Settings,
    pub keymap: Keymap,
    /// Problems found, each "line 12: …".
    pub errors: Vec<String>,
}

/// The settings file's name, and the one it replaced.
pub const FILE: &str = "settings.json";
pub const OLD_FILE: &str = "config.toml";

impl Default for Config {
    fn default() -> Config {
        Config { settings: Settings::default(), keymap: Keymap::defaults(), errors: Vec::new() }
    }
}

const FOLDER: &str = if cfg!(any(target_os = "macos", windows)) { "Satchel" } else { "satchel" };

/// Where the settings file lives (it may not exist).
pub fn path() -> Option<PathBuf> {
    rune::dirs::AppDirs::new(FOLDER).map(|d| d.config().join(FILE))
}

impl Config {
    /// The settings file, or the defaults when there's none.
    pub fn load() -> Config {
        match path() {
            Some(p) => Config::read(&p),
            None => Config::default(),
        }
    }

    /// Reads and parses the file at `path`, or while there's none the `config.toml` beside it;
    /// anything wrong with it is an error in the result and the defaults apply. Never blocks on
    /// something that isn't a file (see [`read_text`]).
    pub fn read(path: &Path) -> Config {
        let platform = KeyPlatform::current();
        let read = match read_text(path) {
            Ok(None) => read_text(&path.with_file_name(OLD_FILE)).map(|t| t.map(|t| Config::parse_toml(&t, platform))),
            other => other.map(|t| t.map(|t| Config::parse(&t, platform))),
        };
        match read {
            Ok(c) => c.unwrap_or_default(),
            Err(e) => Config { errors: vec![e], ..Config::default() },
        }
    }

    /// One line for the status bar: "Settings: line 12: unknown command 'file.trahs' (+1 more)".
    pub fn summary(&self) -> Option<String> {
        let first = self.errors.first()?;
        let more = if self.errors.len() > 1 { format!(" (+{} more)", self.errors.len() - 1) } else { String::new() };
        Some(format!("Settings: {first}{more}"))
    }

    /// Reads settings from `text` (JSON). Chord conflicts are checked as on `platform`.
    pub fn parse(text: &str, platform: KeyPlatform) -> Config {
        // An empty file sets nothing.
        if text.trim_start_matches('\u{feff}').trim().is_empty() {
            return Config::default();
        }
        let (root, problems) = json::read(text);
        let lines = Lines::of(text);
        let errors = problems.into_iter().map(|(at, e)| format!("line {}: {e}", lines.at(at))).collect();
        Config::from_node(root, text, errors, platform)
    }

    /// Reads settings from the text of a `config.toml`.
    pub fn parse_toml(text: &str, platform: KeyPlatform) -> Config {
        let mut errors = Vec::new();
        match read_toml(text, &mut errors) {
            Some((root, src)) => Config::from_node(Some(root), &src, errors, platform),
            None => Config { errors, ..Config::default() },
        }
    }

    fn from_node(root: Option<Node>, src: &str, mut errors: Vec<String>, platform: KeyPlatform) -> Config {
        let Some(root) = root else { return Config { errors, ..Config::default() } };
        let mut settings = Settings::default();
        let mut keys: Vec<(Cmd, Vec<Chord>, usize)> = Vec::new();
        let lines = Lines::of(src);
        let line = |f: &Field| lines.at(f.at);
        let Some(sections) = root.as_table() else {
            errors.push(format!("line {}: the settings should be inside {{ … }}", lines.at(root.at)));
            return Config { errors, ..Config::default() };
        };
        for f in sections.iter().filter(|f| !f.value.is_null()) {
            let (name, at) = (f.name.as_str(), line(f));
            match (name, f.value.as_table()) {
                ("general", Some(t)) => general(t, &mut settings, &mut errors, &line),
                ("mouse", Some(t)) => mouse(t, &mut settings, &mut errors, &line),
                ("jump", Some(t)) => jump(t, &mut settings, &mut errors, &line),
                ("select", Some(t)) => select(t, &mut settings, &mut errors, &line),
                ("search", Some(t)) => search(t, &mut settings, &mut errors, &line),
                ("view", Some(t)) => view(t, &mut settings, &mut errors, &line),
                ("updates", Some(t)) => updates(t, &mut settings, &mut errors, &line),
                ("keys", Some(t)) => keys = key_table(t, &mut errors, &line),
                _ if SECTIONS.contains(&name) => errors.push(format!("line {at}: '{name}' should be a section of settings")),
                _ if GENERAL.contains(&name) => errors.push(format!("line {at}: '{name}' belongs under 'general'")),
                _ => errors.push(format!("line {at}: unknown section '{name}' (sections are {})", SECTIONS.join(", "))),
            }
        }
        let keymap = build_keymap(&keys, platform, &mut errors);
        // Syntax errors are found first; list everything in file order.
        errors.sort_by_key(|e| e.strip_prefix("line ").and_then(|r| r.split(':').next()).and_then(|n| n.parse::<usize>().ok()));
        Config { settings, keymap, errors }
    }
}

/// The file's sections, in the order Satchel writes them.
const SECTIONS: [&str; 8] = ["general", "mouse", "view", "jump", "search", "select", "updates", "keys"];

/// The largest settings file Satchel reads. The one Satchel makes is under 1 KB, and one binding every
/// command many times over is still far under this; a bigger file is a mistake, and reading
/// and parsing it would hold up startup or Reload.
pub const MAX_BYTES: u64 = 1 << 20;

/// The settings file's text, `None` when there's none. Only a regular file (or a link to one)
/// up to [`MAX_BYTES`] is read: a FIFO or device there could block forever and a huge file would
/// take long, so both are refused with a message. The open doesn't block either (`O_NONBLOCK`,
/// in case the file is swapped for a FIFO after the check), and what it opened is checked again.
pub(crate) fn read_text(path: &Path) -> Result<Option<String>, String> {
    use std::io::Read;
    let name = fs::pretty(path);
    let not_a_file = || format!("{name} isn't a regular file, so it was ignored");
    let too_big =
        |n: u64| format!("{name} is {} KB, more than the {} KB a settings file can be, so it was ignored", n / 1024, MAX_BYTES / 1024);
    let m = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("can't read {name}: {e}")),
    };
    if !m.is_file() {
        return Err(not_a_file());
    }
    if m.len() > MAX_BYTES {
        return Err(too_big(m.len()));
    }
    let mut open = std::fs::OpenOptions::new();
    open.read(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut open, libc::O_NONBLOCK);
    let f = open.open(path).map_err(|e| format!("can't read {name}: {e}"))?;
    if !f.metadata().is_ok_and(|m| m.is_file()) {
        return Err(not_a_file());
    }
    let mut bytes = Vec::new();
    f.take(MAX_BYTES + 1).read_to_end(&mut bytes).map_err(|e| format!("can't read {name}: {e}"))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(too_big(bytes.len() as u64));
    }
    String::from_utf8(bytes).map(Some).map_err(|_| format!("{name} isn't text (UTF-8), so it was ignored"))
}

const GENERAL: [&str; 6] = ["show_hidden", "sort", "sort_descending", "folders_first", "start_folder", "places"];

fn general(t: &[Field], s: &mut Settings, errors: &mut Vec<String>, line: &dyn Fn(&Field) -> usize) {
    let mut desc = None;
    for f in t.iter().filter(|f| !f.value.is_null()) {
        let (name, item, at) = (f.name.as_str(), &f.value, line(f));
        let mut bad = |want: &str| errors.push(format!("line {at}: {name} should be {want}"));
        match name {
            "show_hidden" => match item.as_bool() {
                Some(b) => s.show_hidden = b,
                None => bad("true or false"),
            },
            "sort_descending" => match item.as_bool() {
                Some(b) => desc = Some(b),
                None => bad("true or false"),
            },
            "folders_first" => match item.as_bool() {
                Some(b) => s.sort.dirs_first = b,
                None => bad("true or false"),
            },
            "sort" => match item.as_str().and_then(sort_key) {
                Some(k) => s.sort.key = k,
                None => bad("\"name\", \"kind\", \"size\", \"modified\" or \"created\""),
            },
            "start_folder" => match item.as_str() {
                Some("") => s.start_folder = None,
                Some(p) if crate::drives::is_setting(p) => s.start_folder = Some(crate::drives::path()),
                Some(p) => s.start_folder = Some(fs::expand(p)),
                None => bad("a folder path in quotes, like \"~/Projects\", or \"drives\""),
            },
            "places" => match item.as_strs() {
                Some(v) if v.is_empty() => s.places = None,
                Some(v) => s.places = Some(v.into_iter().map(fs::expand).collect()),
                _ => bad("a list of folder paths, like [\"~\", \"~/Projects\"]"),
            },
            _ => errors.push(format!("line {at}: unknown setting '{name}' (settings are {})", GENERAL.join(", "))),
        }
    }
    // Newest and largest first feel right; names and kinds read A→Z (as clicking a header).
    s.sort.desc = desc.unwrap_or(matches!(s.sort.key, SortKey::Size | SortKey::Modified | SortKey::Created));
}

fn jump(t: &[Field], s: &mut Settings, errors: &mut Vec<String>, line: &dyn Fn(&Field) -> usize) {
    for f in t.iter().filter(|f| !f.value.is_null()) {
        let (name, item, at) = (f.name.as_str(), &f.value, line(f));
        let mut bad = |want: &str| errors.push(format!("line {at}: {name} should be {want}"));
        match name {
            "enabled" => match item.as_bool() {
                Some(b) => s.jump_enabled = b,
                None => bad("true or false"),
            },
            "exclude" => match item.as_strs() {
                Some(v) => {
                    s.jump_exclude.clear();
                    for p in v {
                        match crate::pattern::Glob::path(p, crate::pattern::Case::platform()) {
                            Ok(_) => s.jump_exclude.push(p.to_string()),
                            Err(e) => errors.push(format!("line {at}: exclude \"{p}\": {e}")),
                        }
                    }
                }
                _ => bad("a list of folder patterns, like [\"/tmp/**\", \"**/node_modules\"]"),
            },
            _ => errors.push(format!("line {at}: unknown setting '{name}' under 'jump' (settings are enabled, exclude)")),
        }
    }
}

fn select(t: &[Field], s: &mut Settings, errors: &mut Vec<String>, line: &dyn Fn(&Field) -> usize) {
    for f in t.iter().filter(|f| !f.value.is_null()) {
        let (name, item, at) = (f.name.as_str(), &f.value, line(f));
        match (name, item.as_bool()) {
            ("case_sensitive", Some(b)) => s.case_sensitive = Some(b),
            ("case_sensitive", None) => errors.push(format!("line {at}: case_sensitive should be true or false")),
            _ => errors.push(format!("line {at}: unknown setting '{name}' under 'select' (settings are case_sensitive)")),
        }
    }
}

fn search(t: &[Field], s: &mut Settings, errors: &mut Vec<String>, line: &dyn Fn(&Field) -> usize) {
    for f in t.iter().filter(|f| !f.value.is_null()) {
        let (name, item, at) = (f.name.as_str(), &f.value, line(f));
        match (name, item.as_bool()) {
            ("cross_devices", Some(b)) => s.search_cross_devices = b,
            ("cross_devices", None) => errors.push(format!("line {at}: cross_devices should be true or false")),
            _ => errors.push(format!("line {at}: unknown setting '{name}' under 'search' (settings are cross_devices)")),
        }
    }
}

fn view(t: &[Field], s: &mut Settings, errors: &mut Vec<String>, line: &dyn Fn(&Field) -> usize) {
    for f in t.iter().filter(|f| !f.value.is_null()) {
        let (name, item, at) = (f.name.as_str(), &f.value, line(f));
        match name {
            "default" => match item.as_str().and_then(crate::grid::ViewMode::named) {
                Some(v) => s.view_default = v,
                None => errors.push(format!("line {at}: default should be \"list\", \"icons\", \"columns\" or \"tiles\"")),
            },
            "icon_size" => match item.as_str().and_then(crate::grid::IconSize::named) {
                Some(v) => s.icon_size = v,
                None => errors.push(format!("line {at}: icon_size should be \"small\", \"medium\" or \"large\"")),
            },
            _ => errors.push(format!("line {at}: unknown setting '{name}' under 'view' (settings are default, icon_size)")),
        }
    }
}

fn updates(t: &[Field], s: &mut Settings, errors: &mut Vec<String>, line: &dyn Fn(&Field) -> usize) {
    for f in t.iter().filter(|f| !f.value.is_null()) {
        let (name, item, at) = (f.name.as_str(), &f.value, line(f));
        match (name, item.as_bool()) {
            ("include_prereleases", Some(b)) => s.updates_include_prereleases = b,
            ("include_prereleases", None) => errors.push(format!("line {at}: include_prereleases should be true or false")),
            _ => errors.push(format!("line {at}: unknown setting '{name}' under 'updates' (settings are include_prereleases)")),
        }
    }
}

fn mouse(t: &[Field], s: &mut Settings, errors: &mut Vec<String>, line: &dyn Fn(&Field) -> usize) {
    for f in t.iter().filter(|f| !f.value.is_null()) {
        let (name, item, at) = (f.name.as_str(), &f.value, line(f));
        match (name, item.as_bool()) {
            ("click_on_press", Some(b)) => s.click_on_press = b,
            ("click_on_press", None) => errors.push(format!("line {at}: click_on_press should be true or false")),
            _ => errors.push(format!("line {at}: unknown setting '{name}' under 'mouse' (settings are click_on_press)")),
        }
    }
}

fn sort_key(s: &str) -> Option<SortKey> {
    Some(match s {
        "name" => SortKey::Name,
        "kind" => SortKey::Kind,
        "size" => SortKey::Size,
        "modified" | "date" => SortKey::Modified,
        "created" => SortKey::Created,
        _ => return None,
    })
}

fn key_table(t: &[Field], errors: &mut Vec<String>, line: &dyn Fn(&Field) -> usize) -> Vec<(Cmd, Vec<Chord>, usize)> {
    let mut out = Vec::new();
    for f in t.iter().filter(|f| !f.value.is_null()) {
        let (id, at) = (f.name.as_str(), line(f));
        let Some(cmd) = Cmd::from_id(id) else {
            let hint = commands::closest_id(id).map(|c| format!(" (did you mean '{c}'?)")).unwrap_or_default();
            errors.push(format!("line {at}: unknown command '{id}'{hint}"));
            continue;
        };
        let specs = f.value.as_str().map(|s| vec![s]).or_else(|| f.value.as_strs());
        let Some(specs) = specs else {
            errors.push(format!("line {at}: {id} should be a list of keys, like [\"cmd+k\"] ([] unbinds it)"));
            continue;
        };
        let mut chords: Vec<Chord> = Vec::new();
        for &spec in &specs {
            match commands::parse_chord(spec) {
                Ok(c) if !chords.contains(&c) => chords.push(c),
                Ok(_) => {}
                Err(e) => errors.push(format!("line {at}: {e}")),
            }
        }
        // Only `[]` unbinds: a list whose every key is a typo keeps the defaults (the typos are
        // reported above), so a mistake never silently takes a command's keys away.
        if chords.is_empty() && !specs.is_empty() {
            continue;
        }
        out.push((cmd, chords, at));
    }
    out
}

/// Defaults, then the file's bindings in order; each replaces its command's defaults, and a
/// chord bound again goes to the later binding (see the module docs).
fn build_keymap(user: &[(Cmd, Vec<Chord>, usize)], platform: KeyPlatform, errors: &mut Vec<String>) -> Keymap {
    let defaults = Keymap::defaults();
    // (chord, command, line it came from; 0 for a default)
    let mut binds: Vec<(Chord, Cmd, usize)> = Vec::new();
    for &cmd in Cmd::ALL {
        if !user.iter().any(|u| u.0 == cmd) {
            binds.extend(defaults.chords(cmd).map(|&c| (c, cmd, 0)));
        }
    }
    for (cmd, chords, at) in user {
        for c in chords {
            // The same keys on this platform ("cmd+g" and "ctrl+g" off macOS): bound once.
            if binds.iter().any(|b| b.1 == *cmd && b.0.same_keys(c, platform)) {
                continue;
            }
            // Every other command's binding of these keys goes, so the later line really wins.
            let mut told = Vec::new();
            binds.retain(|&(b, other, was)| {
                let clash = other != *cmd && b.same_keys(c, platform);
                if clash && was > 0 && !told.contains(&(other, was)) {
                    told.push((other, was));
                }
                !clash
            });
            for (other, was) in told {
                errors.push(format!(
                    "line {at}: {} is also bound to {} on line {was}; {} gets it",
                    commands::chord_spec(c),
                    other.id(),
                    cmd.id()
                ));
            }
            binds.push((*c, *cmd, *at));
        }
    }
    // Keep each command's chords in the order written, for "the main one first".
    let mut ordered = Vec::with_capacity(binds.len());
    for &cmd in Cmd::ALL {
        ordered.extend(binds.iter().filter(|b| b.1 == cmd).map(|b| (b.0, cmd)));
    }
    Keymap::from_binds(ordered)
}

/// Parses `text` as TOML; a line that doesn't parse is reported, commented out and the rest
/// parsed again (a few times at most). Returns the document and the text it was parsed from.
fn parse_lenient(text: &str, errors: &mut Vec<String>) -> Option<(Document<String>, String)> {
    let mut src = text.to_string();
    let mut last = None;
    for _ in 0..16 {
        match Document::parse(src.clone()) {
            Ok(doc) => return Some((doc, src)),
            Err(e) => {
                let at = e.span().map_or(0, |s| s.start).min(src.len());
                let line = line_of(&src, at);
                let msg = e.message().lines().next().unwrap_or("not valid TOML").trim().trim_end_matches('.').to_string();
                errors.push(format!("line {line}: {msg}"));
                let start = src[..at].rfind('\n').map_or(0, |i| i + 1);
                if last == Some(line) || src[start..].trim_start().starts_with('#') {
                    return None;
                }
                last = Some(line);
                src.insert(start, '#');
            }
        }
    }
    None
}

/// Where each line ends, to number many places in one text: counting from its start for each
/// would take seconds on a big file that's all mistakes.
struct Lines(Vec<usize>);

impl Lines {
    fn of(text: &str) -> Lines {
        Lines(text.bytes().enumerate().filter(|&(_, b)| b == b'\n').map(|(i, _)| i).collect())
    }
    /// The line `byte` is on, from 1.
    fn at(&self, byte: usize) -> usize {
        self.0.partition_point(|&end| end < byte) + 1
    }
}

fn line_of(text: &str, byte: usize) -> usize {
    text.as_bytes()[..byte.min(text.len())].iter().filter(|&&b| b == b'\n').count() + 1
}

/// A `config.toml`'s settings as the JSON reader would give them, and the text they were read
/// from (`parse_lenient`), which their places are in.
fn read_toml(text: &str, errors: &mut Vec<String>) -> Option<(Node, String)> {
    let (doc, src) = parse_lenient(text, errors)?;
    let root = Node { at: 0, end: src.len(), kind: toml_table(doc.as_table()) };
    Some((root, src))
}

fn toml_table(t: &dyn TableLike) -> Kind {
    Kind::Table(
        t.iter()
            .map(|(name, item)| {
                let at = t.key(name).and_then(|k| k.span()).map_or(0, |s| s.start);
                let kind = match item {
                    Item::None => Kind::Null,
                    Item::Value(v) => toml_value(v),
                    Item::Table(t) => toml_table(t),
                    Item::ArrayOfTables(a) => Kind::List(a.iter().map(|t| Node { at, end: at, kind: toml_table(t) }).collect()),
                };
                Field { name: name.to_string(), at, value: Node { at, end: at, kind } }
            })
            .collect(),
    )
}

fn toml_value(v: &Value) -> Kind {
    match v {
        Value::String(s) => Kind::Str(s.value().clone()),
        Value::Integer(n) => Kind::Num(*n.value() as f64),
        Value::Float(n) => Kind::Num(*n.value()),
        Value::Boolean(b) => Kind::Bool(*b.value()),
        Value::Datetime(d) => Kind::Str(d.value().to_string()),
        Value::Array(a) => Kind::List(a.iter().map(|v| Node { at: 0, end: 0, kind: toml_value(v) }).collect()),
        Value::InlineTable(t) => toml_table(t),
    }
}

// ---- writing ------------------------------------------------------------------------------

/// The settings file Satchel makes: every setting, at its default (`null`: not set, so what
/// Satchel does depends on the platform or on the setting above it), or at what `old`, a
/// `config.toml`, says, with whatever else `old` has. Plain JSON, for whatever reads your
/// dotfiles.
fn new_file(old: Option<&Node>) -> String {
    let d = Settings::default();
    let known: [(&str, Vec<(&str, String)>); 8] = [
        (
            "general",
            vec![
                ("show_hidden", d.show_hidden.to_string()),
                ("sort", json::quote("name")),
                ("sort_descending", "null".into()),
                ("folders_first", d.sort.dirs_first.to_string()),
                ("start_folder", "null".into()),
                ("places", "null".into()),
            ],
        ),
        ("mouse", vec![("click_on_press", d.click_on_press.to_string())]),
        ("view", vec![("default", json::quote(d.view_default.id())), ("icon_size", json::quote(d.icon_size.id()))]),
        ("jump", vec![("enabled", d.jump_enabled.to_string()), ("exclude", "[]".into())]),
        ("search", vec![("cross_devices", d.search_cross_devices.to_string())]),
        ("select", vec![("case_sensitive", "null".into())]),
        ("updates", vec![("include_prereleases", d.updates_include_prereleases.to_string())]),
        ("keys", Vec::new()),
    ];
    let mut out: Vec<(String, String)> = Vec::new();
    for (section, settings) in &known {
        let was = old.and_then(|o| o.get(section));
        let mut lines: Vec<(&str, String)> =
            settings.iter().map(|(name, v)| (*name, was.and_then(|w| w.get(name)).map_or_else(|| v.clone(), Node::write))).collect();
        for f in was.and_then(Node::as_table).unwrap_or_default() {
            if !settings.iter().any(|(name, _)| *name == f.name) {
                lines.push((&f.name, f.value.write()));
            }
        }
        let body: Vec<String> = lines.iter().map(|(name, v)| format!("\n    {}: {v}", json::quote(name))).collect();
        let body = if body.is_empty() { "{}".into() } else { format!("{{{}\n  }}", body.join(",")) };
        out.push((section.to_string(), body));
    }
    for f in old.and_then(Node::as_table).unwrap_or_default() {
        if !SECTIONS.contains(&f.name.as_str()) {
            out.push((f.name.clone(), f.value.write()));
        }
    }
    let body: Vec<String> = out.iter().map(|(name, v)| format!("  {}: {v}", json::quote(name))).collect();
    format!("{{\n{}\n}}\n", body.join(",\n"))
}

/// One setting to change: its section, its name and its value, as JSON.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub section: &'static str,
    pub name: &'static str,
    pub value: String,
}

/// Makes `changes` in the settings file at `path`, which is made if there's none (or it's
/// empty), with what a `config.toml` beside it says. True when that was so: `config.toml` isn't
/// read any more.
pub fn write(path: &Path, changes: &[Change]) -> Result<bool, String> {
    // A link stays a link: what it points to is written.
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let name = fs::pretty(path);
    let done = persist::locked(path, || {
        Ok((|| {
            let was = read_text(path)?;
            let mut took_over = false;
            let mut text = match &was {
                Some(t) if !t.trim_start_matches('\u{feff}').trim().is_empty() => t.clone(),
                _ => {
                    let old = read_text(&path.with_file_name(OLD_FILE))?.and_then(|t| read_toml(&t, &mut Vec::new()));
                    took_over = old.is_some();
                    new_file(old.as_ref().map(|(root, _)| root))
                }
            };
            for c in changes {
                text = json::set(&text, c.section, c.name, &c.value)
                    .map_err(|(at, e)| format!("{name} has a mistake on line {}: {e}", line_of(&text, at)))?;
            }
            if was.as_ref() != Some(&text) {
                persist::replace(&target, text.as_bytes(), persist::Durability::Plain).map_err(|e| format!("can't write {name}: {e}"))?;
            }
            Ok(took_over)
        })())
    });
    done.unwrap_or_else(|e| Err(format!("can't write {name}: {e}")))
}

enum Msg {
    Save(Vec<Change>),
    /// Answered once everything sent before it is written.
    Flush(Sender<()>),
}

/// The one thread that writes the settings file, for every window, started by the first change.
pub struct Writer {
    tx: Sender<Msg>,
    /// What to say in the status bar: a failed write, or that `config.toml` was taken over.
    /// True: it's a failure.
    pub(crate) notes: Receiver<(String, bool)>,
}

impl Writer {
    pub(crate) fn spawn(path: PathBuf, waker: Option<rune::Waker>) -> Writer {
        let (tx, rx) = std::sync::mpsc::channel::<Msg>();
        let (say, notes) = std::sync::mpsc::channel();
        persist::at_exit(&tx, Msg::Flush);
        std::thread::Builder::new()
            .name("satchel-settings".into())
            .spawn(move || {
                while let Ok(m) = rx.recv() {
                    let changes = match m {
                        Msg::Save(c) => c,
                        Msg::Flush(r) => {
                            let _ = r.send(());
                            continue;
                        }
                    };
                    // Every failure is said: each is a change that won't be there next time.
                    let note = match write(&path, &changes) {
                        Ok(false) => continue,
                        Ok(true) => (format!("Your settings are now in {}; {OLD_FILE} isn't read any more", fs::pretty(&path)), false),
                        Err(e) => (format!("Applied, but not saved: {e}"), true),
                    };
                    let _ = say.send(note);
                    if let Some(w) = &waker {
                        w();
                    }
                }
            })
            .expect("can't start the settings' writer");
        Writer { tx, notes }
    }

    pub(crate) fn save(&self, changes: Vec<Change>) {
        let _ = self.tx.send(Msg::Save(changes));
    }

    /// Waits up to `wait` for what's queued to be written. True when it was.
    #[cfg(test)]
    pub fn flush(&self, wait: std::time::Duration) -> bool {
        persist::flush(&self.tx, wait, Msg::Flush)
    }
}

/// Makes the settings file if there's none, for "Open Settings File". Returns its path, and
/// whether it took over a `config.toml`.
pub fn ensure_file() -> Result<(PathBuf, bool), String> {
    let p = path().ok_or("no home folder to keep settings in")?;
    // One that's there opens as it is, whatever is in it.
    let took_over = if p.exists() { false } else { write(&p, &[])? };
    Ok((p, took_over))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINUX: KeyPlatform = KeyPlatform::Linux;

    fn chords(c: &Config, cmd: Cmd) -> Vec<String> {
        c.keymap.chords(cmd).map(commands::chord_spec).collect()
    }

    /// `[view]`: the default view for new tabs and the icon size, and what a bad value says.
    #[test]
    fn view_settings() {
        let c = Config::parse_toml("[view]\ndefault = \"icons\"\nicon_size = \"large\"\n", LINUX);
        assert!(c.errors.is_empty(), "{:?}", c.errors);
        assert_eq!((c.settings.view_default, c.settings.icon_size), (crate::grid::ViewMode::Icons, crate::grid::IconSize::Large));
        let d = Config::parse_toml("", LINUX);
        assert_eq!((d.settings.view_default, d.settings.icon_size), (crate::grid::ViewMode::List, crate::grid::IconSize::Medium));
        for (name, mode) in [("columns", crate::grid::ViewMode::Columns), ("tiles", crate::grid::ViewMode::Tiles)] {
            let c = Config::parse_toml(&format!("[view]\ndefault = \"{name}\"\n"), LINUX);
            assert!(c.errors.is_empty(), "{:?}", c.errors);
            assert_eq!(c.settings.view_default, mode);
        }
        let bad = Config::parse_toml("[view]\ndefault = \"gallery\"\nicon_size = 3\nzoom = 1\n", LINUX);
        assert_eq!(
            bad.errors,
            [
                "line 2: default should be \"list\", \"icons\", \"columns\" or \"tiles\"",
                "line 3: icon_size should be \"small\", \"medium\" or \"large\"",
                "line 4: unknown setting 'zoom' under 'view' (settings are default, icon_size)",
            ]
        );
        assert_eq!(bad.settings.view_default, crate::grid::ViewMode::List, "a bad value changes nothing");
    }

    #[test]
    fn parses_settings_and_keys() {
        let c = Config::parse_toml(
            r#"
            [general]
            show_hidden = true
            sort = "size"
            start_folder = "~/Projects"
            places = ["~", "/tmp"]

            [keys]
            "file.trash" = ["cmd+backspace", "Shift+Delete"]
            "file.duplicate" = []
            "app.palette" = "ctrl+space"
            "#,
            LINUX,
        );
        assert_eq!(c.errors, Vec::<String>::new());
        assert!(c.settings.show_hidden);
        assert_eq!(c.settings.sort, Sort::new(SortKey::Size, true));
        assert_eq!(c.settings.start_folder, Some(fs::home().join("Projects")));
        assert_eq!(c.settings.places, Some(vec![fs::home(), PathBuf::from("/tmp")]));
        assert_eq!(chords(&c, Cmd::Trash), ["cmd+backspace", "shift+delete"]);
        assert!(chords(&c, Cmd::Duplicate).is_empty());
        assert_eq!(chords(&c, Cmd::Palette), ["ctrl+space"]);
        assert!(c.keymap.chords(Cmd::Palette).next().unwrap().same_keys(&commands::parse_chord("cmd+space").unwrap(), LINUX));
        assert_eq!(chords(&c, Cmd::Copy), ["cmd+c"], "unbound commands keep their defaults");
    }

    /// `cmd` is Ctrl off macOS, so "cmd+g" and "ctrl+g" are one key there: a later line binding
    /// either takes it from every earlier binding, under both spellings.
    #[test]
    fn a_later_binding_takes_every_alias_of_its_keys() {
        let text = "[keys]\n\"nav.goto\" = [\"cmd+g\", \"ctrl+g\"]\n\"nav.reload\" = [\"cmd+g\"]\n";
        let (cmd_g, ctrl_g) = (commands::parse_chord("cmd+g").unwrap(), commands::parse_chord("ctrl+g").unwrap());
        for platform in [KeyPlatform::Linux, KeyPlatform::Windows] {
            let c = Config::parse_toml(text, platform);
            assert_eq!(c.keymap.find(|b| b.same_keys(&ctrl_g, platform)), Some(Cmd::Reload), "{platform:?}");
            assert_eq!(c.keymap.find(|b| b.same_keys(&cmd_g, platform)), Some(Cmd::Reload), "{platform:?}");
            assert!(chords(&c, Cmd::GoTo).is_empty(), "{platform:?}");
            assert_eq!(c.errors, ["line 3: cmd+g is also bound to nav.goto on line 2; nav.reload gets it"], "{platform:?}");
            // And one command listing both spellings has the key once.
            let c = Config::parse_toml("[keys]\n\"nav.goto\" = [\"cmd+g\", \"ctrl+g\"]\n", platform);
            assert_eq!(chords(&c, Cmd::GoTo), ["cmd+g"], "{platform:?}");
        }
        // On macOS ⌘G and ⌃G are different keys: Go to Path keeps ⌃G.
        let mac = KeyPlatform::Mac;
        let c = Config::parse_toml(text, mac);
        assert_eq!(c.keymap.find(|b| b.same_keys(&cmd_g, mac)), Some(Cmd::Reload));
        assert_eq!(c.keymap.find(|b| b.same_keys(&ctrl_g, mac)), Some(Cmd::GoTo));
        assert_eq!(chords(&c, Cmd::GoTo), ["ctrl+g"]);
    }

    /// Only `[]` unbinds. A list whose every key is a typo is reported and keeps the defaults.
    #[test]
    fn a_list_of_only_typos_keeps_the_defaults() {
        let c = Config::parse_toml(
            "[keys]\n\"file.trash\" = [\"cmd+nope\"]\n\"file.copy\" = []\n\"file.cut\" = [\"cmd+nah\", \"f9\"]\n",
            LINUX,
        );
        assert_eq!(chords(&c, Cmd::Trash), ["cmd+backspace", "delete"]);
        assert!(chords(&c, Cmd::Copy).is_empty());
        assert_eq!(chords(&c, Cmd::Cut), ["f9"]);
        assert_eq!(c.errors.len(), 2, "{:?}", c.errors);
        assert!(c.errors[0].starts_with("line 2: 'cmd+nope'") && c.errors[1].starts_with("line 4: 'cmd+nah'"), "{:?}", c.errors);
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("satchel-cfg-io-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Reads `path` on another thread; panics if that takes over 2 s (it would hang on a FIFO).
    fn read_soon(path: PathBuf) -> Config {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(Config::read(&path));
        });
        rx.recv_timeout(std::time::Duration::from_secs(2)).expect("reading the settings blocked")
    }

    #[cfg(unix)]
    #[test]
    fn a_fifo_at_the_settings_path_is_refused_without_blocking() {
        let p = scratch("fifo").join("settings.json");
        let c = std::ffi::CString::new(p.to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        let cfg = read_soon(p);
        assert!(cfg.errors[0].ends_with("isn't a regular file, so it was ignored"), "{:?}", cfg.errors);
        assert!(!cfg.settings.show_hidden);
    }

    #[test]
    fn a_folder_or_huge_file_is_refused() {
        let d = scratch("big");
        let cfg = read_soon(d.clone());
        assert!(cfg.errors[0].contains("isn't a regular file"), "{:?}", cfg.errors);
        let p = d.join("settings.json");
        let mut text = String::from("{\"general\": {\"show_hidden\": true}} //");
        text.push_str(&"#".repeat(MAX_BYTES as usize));
        std::fs::write(&p, &text).unwrap();
        let cfg = read_soon(p.clone());
        assert!(cfg.errors[0].contains("more than the 1024 KB a settings file can be"), "{:?}", cfg.errors);
        assert!(!cfg.settings.show_hidden, "nothing in it applies");
        // Up to the limit is read.
        text.truncate(MAX_BYTES as usize);
        std::fs::write(&p, &text).unwrap();
        let cfg = read_soon(p);
        assert!(cfg.errors.is_empty() && cfg.settings.show_hidden, "{:?}", cfg.errors);
    }

    #[test]
    fn a_binary_file_is_refused() {
        let p = scratch("bin").join("settings.json");
        std::fs::write(&p, b"\x80\xff").unwrap();
        let cfg = read_soon(p);
        assert!(cfg.errors[0].ends_with("isn't text (UTF-8), so it was ignored"), "{:?}", cfg.errors);
    }

    #[test]
    fn missing_or_empty_file_gives_defaults() {
        let dir = std::env::temp_dir().join(format!("satchel-cfg-{}", std::process::id()));
        let c = Config::read(&dir.join("nope.json"));
        assert!(c.errors.is_empty());
        assert_eq!(c.settings, Settings::default());
        assert_eq!(chords(&c, Cmd::Trash), ["cmd+backspace", "delete"]);
        let c = Config::parse_toml("", LINUX);
        assert!(c.errors.is_empty() && c.summary().is_none());
    }

    #[test]
    fn unknown_command_and_setting() {
        let c = Config::parse_toml("[general]\nshow_hiden = true\nsort = \"colour\"\n\n[keys]\n\"file.trahs\" = [\"delete\"]\n", LINUX);
        assert_eq!(
            c.errors,
            [
                "line 2: unknown setting 'show_hiden' (settings are show_hidden, sort, sort_descending, folders_first, start_folder, places)",
                "line 3: sort should be \"name\", \"kind\", \"size\", \"modified\" or \"created\"",
                "line 6: unknown command 'file.trahs' (did you mean 'file.trash'?)",
            ]
        );
        assert_eq!(c.summary().unwrap(), format!("Settings: {} (+2 more)", c.errors[0]));
        assert_eq!(chords(&c, Cmd::Trash), ["cmd+backspace", "delete"], "the bad line changes nothing");
        let c = Config::parse_toml("show_hidden = true\n[colors]\nx = 1\n", LINUX);
        assert_eq!(
            c.errors,
            [
                "line 1: 'show_hidden' belongs under 'general'",
                "line 2: unknown section 'colors' (sections are general, mouse, view, jump, search, select, updates, keys)"
            ]
        );
    }

    #[test]
    fn bad_chord_keeps_the_good_ones() {
        let c = Config::parse_toml("[keys]\n\"file.trash\" = [\"cmd+nope\", \"f8\"]\n\"nav.back\" = 3\n", LINUX);
        assert_eq!(c.errors.len(), 2, "{:?}", c.errors);
        assert!(c.errors[0].starts_with("line 2: 'cmd+nope' isn't a key chord"));
        assert!(c.errors[1].starts_with("line 3: nav.back should be a list of keys"));
        assert_eq!(chords(&c, Cmd::Trash), ["f8"]);
        assert_eq!(chords(&c, Cmd::Back), ["cmd+[", "alt+left"]);
    }

    #[test]
    fn conflicts_go_to_the_later_binding() {
        // Taking a default's key is silent; the default loses it.
        let c = Config::parse_toml("[keys]\n\"nav.goto\" = [\"cmd+d\"]\n", LINUX);
        assert!(c.errors.is_empty());
        assert_eq!(chords(&c, Cmd::GoTo), ["cmd+d"]);
        assert!(chords(&c, Cmd::Duplicate).is_empty());
        // Two lines with the same key: reported, the later one wins.
        let c = Config::parse_toml("[keys]\n\"nav.goto\" = [\"cmd+g\"]\n\"nav.reload\" = [\"ctrl+g\", \"f5\"]\n", LINUX);
        assert_eq!(c.errors, ["line 3: ctrl+g is also bound to nav.goto on line 2; nav.reload gets it"]);
        assert!(chords(&c, Cmd::GoTo).is_empty());
        assert_eq!(chords(&c, Cmd::Reload), ["ctrl+g", "f5"]);
        // On macOS ctrl and cmd are different keys, so there's no conflict.
        let c = Config::parse_toml("[keys]\n\"nav.goto\" = [\"cmd+g\"]\n\"nav.reload\" = [\"ctrl+g\"]\n", KeyPlatform::Mac);
        assert!(c.errors.is_empty());
    }

    #[test]
    fn malformed_lines_are_skipped() {
        let c = Config::parse_toml("[general]\nshow_hidden = yes please\nsort = \"kind\"\n[keys\n\"file.copy\" = [\"f9\"]\n", LINUX);
        assert_eq!(
            c.errors,
            [
                "line 2: string values must be quoted, expected literal string",
                "line 4: unclosed table, expected `]`",
                "line 5: unknown setting 'file.copy' (settings are show_hidden, sort, sort_descending, folders_first, start_folder, places)",
            ]
        );
        assert_eq!(c.settings.sort.key, SortKey::Kind, "the valid lines still apply");
        assert!(!c.settings.show_hidden);
        // Hopeless input gives up quietly with defaults.
        let c = Config::parse_toml("\"\"\"never closed", LINUX);
        assert!(!c.errors.is_empty());
        assert_eq!(c.settings, Settings::default());
    }

    /// Every setting in the file, and a mistake of each kind.
    #[test]
    fn json_sets_everything() {
        let c = Config::parse(
            r#"{
              // Comments are fine.
              "general": {"show_hidden": true, "sort": "size", "folders_first": false, "start_folder": "drives", "places": ["/tmp"]},
              "mouse": {"click_on_press": false},
              "view": {"default": "tiles", "icon_size": "small"},
              "jump": {"enabled": false, "exclude": ["/tmp/**"]},
              "search": {"cross_devices": true},
              "select": {"case_sensitive": true},
              "updates": {"include_prereleases": false},
              "keys": {"file.duplicate": [], "app.palette": "ctrl+space", "file.trash": ["f8"],},
            }"#,
            LINUX,
        );
        assert_eq!(c.errors, Vec::<String>::new());
        let want = Settings {
            show_hidden: true,
            sort: Sort { dirs_first: false, ..Sort::new(SortKey::Size, true) },
            start_folder: Some(crate::drives::path()),
            places: Some(vec!["/tmp".into()]),
            jump_enabled: false,
            jump_exclude: vec!["/tmp/**".into()],
            case_sensitive: Some(true),
            search_cross_devices: true,
            view_default: crate::grid::ViewMode::Tiles,
            icon_size: crate::grid::IconSize::Small,
            updates_include_prereleases: false,
            click_on_press: false,
        };
        assert_eq!(c.settings, want);
        assert!(chords(&c, Cmd::Duplicate).is_empty());
        assert_eq!((chords(&c, Cmd::Palette), chords(&c, Cmd::Trash)), (vec!["ctrl+space".into()], vec!["f8".into()]));

        let c = Config::parse(
            "{\n\"mouse\": {\"click_on_press\": 1, \"x\": 2},\n\"general\": 3,\n\"keys\": {\n\"file.trahs\": []\n}\n\"view\": {\"default\": \"icons\"},\n\"a\": oops}",
            LINUX,
        );
        assert_eq!(
            c.errors,
            [
                "line 2: click_on_press should be true or false",
                "line 2: unknown setting 'x' under 'mouse' (settings are click_on_press)",
                "line 3: 'general' should be a section of settings",
                "line 5: unknown command 'file.trahs' (did you mean 'file.trash'?)",
                "line 6: missing , after this",
                "line 8: expected a value (text goes in \"quotes\")",
            ]
        );
        assert!(c.settings.click_on_press);
        assert_eq!(c.settings.view_default, crate::grid::ViewMode::Icons, "what's right still applies");
        assert_eq!(Config::parse("[1]", LINUX).errors, ["line 1: the settings should be inside { … }"]);
        for nothing in ["", " \n", "\u{feff}", "{}", "{\"general\": null, \"view\": {\"default\": null}, \"keys\": {\"file.copy\": null}}"]
        {
            let c = Config::parse(nothing, LINUX);
            assert!(c.errors.is_empty() && c.settings == Settings::default(), "{nothing:?}: {:?}", c.errors);
            assert_eq!(chords(&c, Cmd::Copy), ["cmd+c"]);
        }
    }

    /// The file Satchel makes is strict JSON that changes nothing, and lists every setting.
    #[test]
    fn a_new_file_is_the_defaults() {
        let t = new_file(None);
        let c = Config::parse(&t, LINUX);
        assert!(c.errors.is_empty() && c.settings == Settings::default(), "{:?}", c.errors);
        assert_eq!(chords(&c, Cmd::Trash), ["cmd+backspace", "delete"]);
        assert!(!t.contains("//") && !t.contains(",\n}") && !t.contains(",\n  }"), "strict: {t}");
        let root = json::parse(&t).unwrap();
        assert_eq!(root.as_table().unwrap().iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), SECTIONS);
        for name in GENERAL {
            assert!(root.get("general").unwrap().get(name).is_some(), "{name}");
        }
        assert!(t.starts_with("{\n  \"general\": {\n    \"show_hidden\": false,\n") && t.ends_with("\"keys\": {}\n}\n"), "{t}");
    }

    fn change(section: &'static str, name: &'static str, value: &str) -> Change {
        Change { section, name, value: value.into() }
    }

    /// The first change makes `settings.json`; later ones change only their own setting.
    #[test]
    fn writes_one_setting_at_a_time() {
        let p = scratch("write").join("sub").join(FILE);
        assert_eq!(write(&p, &[change("mouse", "click_on_press", "false")]), Ok(false));
        assert!(!Config::read(&p).settings.click_on_press);
        let mine = "{\n  // mine\n  \"mouse\": { \"click_on_press\": false }, \"later\": [1]\n}\n";
        std::fs::write(&p, mine).unwrap();
        assert_eq!(write(&p, &[change("mouse", "click_on_press", "true")]), Ok(false));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), mine.replace("false", "true"));
        // One with a mistake isn't touched, and says where it is.
        std::fs::write(&p, "{\n  \"mouse\": {\n").unwrap();
        let e = write(&p, &[change("mouse", "click_on_press", "true")]).unwrap_err();
        assert!(e.contains("has a mistake on line 3"), "{e}");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "{\n  \"mouse\": {\n");
        // An empty one is as good as none.
        std::fs::write(&p, "").unwrap();
        write(&p, &[change("view", "default", "\"icons\"")]).unwrap();
        assert_eq!(Config::read(&p).settings.view_default, crate::grid::ViewMode::Icons);
    }

    /// A dotfile manager's link stays one: the file it points to is written.
    #[cfg(unix)]
    #[test]
    fn a_link_to_the_settings_stays_a_link() {
        let d = scratch("link");
        let real = d.join("dotfiles").join("satchel.json");
        std::fs::create_dir_all(real.parent().unwrap()).unwrap();
        std::fs::write(&real, "{}").unwrap();
        let p = d.join(FILE);
        std::os::unix::fs::symlink("dotfiles/satchel.json", &p).unwrap();
        write(&p, &[change("mouse", "click_on_press", "false")]).unwrap();
        assert!(std::fs::symlink_metadata(&p).unwrap().is_symlink());
        assert!(!Config::read(&real).settings.click_on_press);
    }

    /// `config.toml` is read until the first change, which carries over all it says.
    #[test]
    fn config_toml_is_taken_over() {
        let d = scratch("toml");
        let (p, old) = (d.join(FILE), d.join(OLD_FILE));
        let toml = "[general]\nshow_hidden = true\nplaces = [\"~/a \\\"b\\\"\"]\nodd = 1.5\n\n[keys]\n\"file.trash\" = [\"f8\"]\n\n[mine]\nx = { y = 1 }\n";
        std::fs::write(&old, toml).unwrap();
        let before = Config::read(&p);
        assert!(before.settings.show_hidden && before.errors.len() == 2, "{:?}", before.errors);
        assert_eq!(write(&p, &[change("view", "icon_size", "\"large\"")]), Ok(true));
        assert_eq!(std::fs::read_to_string(&old).unwrap(), toml, "left as it was");
        let after = Config::read(&p);
        assert_eq!(after.settings, Settings { icon_size: crate::grid::IconSize::Large, ..before.settings });
        assert_eq!(chords(&after, Cmd::Trash), ["f8"]);
        assert_eq!(after.errors.len(), 2, "what Satchel doesn't know came along: {:?}", after.errors);
        assert_eq!(write(&p, &[change("view", "icon_size", "\"small\"")]), Ok(false), "once");
    }

    /// Startup cost of the settings file: `cargo test --release -- --ignored --nocapture parse_speed`.
    #[test]
    #[ignore = "benchmark"]
    fn parse_speed() {
        let binds: Vec<String> = Cmd::ALL
            .iter()
            .map(|c| format!("    \"{}\": [{}]", c.id(), c.default_keys().iter().map(|k| json::quote(k)).collect::<Vec<_>>().join(", ")))
            .collect();
        let full = new_file(None).replace("\"keys\": {}", &format!("\"keys\": {{\n{}\n  }}", binds.join(",\n")));
        for (name, text) in [("a new file", new_file(None)), ("every command bound", full)] {
            let n = 1000;
            let t = std::time::Instant::now();
            for _ in 0..n {
                assert!(Config::parse(&text, LINUX).errors.is_empty());
            }
            println!("{name}, {} bytes: {:.1} µs", text.len(), t.elapsed().as_secs_f64() * 1e6 / n as f64);
        }
        let t = std::time::Instant::now();
        let _ = Config::read(Path::new("/nonexistent/satchel/settings.json"));
        println!("no file: {:.1} µs", t.elapsed().as_secs_f64() * 1e6);
    }

    const BITS: &[&str] = &[
        "[general]",
        "[keys]",
        "[jump]",
        "[select]",
        "[search]",
        "[[x]]",
        "\"general\"",
        "\"keys\"",
        "\"view\"",
        ":",
        "//",
        "/*",
        "null",
        "[",
        "]",
        "\n",
        "\r\n",
        " ",
        "=",
        "\"",
        "'",
        "'''",
        "\"\"\"",
        "#",
        ",",
        "{",
        "}",
        ".",
        "\\",
        "\\u",
        "show_hidden",
        "sort",
        "true",
        "false",
        "1",
        "-1e9",
        "\"size\"",
        "places",
        "start_folder",
        "\"~\"",
        "\"/tmp\"",
        "exclude",
        "\"**/x\"",
        "\"{a,b}\"",
        "\"file.trash\"",
        "\"nav.goto\"",
        "\"cmd+g\"",
        "\"ctrl+shift+f2\"",
        "\"+\"",
        "\"cmd++\"",
        "\"é\"",
        "\0",
        "\u{feff}",
        "\u{301}",
        "😀",
        "case_sensitive",
        "cross_devices",
        "enabled",
    ];

    /// Any text: never a panic, every error names a line within the text (or none), and no
    /// chord ends up bound to two commands.
    #[test]
    fn any_settings_text_parses_without_panicking() {
        crate::prop::check("config_parse", 400, |r| {
            let text = if r.one_in(4) { r.string(200) } else { r.from(BITS, 80) };
            let lines = text.matches('\n').count() + 1;
            let reads = [KeyPlatform::Mac, KeyPlatform::Windows, KeyPlatform::Linux]
                .map(|p| [(p, Config::parse(&text, p)), (p, Config::parse_toml(&text, p))]);
            for (platform, c) in reads.into_iter().flatten() {
                for e in &c.errors {
                    if let Some(n) = e.strip_prefix("line ").and_then(|r| r.split(':').next()).and_then(|n| n.parse::<usize>().ok()) {
                        assert!((1..=lines).contains(&n), "{text:?}: {e}");
                    }
                }
                let all: Vec<(Chord, Cmd)> = Cmd::ALL.iter().flat_map(|&cmd| c.keymap.chords(cmd).map(move |&k| (k, cmd))).collect();
                for (i, a) in all.iter().enumerate() {
                    for b in &all[i + 1..] {
                        assert!(
                            !(a.1 != b.1 && a.0.same_keys(&b.0, platform)),
                            "{text:?}: {:?} on two commands",
                            commands::chord_spec(&a.0)
                        );
                    }
                }
            }
        });
    }

    /// A chord that parses is written back as text that parses to the same chord.
    #[test]
    fn chords_round_trip_through_their_text() {
        const BITS: &[&str] = &[
            "cmd",
            "ctrl",
            "alt",
            "shift",
            "super",
            "option",
            "win",
            "meta",
            "mod",
            "command",
            "primary",
            "+",
            " ",
            "a",
            "Z",
            "1",
            ".",
            ",",
            "[",
            "]",
            "/",
            "=",
            "-",
            "`",
            "'",
            ";",
            "enter",
            "escape",
            "backspace",
            "delete",
            "tab",
            "space",
            "up",
            "down",
            "left",
            "pageup",
            "home",
            "f1",
            "f12",
            "f24",
            "f25",
            "f0",
            "comma",
            "plus",
            "é",
            "\u{301}",
            "😀",
            "\0",
        ];
        crate::prop::check("chord_round_trip", 2000, |r| {
            let s = if r.one_in(5) { r.string(12) } else { r.from(BITS, 7) };
            if let Ok(c) = commands::parse_chord(&s) {
                let spec = commands::chord_spec(&c);
                assert_eq!(commands::parse_chord(&spec), Ok(c), "{s:?} → {spec:?}");
            }
        });
    }

    /// Pathological files up to the size limit parse (or are refused) quickly, without
    /// overflowing the stack: deep nesting, one huge line, thousands of bad lines.
    #[test]
    fn pathological_settings_are_bounded() {
        let n = MAX_BYTES as usize / 4;
        let cases: Vec<(&str, String)> = vec![
            ("deep arrays", format!("[general]\nplaces = {}", "[".repeat(n))),
            ("deep inline tables", format!("[general]\nx = {}", "{a=".repeat(n / 3))),
            ("one huge string", format!("[general]\nstart_folder = \"{}\"\n", "a".repeat(n))),
            ("many bad lines", "show_hidden = yes\n".repeat(n / 20)),
            ("many keys", (0..n / 40).map(|i| format!("\"file.trash\" = [\"f{}\"]\n", i % 30)).collect::<String>()),
            ("many sections", "[keys]\n".repeat(n / 8)),
            ("deep JSON", "{\"keys\":".repeat(n / 8)),
            ("many JSON names", format!("{{{}}}", (0..n / 8).map(|i| format!("\"{i}\":1,")).collect::<String>())),
            ("one JSON name repeated", format!("{{\"keys\":{{{}}}}}", "\"file.trash\":[\"f1\"],".repeat(n / 22))),
        ];
        for (what, text) in cases {
            assert!(text.len() as u64 <= MAX_BYTES);
            let c = crate::prop::within(std::time::Duration::from_secs(5), what, move || {
                Config::parse_toml(&text, LINUX).errors.len() + Config::parse(&text, LINUX).errors.len()
            });
            let _ = c;
        }
    }

    #[test]
    fn path_follows_the_platform() {
        let p = path().unwrap();
        assert!(p.ends_with(if cfg!(any(target_os = "macos", windows)) { "Satchel/settings.json" } else { "satchel/settings.json" }));
    }
}

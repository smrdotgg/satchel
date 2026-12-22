//! The Settings page (⌘, or Ctrl+,): the choices in the settings file (`config.rs`) worth a
//! switch, over the window as the palette is (`view/settings.rs` draws it).
//!
//! A change applies at once, in every window, and is written to `settings.json` on a thread of
//! its own ([`crate::config::Writer`]), that one setting only: the file stays yours to edit,
//! comment and keep with your dotfiles. What isn't here (sort order, sidebar places, folders Jump
//! leaves out, keys) is in the file, which "Open settings.json" opens.
//!
//! Keys: ↑ ↓ (and Tab) move, Space or Enter flips a switch or takes the next choice, ← → step
//! through choices, Esc closes.

use rune::{Key, KeyEvent, Tx};

use crate::app::State;
use crate::commands::Cmd;
use crate::config::{Change, Config, Settings};
use crate::grid::{IconSize, ViewMode};
use crate::json;

/// A setting on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pref {
    ClickOnPress,
    ShowHidden,
    FoldersFirst,
    View,
    IconSize,
    Jump,
    CrossDevices,
    Prereleases,
}

const VIEWS: [(ViewMode, &str); 4] =
    [(ViewMode::List, "List"), (ViewMode::Icons, "Icons"), (ViewMode::Columns, "Columns"), (ViewMode::Tiles, "Tiles")];
const SIZES: [(IconSize, &str); 3] = [(IconSize::Small, "Small"), (IconSize::Medium, "Medium"), (IconSize::Large, "Large")];

/// What a setting is set to: a switch, or which of its choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    On(bool),
    Choice(usize),
}

impl Pref {
    pub const ALL: [Pref; 8] = [
        Pref::ClickOnPress,
        Pref::ShowHidden,
        Pref::FoldersFirst,
        Pref::View,
        Pref::IconSize,
        Pref::Jump,
        Pref::CrossDevices,
        Pref::Prereleases,
    ];

    /// Its section and name in the settings file.
    pub fn id(self) -> (&'static str, &'static str) {
        match self {
            Pref::ClickOnPress => ("mouse", "click_on_press"),
            Pref::ShowHidden => ("general", "show_hidden"),
            Pref::FoldersFirst => ("general", "folders_first"),
            Pref::View => ("view", "default"),
            Pref::IconSize => ("view", "icon_size"),
            Pref::Jump => ("jump", "enabled"),
            Pref::CrossDevices => ("search", "cross_devices"),
            Pref::Prereleases => ("updates", "include_prereleases"),
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Pref::ClickOnPress => "Click on mouse down",
            Pref::ShowHidden => "Show hidden files",
            Pref::FoldersFirst => "Folders first",
            Pref::View => "New tabs open as",
            Pref::IconSize => "Icon size",
            Pref::Jump => "Remember visited folders for Jump",
            Pref::CrossDevices => "Search other disks mounted in a folder",
            Pref::Prereleases => "Include pre-releases in updates",
        }
    }

    /// More about it, when its title doesn't say it all.
    pub fn detail(self) -> Option<&'static str> {
        (self == Pref::ClickOnPress).then_some("Off: clicks act when you let go of the button")
    }

    /// Its choices, for a setting that isn't a switch.
    pub fn choices(self) -> Vec<&'static str> {
        match self {
            Pref::View => VIEWS.iter().map(|v| v.1).collect(),
            Pref::IconSize => SIZES.iter().map(|v| v.1).collect(),
            _ => Vec::new(),
        }
    }

    pub fn get(self, s: &Settings) -> Value {
        match self {
            Pref::ClickOnPress => Value::On(s.click_on_press),
            Pref::ShowHidden => Value::On(s.show_hidden),
            Pref::FoldersFirst => Value::On(s.sort.dirs_first),
            Pref::View => Value::Choice(VIEWS.iter().position(|v| v.0 == s.view_default).unwrap_or(0)),
            Pref::IconSize => Value::Choice(SIZES.iter().position(|v| v.0 == s.icon_size).unwrap_or(0)),
            Pref::Jump => Value::On(s.jump_enabled),
            Pref::CrossDevices => Value::On(s.search_cross_devices),
            Pref::Prereleases => Value::On(s.updates_include_prereleases),
        }
    }

    /// Sets it in `s`, and says how the file does. `None`: that isn't a value of it.
    pub fn set(self, s: &mut Settings, v: Value) -> Option<Change> {
        let value = match (self, v) {
            (Pref::View, Value::Choice(i)) => {
                s.view_default = VIEWS.get(i)?.0;
                json::quote(s.view_default.id())
            }
            (Pref::IconSize, Value::Choice(i)) => {
                s.icon_size = SIZES.get(i)?.0;
                json::quote(s.icon_size.id())
            }
            (Pref::View | Pref::IconSize, Value::On(_)) | (_, Value::Choice(_)) => return None,
            (_, Value::On(on)) => {
                let field = match self {
                    Pref::ClickOnPress => &mut s.click_on_press,
                    Pref::ShowHidden => &mut s.show_hidden,
                    Pref::FoldersFirst => &mut s.sort.dirs_first,
                    Pref::Jump => &mut s.jump_enabled,
                    Pref::CrossDevices => &mut s.search_cross_devices,
                    Pref::Prereleases => &mut s.updates_include_prereleases,
                    Pref::View | Pref::IconSize => return None,
                };
                *field = on;
                on.to_string()
            }
        };
        let (section, name) = self.id();
        Some(Change { section, name, value })
    }

    /// The value `by` choices on from the one it has (a switch flips).
    fn step(self, s: &Settings, by: isize) -> Value {
        match self.get(s) {
            Value::On(on) => Value::On(!on),
            Value::Choice(i) => Value::Choice((i as isize + by).rem_euclid(self.choices().len() as isize) as usize),
        }
    }
}

impl State {
    pub fn open_prefs(&mut self, tx: &mut Tx) {
        self.close_overlays(tx);
        self.prefs = Some(0);
    }

    /// Sets `p` to `v`, from the page: now, in every window, and in the settings file.
    pub fn set_pref(&mut self, p: Pref, v: Value, tx: &mut Tx) {
        tx.instant();
        if let (Some(at), Some(i)) = (self.prefs.as_mut(), Pref::ALL.iter().position(|&q| q == p)) {
            *at = i;
        }
        let mut settings = self.settings.clone();
        let Some(change) = p.set(&mut settings, v) else { return };
        if settings == self.settings {
            return;
        }
        let all = std::rc::Rc::new(Config { settings, keymap: self.keymap.clone(), errors: Vec::new() });
        self.shared.tell_others(self.win, || {
            let c = all.clone();
            Box::new(move |s, tx| s.apply_settings((*c).clone(), false, tx))
        });
        self.apply_settings((*all).clone(), false, tx);
        let Some(path) = self.shared.settings_file.borrow().clone() else { return };
        let waker = self.waker.as_ref().map(|_| self.shared.live_waker());
        let mut w = self.shared.settings_writer.borrow_mut();
        w.get_or_insert_with(|| crate::config::Writer::spawn(path, waker)).save(vec![change]);
    }

    /// What the settings' writer has to say, from `poll`. True when there was something.
    pub(crate) fn poll_settings_writer(&mut self) -> bool {
        let said = self.shared.settings_writer.borrow().as_ref().and_then(|w| w.notes.try_recv().ok());
        let Some((note, failed)) = said else { return false };
        if failed {
            self.alert = Some(note.clone());
        }
        self.note = Some(note);
        true
    }

    pub fn prefs_key(&mut self, ev: &KeyEvent, tx: &mut Tx) -> bool {
        tx.instant();
        let Some(at) = self.prefs else { return false };
        let (p, n) = (Pref::ALL[at.min(Pref::ALL.len() - 1)], Pref::ALL.len());
        // The keys that opened it close it.
        if self.keymap.find(|c| c.matches_tx(ev, tx)) == Some(Cmd::Settings) {
            self.prefs = None;
            return true;
        }
        match ev.key {
            Key::Escape => self.prefs = None,
            Key::Tab if ev.mods.shift => self.prefs = Some((at + n - 1) % n),
            Key::Tab => self.prefs = Some((at + 1) % n),
            Key::Up => self.prefs = Some(at.saturating_sub(1)),
            Key::Down => self.prefs = Some((at + 1).min(n - 1)),
            Key::Left | Key::Right => {
                let by = if ev.key == Key::Left { -1 } else { 1 };
                match p.get(&self.settings) {
                    // Off is on the left.
                    Value::On(_) => self.set_pref(p, Value::On(by > 0), tx),
                    Value::Choice(i) => {
                        let last = p.choices().len() - 1;
                        self.set_pref(p, Value::Choice(i.saturating_add_signed(by).min(last)), tx)
                    }
                }
            }
            Key::Enter => self.set_pref(p, p.step(&self.settings, 1), tx),
            Key::Text(ref t) if t == " " => self.set_pref(p, p.step(&self.settings, 1), tx),
            _ => {}
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every setting on the page reads back from the file as it was set, whatever it was.
    #[test]
    fn what_the_page_sets_the_file_says() {
        for p in Pref::ALL {
            let mut s = Settings::default();
            for _ in 0..p.choices().len().max(2) {
                let v = p.step(&s, 1);
                let c = p.set(&mut s, v).unwrap();
                let text = json::set("{}", c.section, c.name, &c.value).unwrap();
                let read = Config::parse(&text, rune::KeyPlatform::Linux);
                assert!(read.errors.is_empty(), "{p:?}: {:?}", read.errors);
                assert_eq!((p.get(&read.settings), &read.settings), (v, &s), "{p:?}");
            }
            assert_eq!(s, Settings::default(), "{p:?}: once round");
        }
    }
}

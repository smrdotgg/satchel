//! When a click acts: as the button goes down (`mouse.click_on_press`, the default) or, as most
//! toolkits do it, as it comes up.
//!
//! Rune's `on_press` runs on the release, and also for the keyboard and assistive technology;
//! what it has for the button going down is a drag's `Phase::Down`. So a control here has both
//! (`Click::on_click`): with the setting on, the drag's Down acts, and the `on_press` its release
//! brings is ignored. That one is told from a keyboard's by its time: Rune runs a drag's
//! `Phase::Up` and the press that release makes together, at one [`Tx::clock`]. A control that
//! acted needn't be there any more when the button comes up (a palette row closes the palette):
//! then neither comes.
//!
//! **What still acts on the release:**
//! - the confirmation dialog's buttons (`confirm.rs`), which do what can't be undone: letting
//!   go somewhere else is the last way out;
//! - ⌘ on an item that's selected, which may be the start of dragging the selection;
//! - the mouse's Back and Forward buttons, and a click on a pane's own background: a drag handler
//!   there would take text selection and touch scrolling from what's inside (RUNE-GAPS.md);
//! - on macOS, in one pane, a file's name or icon and a selected row, which drag out to other
//!   apps: Rune tells such an element nothing until the release (RUNE-GAPS.md).

use rune::{Drag, El, Phase, Tx};

use crate::app::State;

/// How far the pointer moves between the two presses of a double-click at most, in points, as
/// Rune has it.
const SLOP: f32 = 4.0;

/// The window's last clicks (`State::clicks`).
#[derive(Default)]
pub struct Clicks {
    /// The button is down on something that acted as it went down.
    acted: bool,
    /// When (`Tx::clock`) the release of such a press came: the press it makes is that click.
    over: Option<f64>,
    /// The last press on an item: which (its pane and name), when and where. The second of a
    /// double-click is told here, not by [`Drag::clicks`], which counts per element: a row's name
    /// and the row are two, and the first press can turn one into the other.
    item: Option<(u64, std::ffi::OsString, f64, [f32; 2])>,
}

/// How close two presses are, in seconds, to be a double-click: the system's on macOS; elsewhere
/// what Rune uses.
fn double_click_interval() -> f64 {
    #[cfg(target_os = "macos")]
    {
        // SAFETY: a class method with no arguments that returns an NSTimeInterval (a double).
        unsafe { objc2::msg_send![objc2::class!(NSEvent), doubleClickInterval] }
    }
    #[cfg(not(target_os = "macos"))]
    0.5
}

impl State {
    /// What a control's `on_drag` does for a click: runs `f` as the button goes down when clicks
    /// act then.
    pub(crate) fn click_down(&mut self, d: &Drag, tx: &mut Tx, f: impl FnOnce(&mut State, &mut Tx)) {
        match d.phase {
            Phase::Down => {
                self.clicks.acted = self.settings.click_on_press;
                self.clicks.over = None;
                if self.clicks.acted {
                    tx.instant();
                    f(self, tx);
                }
            }
            Phase::Move => {}
            Phase::Up => {
                if std::mem::take(&mut self.clicks.acted) {
                    self.clicks.over = Some(tx.clock());
                }
            }
        }
    }

    /// Whether the `on_press` (or `on_double_press`) running now is the release of a click that
    /// already acted.
    pub(crate) fn click_over(&self, tx: &Tx) -> bool {
        self.clicks.over == Some(tx.clock())
    }

    /// Whatever comes next isn't the release of a click that acted: a key was pressed, or the
    /// button went down on something that may not act yet.
    pub(crate) fn clicks_done(&mut self) {
        self.clicks.acted = false;
        self.clicks.over = None;
    }

    /// The press a release makes has come and gone, if there was one.
    pub(crate) fn clicks_landed(&mut self) {
        self.clicks.over = None;
    }

    /// Notes a press on item `name` of pane `id`, and says whether it's the second of a
    /// double-click there.
    pub(crate) fn second_click(&mut self, id: u64, name: &std::ffi::OsStr, d: &Drag, tx: &Tx) -> bool {
        let (now, at) = (tx.clock(), d.window_point());
        let second = self.clicks.item.take().is_some_and(|(pane, last, then, p)| {
            pane == id
                && last == name
                && now - then <= double_click_interval()
                && (at[0] - p[0]).abs() <= SLOP
                && (at[1] - p[1]).abs() <= SLOP
        });
        if !second {
            self.clicks.item = Some((id, name.to_os_string(), now, at));
        }
        second
    }

    /// The press on an item became a drag, so the next is a new click.
    pub(crate) fn click_dragged(&mut self, d: &Drag) {
        if d.dx.hypot(d.dy) > SLOP {
            self.clicks.item = None;
        }
    }
}

/// Clicks for a control. `down`: whether it needs the button's Down at all (`Look::press`, the
/// setting), so with the setting off it's a plain Rune button.
pub(crate) trait Click: Sized {
    /// A control that does `f` when clicked.
    fn on_click(self, down: bool, f: impl Fn(&mut State, &mut Tx) + 'static) -> Self;
    /// And `double` on the second of two quick clicks (after `f`).
    fn on_double_click(self, down: bool, f: impl Fn(&mut State, &mut Tx) + 'static, double: impl Fn(&mut State, &mut Tx) + 'static)
    -> Self;
    /// A surface that does `f` when clicked, and isn't a control (`El::on_background_press`).
    fn on_background_click(self, down: bool, f: impl Fn(&mut State, &mut Tx) + 'static) -> Self;
}

impl Click for El {
    fn on_click(self, down: bool, f: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        let f = std::rc::Rc::new(f);
        let press = f.clone();
        let e = self.on_press_tx(move |s: &mut State, tx| {
            if !s.click_over(tx) {
                press(s, tx);
            }
        });
        if down { hear_down(e, move |s, _, tx| f(s, tx)) } else { e }
    }

    fn on_double_click(self, down: bool, f: impl Fn(&mut State, &mut Tx) + 'static, double: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        let double = std::rc::Rc::new(double);
        let f = std::rc::Rc::new(f);
        let (press, second) = (f.clone(), double.clone());
        let e = self
            .on_press_tx(move |s: &mut State, tx| {
                if !s.click_over(tx) {
                    press(s, tx);
                }
            })
            .on_double_press_tx(move |s: &mut State, tx| {
                if !s.click_over(tx) {
                    second(s, tx);
                }
            });
        if !down {
            return e;
        }
        hear_down(e, move |s, d, tx| {
            f(s, tx);
            if d.clicks % 2 == 0 {
                double(s, tx);
            }
        })
    }

    fn on_background_click(self, down: bool, f: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        let f = std::rc::Rc::new(f);
        let press = f.clone();
        let e = self.on_background_press_tx(move |s: &mut State, tx| {
            if !s.click_over(tx) {
                press(s, tx);
            }
        });
        if down { hear_down(e, move |s, _, tx| f(s, tx)) } else { e }
    }
}

/// `e` running `f` as the button goes down on it, when clicks act then.
fn hear_down(e: El, f: impl Fn(&mut State, &Drag, &mut Tx) + 'static) -> El {
    e.on_drag(move |s: &mut State, d: &mut Drag, tx| {
        tx.instant();
        let d = *d;
        s.click_down(&d, tx, |s, tx| f(s, &d, tx));
        if d.phase == Phase::Move {
            // Nothing follows the pointer; the release commits.
            tx.live_only();
        }
    })
}

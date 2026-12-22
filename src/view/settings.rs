//! The Settings page (`settings.rs`): a row per setting, a switch or its choices on the right.

use super::*;
use crate::settings::{Pref, Value};

pub(super) fn settings_view(s: &State, at: usize, l: Look) -> El {
    // The page hears the button go down even with clicks set to act on the release, so the switch
    // that sets that is one control before and after its own click.
    let l = Look { press: true, ..l };
    let mut rows = col().key("settings-rows").w_full().px(8.0).py(8.0);
    for (i, p) in Pref::ALL.into_iter().enumerate() {
        rows = rows.child(pref_row(s, p, i == at, l));
    }
    let button = |label: String, key: &'static str, primary: bool, f: fn(&mut State, &mut rune::Tx)| {
        let b = text(label)
            .key(key)
            .role("button")
            .font(TextStyle::new(13.0, 500.0))
            .px(14.0)
            .py(6.0)
            .radius(6.0)
            .cursor(Cursor::Pointer)
            .on_click(l.press, move |s: &mut State, tx| {
                tx.instant();
                f(s, tx);
            });
        if primary { b.color(Color::WHITE).fill(l.accent) } else { b.color(l.t.text).fill(l.t.control_off).hover(l.t.hover) }
    };
    let foot = row()
        .key("settings-buttons")
        .w_full()
        .px(16.0)
        .py(12.0)
        .center_y()
        .child(button(format!("Open {}", crate::config::FILE), "settings-file", false, |s, tx| {
            s.prefs = None;
            s.run(Cmd::OpenSettings, tx);
        }))
        .child(el().grow(1.0))
        .child(button("Done".into(), "settings-done", true, |s, _| s.prefs = None));
    let panel = overlay_card("settings", "Settings", 480.0, l, |s: &mut State| s.prefs = None)
        .focusable(true)
        .no_focus_ring()
        .active_descendant(pref_key(Pref::ALL[at.min(Pref::ALL.len() - 1)]))
        .on_key(|s: &mut State, ev: &rune::KeyEvent, tx: &mut rune::Tx| s.prefs_key(ev, tx))
        .child(row().h(44.0).px(16.0).center_y().child(text("Settings").font(TextStyle::new(15.0, 600.0)).color(l.t.text)))
        .child(hr(l))
        .child(rows)
        .child(hr(l))
        .child(foot);
    overlay_layer("settings-layer", panel)
}

fn pref_key(p: Pref) -> String {
    format!("pref-{}", p.id().1)
}

/// A setting: a switch is clicked anywhere on its row.
fn pref_row(s: &State, p: Pref, at: bool, l: Look) -> El {
    let value = p.get(&s.settings);
    let mut words = col().grow(1.0).min_w(0.0).gap(1.0).child(text(p.title()).font(BODY).color(l.t.text).truncate());
    if let Some(d) = p.detail() {
        words = words.child(text(d).font(SMALL).color(l.t.text_secondary).truncate());
    }
    let mut r = row().key(pref_key(p)).label(p.title()).w_full().min_h(36.0).px(8.0).py(5.0).gap(12.0).center_y().radius(6.0);
    if let Some(d) = p.detail() {
        r = r.description(d);
    }
    // The row the keys act on.
    if at {
        r = r.fill(l.t.hover);
    }
    match value {
        Value::On(on) => {
            let knob = el().w(14.0).h(14.0).radius(7.0).fill(Color::WHITE);
            let track = row().w(32.0).h(18.0).px(2.0).radius(9.0).center_y().a11y_hidden();
            let track = if on {
                track.fill(l.accent).child(el().grow(1.0)).child(knob)
            } else {
                track.fill(l.t.text_secondary.alpha(0.45)).child(knob)
            };
            r.role("switch")
                .checked(on)
                .cursor(Cursor::Pointer)
                .on_click(l.press, move |s: &mut State, tx| {
                    let Value::On(on) = p.get(&s.settings) else { return };
                    s.set_pref(p, Value::On(!on), tx);
                })
                .child(words)
                .child(track)
        }
        Value::Choice(now) => {
            let mut pills = row().gap(2.0).px(2.0).py(2.0).radius(6.0).fill(l.t.control_off);
            for (i, name) in p.choices().into_iter().enumerate() {
                let on = i == now;
                let pill = row()
                    .key(format!("{}-{i}", pref_key(p)))
                    .role("radio")
                    .label(name)
                    .checked(on)
                    .h(22.0)
                    .px(10.0)
                    .center()
                    .radius(4.0)
                    .cursor(Cursor::Pointer)
                    .on_click(l.press, move |s: &mut State, tx| s.set_pref(p, Value::Choice(i), tx))
                    .child(text(name).font(SMALL).color(if on { l.t.text } else { l.t.text_secondary }));
                pills = pills.child(if on { pill.fill(l.t.card).border(1.0, l.t.card_border) } else { pill.hover(l.t.hover) });
            }
            r.role("radiogroup").child(words).child(pills)
        }
    }
}

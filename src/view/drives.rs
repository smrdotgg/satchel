//! The Drives ("This PC" on Windows) view: a responsive grid of drive cards, each with its
//! icon, name, storage usage bar (blue normally, red at or above 90% used), and free/total
//! space summary.

use super::*;
use crate::drives::{Drive, DriveKind};

/// Card sizing and spacing in points.
const PAD: f32 = 16.0;
const GAP: f32 = 10.0;
const CARD_MIN_W: f32 = 256.0;
const CARD_MAX_W: f32 = 340.0;
const CARD_H: f32 = 84.0;
const ICON_S: f32 = 42.0;

/// Blue usage bar fill (under the low-space threshold).
fn bar_blue(dark: bool) -> Color {
    if dark { rune::oklch(0.64, 0.16, 245.0) } else { rune::oklch(0.56, 0.17, 245.0) }
}

/// Red usage bar fill (at or above `drives::LOW_SPACE_THRESHOLD`, 90% used).
fn bar_red(dark: bool) -> Color {
    if dark { rune::oklch(0.62, 0.19, 25.0) } else { rune::oklch(0.54, 0.20, 25.0) }
}

/// How many columns of drive cards fit in a pane `width` points wide, and each card's width.
fn layout_cols(width: f32) -> (usize, f32) {
    let w = if width.is_finite() && width > 0.0 && width < 100_000.0 { width } else { 800.0 };
    let avail = (w - 2.0 * PAD).max(CARD_MIN_W);
    let cols = ((avail + GAP) / (CARD_MIN_W + GAP)).floor().max(1.0) as usize;
    let card_w = ((avail - GAP * (cols - 1) as f32) / cols as f32).floor().clamp(CARD_MIN_W, CARD_MAX_W);
    (cols, card_w)
}

/// The active pane's cursor drive card key (selected or not, as `active_row`'s), for assistive
/// technology (`active_descendant`).
pub(super) fn active_drive(s: &State) -> Option<String> {
    let f = s.cur();
    let d = f.drives.as_ref()?;
    let idx = *d.visible.get(d.sel)?;
    Some(format!("drive-{idx}"))
}

pub(super) fn drives_view(s: &State, f: &Folder, c: Ctx) -> El {
    let (id, l) = (c.id, c.l);
    let pane_w = if c.list[2] > 0.0 { c.list[2] } else { c.w };
    let (cols, card_w) = layout_cols(pane_w);
    f.grid_cols.set(cols);

    let mut base = col()
        .key(f.list_key())
        .role("listbox")
        .label(crate::drives::TITLE)
        .focusable(true)
        .no_focus_ring()
        .on_key(|s: &mut State, ev: &rune::KeyEvent, tx: &mut rune::Tx| crate::timing::key(s, ev, tx))
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        // A click beside the cards (they take their own) deselects.
        .on_background_click(l.press, move |s: &mut State, tx| {
            if in_pane(s, id, tx)
                && let Some(drives) = s.cur_mut().drives.as_mut()
            {
                drives.deselect();
            }
        })
        .on_secondary_press(move |s: &mut State, press, tx| {
            if in_pane(s, id, tx) {
                s.drives_empty_menu(press, tx);
            }
        });
    if let Some(active) = active_drive(s) {
        base = base.active_descendant(active);
    }

    let Some(drives) = f.drives.as_ref() else {
        let msg = if f.is_loading() { "" } else { "No drives found" };
        return base.center().child(text(msg).font(BODY).color(l.t.text_secondary));
    };

    if drives.visible.is_empty() {
        let msg = if drives.items.is_empty() { "No drives found" } else { "No matching drives" };
        return base.center().child(text(msg).font(BODY).color(l.t.text_secondary));
    }

    let heading = format!("Devices and drives ({})", drives.visible.len());
    let mut body =
        col().w_full().px(PAD).py(PAD).gap(GAP).child(text(heading).role("heading").level(2).font(SMALL).color(l.t.text_secondary).pb(2.0));

    let total = drives.visible.len();
    for chunk in drives.visible.chunks(cols).enumerate() {
        let (row_ix, indices) = chunk;
        let mut r = row().role("none").w_full().gap(GAP);
        for (col_ix, &item_ix) in indices.iter().enumerate() {
            let vis_ix = row_ix * cols + col_ix;
            let selected = !drives.none && vis_ix == drives.sel;
            r = r.child(drive_card(&drives.items[item_ix], item_ix, vis_ix, total, selected, card_w, c));
        }
        body = body.child(r);
    }

    let scroll = f.scroll.clone();
    base.scroll(ScrollSpec { stick_bottom: false }).on_scroll_offset(move |at: ScrollPos| scroll.set(at.offset[1])).child(body)
}

fn drive_card(d: &Drive, item_ix: usize, vis_ix: usize, total: usize, selected: bool, card_w: f32, c: Ctx) -> El {
    let (id, l) = (c.id, c.l);
    let low = d.is_low_space();
    let pct = d.used_fraction().map(|f| format!("{}%", (f * 100.0).round() as u32));

    let mut top = row()
        .w_full()
        .center_y()
        .gap(6.0)
        .child(text(d.name.clone()).font(TextStyle::new(13.0, 500.0)).color(l.t.text).truncate().grow(1.0).min_w(0.0));
    if let Some(pct_text) = pct {
        let pct_color = if low { bar_red(l.dark) } else { l.t.text_secondary };
        top = top.child(text(pct_text).font(NUM).color(pct_color));
    }
    if d.eject {
        let vol = d.to_volume();
        let name = d.name.clone();
        top = top.child(
            text("⏏")
                .key(format!("drive-eject-{item_ix}"))
                .role("button")
                .label(format!("Eject {name}"))
                .font(SMALL)
                .color(l.t.text_secondary)
                .w(18.0)
                .h(18.0)
                .align(Align::Center)
                .radius(4.0)
                .hover(l.t.hover)
                .help(format!("Eject “{name}”"))
                .on_click(l.press, move |s: &mut State, tx| {
                    if in_pane(s, id, tx) {
                        s.eject(vol.clone());
                    }
                }),
        );
    }

    let mut bottom =
        row().w_full().center_y().gap(6.0).child(text(d.space_text()).font(NUM).color(l.t.text_secondary).truncate().grow(1.0).min_w(0.0));
    if let Some(sub) = d.subtitle() {
        bottom = bottom.child(text(sub).font(SMALL).color(l.t.text_secondary.alpha(0.7)).truncate());
    }

    let info = col().grow(1.0).min_w(0.0).gap(6.0).child(top).child(usage_bar(d, item_ix, l)).child(bottom);

    let card = row()
        .key(format!("drive-{item_ix}"))
        .role("option")
        .focus_selected(selected)
        .position_in_set(vis_ix + 1, total)
        .w(card_w)
        .h(CARD_H)
        .px(12.0)
        .py(10.0)
        .gap(12.0)
        .center_y()
        .radius(8.0)
        .cursor(Cursor::Pointer)
        .child(drive_icon(d, l).a11y_hidden())
        .child(info)
        .on_double_click(
            l.press,
            move |s: &mut State, tx| {
                if in_pane(s, id, tx)
                    && let Some(drives) = s.cur_mut().drives.as_mut()
                {
                    drives.select(vis_ix);
                }
            },
            move |s: &mut State, tx| {
                if in_pane(s, id, tx) {
                    if let Some(drives) = s.cur_mut().drives.as_mut() {
                        drives.select(vis_ix);
                    }
                    s.open_selected();
                }
            },
        )
        .on_secondary_press(move |s: &mut State, press, tx| {
            if in_pane(s, id, tx) {
                s.drive_menu(vis_ix, press, tx);
            }
        });

    match (selected, c.focused) {
        (true, true) => card.fill(l.accent.alpha(if l.dark { 0.16 } else { 0.10 })).border(1.5, l.accent),
        (true, false) => card.fill(l.t.control_off).border(1.5, l.t.separator),
        (false, _) => card.fill(l.t.card).border(1.0, l.t.card_border).hover(l.t.hover),
    }
}

/// The horizontal usage bar: blue normally, red when usage reaches `LOW_SPACE_THRESHOLD` (90%).
fn usage_bar(d: &Drive, item_ix: usize, l: Look) -> El {
    let track = row()
        .key(format!("drive-bar-{item_ix}"))
        .w_full()
        .h(10.0)
        .radius(3.0)
        .fill(l.t.control_off)
        .border(1.0, l.t.separator)
        .a11y_hidden();

    let Some(frac) = d.used_fraction() else {
        return track;
    };
    if frac <= 0.0 {
        return track;
    }
    let fill_color = if d.is_low_space() { bar_red(l.dark) } else { bar_blue(l.dark) };
    if frac >= 0.999 {
        return track.child(el().grow(1.0).min_w(0.0).h_full().radius(2.0).fill(fill_color));
    }
    let used_w = frac.max(0.02);
    let free_w = (1.0 - used_w).max(0.0);
    track.child(el().grow(used_w).min_w(2.0).h_full().radius(2.0).fill(fill_color)).child(el().grow(free_w).min_w(0.0).h_full())
}

/// Drive icon (42×42 pt), drawn from plain shapes to match `view/grid.rs::type_icon`.
fn drive_icon(d: &Drive, l: Look) -> El {
    let s = ICON_S;
    let body_fill = if l.dark { rune::oklch(0.36, 0.015, 250.0) } else { rune::oklch(0.84, 0.015, 250.0) };
    let face_fill = if l.dark { rune::oklch(0.28, 0.015, 250.0) } else { rune::oklch(0.72, 0.015, 250.0) };
    let led = if d.is_low_space() { bar_red(l.dark) } else { bar_blue(l.dark) };
    let boxed = el().w(s).h(s);
    match d.kind {
        DriveKind::Optical => boxed
            .child(el().absolute(4.0, 4.0).w(34.0).h(34.0).radius(17.0).fill(body_fill).border(1.0, l.t.separator))
            .child(el().absolute(15.0, 15.0).w(12.0).h(12.0).radius(6.0).fill(l.t.card).border(1.0, l.t.separator)),
        DriveKind::Removable => boxed
            .child(el().absolute(13.0, 4.0).w(16.0).h(10.0).radius(2.0).fill(face_fill).border(1.0, l.t.separator))
            .child(el().absolute(10.0, 12.0).w(22.0).h(25.0).radius(4.0).fill(body_fill).border(1.0, l.t.separator))
            .child(el().absolute(18.0, 28.0).w(6.0).h(3.0).radius(1.5).fill(led)),
        DriveKind::Network => boxed
            .child(el().absolute(3.0, 7.0).w(36.0).h(22.0).radius(5.0).fill(body_fill).border(1.0, l.t.separator))
            .child(el().absolute(5.0, 21.0).w(32.0).h(6.0).radius(2.0).fill(face_fill))
            .child(el().absolute(30.0, 22.5).w(4.0).h(3.0).radius(1.5).fill(led))
            .child(el().absolute(20.0, 29.0).w(2.0).h(6.0).fill(l.t.text_secondary))
            .child(el().absolute(10.0, 34.0).w(22.0).h(2.0).radius(1.0).fill(l.t.text_secondary)),
        DriveKind::Fixed | DriveKind::RamDisk | DriveKind::Other => boxed
            .child(el().absolute(3.0, 9.0).w(36.0).h(24.0).radius(5.0).fill(body_fill).border(1.0, l.t.separator))
            .child(el().absolute(5.0, 24.0).w(32.0).h(7.0).radius(2.0).fill(face_fill))
            .child(el().absolute(8.0, 26.5).w(14.0).h(2.0).radius(1.0).fill(l.t.text_secondary.alpha(0.5)))
            .child(el().absolute(30.0, 26.0).w(4.0).h(3.0).radius(1.5).fill(led)),
    }
}

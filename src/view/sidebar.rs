//! The sidebar: favorites, then Locations (volumes), each a place row with its context menu and drags.

use super::*;

pub(super) fn sidebar(s: &State, l: Look, under_titlebar: bool) -> El {
    // A source list: each place is an option, the folder on screen the selected one. Favorites
    // first (the user's, in their order), then Locations (mounted volumes). It scrolls when
    // they don't all fit; folders dropped on it become favorites.
    let mut outer = col()
        .key("sidebar-pane")
        .w(SIDEBAR_W)
        .h_full()
        .fill(l.sidebar)
        .on_drop_files(|s: &mut State, files, tx| {
            tx.instant();
            s.side.drop_hover = false;
            s.drop_on_sidebar(files);
        })
        .on_drop_hover(|s: &mut State, over, tx| {
            tx.instant();
            s.side.drop_hover = over;
        });
    if s.side.drop_hover {
        outer = outer.border(2.0, l.accent);
    }
    outer = outer.child(el().key("sidebar-drag").w_full().h(if under_titlebar { BAR_H } else { 10.0 }).window_drag());
    let section = |name: &'static str| text(name).font(SMALL).color(l.t.text_secondary).px(8.0).pt(6.0).pb(4.0).a11y_hidden();
    let mut c = col()
        .key("sidebar")
        .role("listbox")
        .label("Places")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .pb(10.0)
        .px(8.0)
        .gap(1.0)
        .scroll(ScrollSpec { stick_bottom: false });
    c = c.child(section("Favorites"));
    for i in 0..s.places.len() {
        c = c.child(place_row(s, i, l));
    }
    if let Some(path) = &s.trash_place {
        c = c.child(trash_row(s, path, l));
    }
    c = c.child(section("Locations")).child(drives_row(s, l));
    for i in s.places.len()..s.place_count() {
        c = c.child(place_row(s, i, l));
    }
    outer.child(c).child(settings_row(s, l)).child(hr(l)).child(version_footer(l))
}

/// Subtle bottom-of-sidebar footer aligned with the 28 pt status bar: shows the current
/// version and opens the Updates modal on click.
fn version_footer(l: Look) -> El {
    let ver = format!("v{}", crate::update::current_version());
    row()
        .key("version-button")
        .role("button")
        .label(format!("Satchel {ver} — Check for Updates"))
        .w_full()
        .h(28.0)
        .px(12.0)
        .gap(6.0)
        .center_y()
        .hover(l.t.hover)
        .cursor(Cursor::Pointer)
        .on_click(l.press, |s: &mut State, tx| {
            tx.instant();
            s.open_updates();
        })
        .child(text(ver).font(NUM).color(l.t.text_secondary).grow(1.0).min_w(0.0))
        .child(text("Updates").font(SMALL).color(l.t.text_secondary.alpha(0.75)))
}

/// Settings, at the foot of the sidebar whatever scrolls above it.
fn settings_row(s: &State, l: Look) -> El {
    let keys = s.keymap.label(Cmd::Settings);
    let item = row()
        .key("settings-button")
        .role("button")
        .label("Settings")
        .w_full()
        .h(28.0)
        .px(12.0)
        .gap(6.0)
        .center_y()
        .hover(l.t.hover)
        .cursor(Cursor::Pointer)
        .on_click(l.press, |s: &mut State, tx| {
            tx.instant();
            s.run(Cmd::Settings, tx);
        })
        .child(text("Settings").font(BODY).color(l.t.text).truncate().grow(1.0).min_w(0.0));
    if keys.is_empty() {
        return item;
    }
    item.child(text(keys.clone()).font(SMALL).color(l.t.text_secondary.alpha(0.6)).a11y_hidden()).shortcut_hint(keys)
}

/// Sidebar item `i` (favorites first, then volumes): a click goes there, a right-click opens
/// its menu, a favorite drags up or down to reorder, a volume that can be ejected has ⏏.
pub(super) fn place_row(s: &State, i: usize, l: Look) -> El {
    let Some((name, path)) = s.place_at(i) else { return el() };
    let fav = i < s.places.len();
    let here = path == s.cur().cwd;
    let missing = fav && s.side.is_missing(&path);
    let color = if missing { l.t.text_secondary.alpha(0.5) } else { l.t.text };
    let mut item = row()
        .key(format!("place-{i}"))
        .role("option")
        .focus_selected(here)
        .h(26.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(5.0)
        .cursor(Cursor::Pointer)
        .on_secondary_press(move |s: &mut State, press, tx| {
            tx.instant();
            s.sidebar_menu(i, press, tx);
        })
        .child(text(name).font(BODY).color(color).truncate().grow(1.0).min_w(0.0));
    if missing {
        item = item.help(format!("{} isn't there any more", fs::pretty(&path)));
    }
    let go = move |s: &mut State, tx: &mut rune::Tx| {
        tx.instant();
        s.go_place(i);
    };
    item = if fav {
        // It drags too, so the click and the drag share the handler.
        item.on_press_tx(move |s: &mut State, tx| {
            if !s.click_over(tx) {
                go(s, tx);
            }
        })
        .on_drag(move |s: &mut State, d: &mut Drag, tx| {
            s.click_down(d, tx, go);
            s.drag_favorite(i, d, tx);
        })
    } else {
        item.on_click(l.press, go)
    };
    let hint = Cmd::ALL.get(Cmd::ALL.iter().position(|&c| c == Cmd::Place1).unwrap_or(0) + i).filter(|c| c.place() == Some(i));
    if let Some(&cmd) = hint {
        let label = s.keymap.label(cmd);
        if !label.is_empty() {
            // Read as the place's shortcut, not as part of its name.
            item = item.child(text(label.clone()).font(SMALL).color(l.t.text_secondary.alpha(0.6)).a11y_hidden()).shortcut_hint(label);
        }
    }
    if let Some(v) = i.checked_sub(s.places.len()).filter(|&v| s.volumes.get(v).is_some_and(|v| v.eject)) {
        let (name, path) = (s.volumes[v].name.clone(), s.volumes[v].path.clone());
        item = item.child(
            text("⏏")
                .key(format!("eject-{v}"))
                .role("button")
                .label(format!("Eject {name}"))
                .font(BODY)
                .color(l.t.text_secondary)
                .w(18.0)
                .align(Align::Center)
                .radius(4.0)
                .hover(l.t.hover)
                .help(format!("Eject “{name}”"))
                .on_click(l.press, move |s: &mut State, tx| {
                    tx.instant();
                    s.eject_at(&path);
                }),
        );
    }
    match s.side.drag {
        // Where the dragged favorite would land, and the favorite itself, dimmed.
        Some((from, _)) if fav && from == i => item.fill(l.t.control_off).opacity(0.6),
        Some((_, to)) if fav && to == i => item.fill(l.accent.alpha(0.22)),
        _ if here => item.fill(l.t.control_off),
        _ => item.hover(l.t.hover),
    }
}

/// The Drives / This PC entry at the top of Locations: opens the Drives view showing all
/// mounted disks and their usage bars.
pub(super) fn drives_row(s: &State, l: Look) -> El {
    let here = s.cur().is_drives();
    let item = row()
        .key("place-drives")
        .role("option")
        .focus_selected(here)
        .h(26.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(5.0)
        .cursor(Cursor::Pointer)
        .on_click(l.press, |s: &mut State, tx| {
            tx.instant();
            s.go_drives(tx);
        })
        .child(text(crate::drives::TITLE).font(BODY).color(l.t.text).truncate().grow(1.0).min_w(0.0));
    if here { item.fill(l.t.control_off) } else { item.hover(l.t.hover) }
}

/// The Trash (Linux's home trash, macOS's `~/.Trash`; none on Windows): below the favorites,
/// not one of them (no ⌘ number, no reordering). A click opens it; its menu also empties it.
pub(super) fn trash_row(s: &State, path: &std::path::Path, l: Look) -> El {
    let here = path == s.cur().cwd;
    let item = row()
        .key("place-trash")
        .role("option")
        .focus_selected(here)
        .h(26.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(5.0)
        .cursor(Cursor::Pointer)
        .on_click(l.press, |s: &mut State, tx| {
            tx.instant();
            if s.unavailable(Cmd::GoTrash).is_none() {
                s.run(Cmd::GoTrash, tx);
            }
        })
        .on_secondary_press(|s: &mut State, press, tx| {
            tx.instant();
            s.trash_menu(press, tx);
        })
        .child(text(crate::trash::BIN).font(BODY).color(l.t.text).truncate().grow(1.0).min_w(0.0));
    if here { item.fill(l.t.control_off) } else { item.hover(l.t.hover) }
}

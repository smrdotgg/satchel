# Gaps met by the window's own drawing and the pointer

What's marked *seen* changes something for whoever uses it; the rest is only a longer way round.

## Drawing

- **Text looks lighter than before on Linux** (*seen*). The same Inter at the same sizes and weights, but `ui`
  hands FreeType's coverage to the GPU as it comes, where the version before thickened small light text a
  little. It shows most in white on a colour: the extension on a file's icon. There's no setting for it.
- **Letters sit on whole pixels, lines too.** FreeType rounds a line's height up, so text in a box of its own
  height stands up to a pixel low. `Look.sit` and `Look.lift` work out by how much and move it back. A shape
  that ends between two pixels is blurred, so `Look.whole` puts every shape on whole ones.
- **Tooltips are Satchel's own** on every system. On macOS they were AppKit's.
- **A start waits for the graphics card.** `ui` sets it up on the window's own thread before the first frame, and
  can't be told to do it beside something else. It's most of what a start takes; Satchel's own part is about 8 ms.
- **The title bar on macOS isn't see-through** and the window can't be moved by the path bar (*seen*): `ui` has no
  word for either.

## The pointer

- **Only the topmost thing that listens hears a press or the wheel,** even if it has no use for it. So a column's
  title passes the right button on to the header by itself (`on_down_over`), and so do the buttons over a list.
- **Moves and clicks carry no modifiers on Linux.** `src/host/` asks for them.
- **On X11 the wheel comes a notch at a time**, so a touchpad that scrolled smoothly before scrolls in steps
  (*seen*). A notch is five times as far as `ui` says, which is what it was before; on Wayland a finger's way is
  left as it is.
- **Nothing says that the pointer left the window** on X11, Wayland and Windows. `src/host/` hears it and passes
  it on.
- **No pointer shapes on Linux.** `ui` takes them and does nothing. On X11 Satchel sets them itself, from the server's
  own cursor font and not the desktop's theme (*seen*). On Wayland the pointer is always an arrow (*seen*); it
  needs `wp_cursor_shape_v1`.
- **A drag of rows on macOS becomes the system's as the pointer leaves the window**, not before: `ui` has the mouse
  until then.
- **A move redraws what it's over.** `ui` finds out what's under the pointer from a frame, so each move that changes
  it builds one.

## Keys, focus and windows

- **No call to give a field the keys, or to take them.** `ui` moves them only while it handles an event or by the
  order of its fields. `src/window.blood` steps an event of its own through it until the wanted field has them.
- **Nothing tells of the system's light and dark.** `src/host/tone.blood` listens for it.
- **No way to bring a window forward.** `src/host/raise.blood` does it: `_NET_ACTIVE_WINDOW`, `xdg_activation_v1`,
  `activateIgnoringOtherApps:`, `SetForegroundWindow`. On Wayland without a token from the app that asked, nothing
  is allowed to: the window stays where it is and nothing asks for attention.
- **The functions a view hands over can't use a service**, so nothing in them can read the clock or the disk. They
  only send a `Msg`, which is what a view should do anyway.

Not tried: macOS and Windows (compiled only), and Wayland beyond the small compositor in `src/host`'s tests.

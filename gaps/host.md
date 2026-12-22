# What `ui` leaves out, and what Satchel does instead

Everything here is worked around in `src/host/`; nothing in `pkg/` is touched.

## Linux on X11

- **Buttons.** `ui` reports the left button and the vertical wheel, and drops the rest. Satchel grabs
  the others on each window over a connection of its own and hands right, middle and the
  horizontal wheel back to `ui`; Back and Forward it takes itself. Nothing to notice.
- **Modifiers on clicks.** `ui`'s clicks and moves carry none on Linux. `Host.mods()` asks the server
  at each click.
- **Drops.** `ui` drops every message but the close button's, so no drag can land on its windows.
  They name a window of Satchel's to send to (`XdndProxy`), which every toolkit honours. A program
  that doesn't know that part of the protocol can't drop on Satchel.
- **Drags out.** `ui` has none. Satchel runs the protocol itself, driven by what `ui` hears of the
  pointer. There's no picture of the files under the pointer, only the pointer's own shape.
- **Clipboard.** `ui` holds text only, and blocks for up to 100 ms on whoever owns the clipboard
  when a text field is pasted into. Satchel holds files and text itself and serves them from a thread, so
  that a field in Satchel can paste what Satchel copied.

## macOS (compiled, never run)

- **Buttons, drops, drags out.** `ui`'s view answers none of AppKit's messages for them. Satchel
  adds the methods to `ui`'s own classes at run time (`src/host/mac_taught.blood`), and AppKit
  then calls Satchel. If `ui` grows one of them itself, `ui`'s wins.
- **A drag of Satchel's own over its own windows.** AppKit may hold on to the loop until the button
  comes up. If it does, the drop still arrives, but the row under the pointer isn't lit on the way
  and `Host.hover`'s answer isn't asked for. A real Mac has to say.
- **A quick flick.** The release can come before AppKit's drag has the mouse, which then waits for
  another and eats the keyboard until Esc. Satchel posts the release again when the button is up at
  the start of a drag, or when the window hears it during one.
- **Cut.** The Mac's pasteboard has no word for it. Satchel adds one of its own, so a cut in Satchel
  pasted in Finder copies.
- **Large pasteboards** are read where the paste happens, on the main thread.

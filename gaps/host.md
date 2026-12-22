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

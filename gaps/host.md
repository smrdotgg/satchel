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

## Linux on Wayland (tested on a small compositor written for it, never on GNOME, KDE or sway)

- **The connection.** `ui` keeps its display to itself. Every listener it adds goes through
  `wl_proxy_add_listener`, so Satchel's binary has a function of that name that passes each call on and
  learns `ui`'s seat and data device from it (`src/host/wl.blood`). The graphics driver's calls come by
  there too and are left alone. If `ui` ever adds its listeners another way, these features go quiet
  and nothing else changes.
- **Buttons, sideways wheel, modifiers.** From a pointer and a keyboard of Satchel's own on `ui`'s seat.
  Nothing to notice.
- **Held keys.** `ui` repeats them only from a wait with a timeout, and Satchel's has none. While a key is
  held the wait ends in time for its next repeat; otherwise it never does.
- **Drops.** `ui` turns every drag away; Satchel's answer comes right after and stands. `ui`'s data device
  is of a version that knows only copies, so the pointer shows a copy whatever Shift says, and the
  program the files come from hears of a copy. What Satchel does with them is its own choice.
- **Drags out.** Copy and move both work. There's no picture of the files under the pointer.
- **Files on the clipboard** still go through X11, so through XWayland. Desktops pass them on to
  Wayland programs only at times (KDE only while an X11 window is active, as far as we know), and with
  no XWayland they stay inside Satchel. The parts for doing it properly are here (a source, and reading
  an offer), but a text field in Satchel couldn't paste what Satchel copied: `ui` waits for the answer on
  the thread that has to give it.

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

## Windows (compiled, never linked or run)

- **Buttons.** `ui`'s window procedure handles the left button and the wheels only. Satchel takes the
  others out of the thread's messages on their way to it (`WH_GETMESSAGE`).
- **The window's handle.** `ui` doesn't give it out. Satchel looks for `ui`'s window class among its own
  process's windows, so a change of that name in `ui` turns all of this off.
- **Drops.** The window takes them from just after its first frame, since the first one loads half
  the shell.
- **A drag of Satchel's own.** Windows runs it inside one call, and `ui` draws only from the loop, which
  waits for that call. Until the button comes up Satchel's windows don't redraw: the row under the
  pointer isn't lit, a copy that's running shows no progress, and `Host.hover`'s answer isn't asked
  for. The drop itself arrives.
- **Clipboard.** Read and written on the main thread. If another program has it open, Satchel tries for
  up to 50 ms.
- **Calls through an address.** Blood lets only a root (`main`, a test, a C function) provide a
  service with an `@indirect` call, and leaves a C function out of the program unless its address is
  taken. COM is nothing but such calls, so each is a C function of Satchel's own
  (`src/host/win_com.blood`). Nothing to notice.
- **Logging off or shutting down.** `ui` doesn't answer `WM_QUERYENDSESSION`, so Windows ends Satchel
  without its quit: an operation that's running isn't recorded as cut short. Satchel can't mend it
  from the side, since the quit runs in the loop and Windows waits inside a call.

## Signals (Linux and macOS)

- **What a handler can reach.** Blood has no variables outside functions, so a signal handler can't
  look up the pipe it writes to. (Wayland's listeners have the same trouble, and use 251.) Satchel puts the pipe's end at descriptor 250, if that's free when
  it starts; if it isn't, it says so and the signals keep their default action. Nothing to notice.
- **`std.sys.Signals`** wasn't used: it blocks the signals on one thread only, and the others would
  still end the program.

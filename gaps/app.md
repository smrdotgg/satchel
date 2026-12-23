# Gaps met by the main loop and the windows

- **No public command for focus or scrolling.** `ui` moves the keys and scrolls only while it handles an
  event. `src/window.blood` steps events of its own for the keys, and the views place each list where the
  state says (`gaps/frame.md`). Nothing to notice.
- **No key hook for a window.** `ui` gives keys to whatever has them and drops the rest. `src/window.blood`
  turns the raw event into a key itself (`Window.event_input`) and asks Satchel first while no field has the
  keys. Nothing to notice.
- **No place for a new window.** `Window.open` takes a size only: where a window opens "beside" the one it
  came from is up to the system.
- **No way to bring a window forward.** `src/host/raise.blood` does it on each system (`gaps/frame.md`).

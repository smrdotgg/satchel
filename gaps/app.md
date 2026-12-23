# Gaps met by the main loop and the windows

- **No public command for focus or scrolling.** `ui` moves the keys and scrolls only while it handles an
  event, so `Fx.Focus`, `Blur`, `ScrollTo`, `Reveal` and `ScrollPage` are left by the state and not carried out
  yet. Until the views have a way (state they read as they're built, or a list of their own), the
  cursor can be off screen after an arrow key, and a folder doesn't open at its old scroll.
- **No key hook for a window.** `ui` gives keys to whatever has them and drops the rest. `src/window.blood`
  turns the raw event into a key itself (`Window.event_input`) and asks Satchel first while no field has the
  keys. Nothing to notice.
- **No place for a new window.** `Window.open` takes a size only: where a window opens "beside" the one it
  came from is up to the system.
- **No way to bring a window forward.** When another app asks for a folder, the window used last shows it, and
  stays behind if it was behind. The request's activation token (`incoming.Ask.token`) isn't used.
  It needs a call in `src/host/`: `_NET_ACTIVE_WINDOW`, `xdg_activation_v1`,
  `activateIgnoringOtherApps:`, `SetForegroundWindow`.

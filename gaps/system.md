# What Blood leaves out for Open With, the folder default and incoming folders

Everything here is worked around in `src/openwith/`, `src/handler/`, `src/incoming/` and
`src/host/listen.blood`; nothing in `pkg/` is touched.

- **No D-Bus client** (anomalyco/blood#170). Satchel has its own, just large enough to serve
  `org.freedesktop.FileManager1` and ask the bus three things (`incoming/dbus.blood`,
  `incoming/linux.blood`). It reaches a bus through a Unix socket only (`unix:path=`,
  `unix:abstract=`), which is what desktops use. On a session bus reached another way (TCP, a program
  to run), "Show in folder" opens a new Satchel instead of a tab in the running one.
- **No threads that wait outside the task pool.** The pool wakes on a timer and has to be joined.
  `host/listen.blood` starts plain threads for the bus, the pipe, a program that hasn't ended yet and
  Windows' Open With dialog. Nothing to notice.
- **Starting programs takes text only**, and waits for them by polling. Satchel calls `posix_spawnp`
  itself, so a file's name reaches the app byte for byte, and a thread that sleeps waits for the end.
  Nothing to notice.
- **Folders are listed by a text path only.** An applications folder whose own path isn't UTF-8 and
  has no `mimeinfo.cache` can't be looked through, so its apps are missing from Open With.
- **A trait can't use system services.** The registry and Launch Services are services with a real
  layer each, and the tests put in made-up ones. Nothing to notice.
- **No address of text to keep in a C struct.** Windows' Open With dialog takes one, so the path is
  copied with `StrDupW`. Nothing to notice.
- **`ui` doesn't pass on "open documents" events.** Satchel installs its own Apple event handler from a
  class it makes as it starts (`incoming/mac.blood`). Nothing to notice.
- **`std.sys.Fs` errors have the words but not the number.** Some messages lack the "(os error 13)"
  at their end.

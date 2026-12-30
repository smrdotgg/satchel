# Architecture

A map for finding your way. What Satchel does is in `docs/GUIDE.md`; why, and what it must never do,
in `NORTHSTAR.md`. Each file's own `///` comment, above its `namespace`, says more about it.

## The shape

Satchel is one Blood package, `satchel`, drawn with Blood's `ui`. There is one UI thread and one
loop (`src/window.blood`). The loop owns the one `App` (`src/app.blood`: the running file
operation, undo and redo, the clipboard's files, the Jump history, whatever writes user data), and
each window has its own `State` (`src/app/state.blood`). A window reaches another only by mail
(`Mail`), read on the loop's next turn.

A turn of the loop does these in order, then sleeps in the kernel until something rings its bell or
a window has input:

1. land what the workers have answered (`State.land`, `App.land`);
2. hear what came from outside: signals, folders from other apps, volumes, light or dark;
3. hand over the mail and do what everyone asked for (`Shell.settle`);
4. draw the windows that changed (`satchel.view.window_view` builds the whole window from `State`);
5. take each window's input (`State.on`).

A handler never opens a window, touches the clipboard, moves the keys to a field or draws. It
changes `State` and says what it wants in `fx` (`Fx` for its own window, `AppFx` for what is no
single window's), and the loop does it. So tests run every command without a screen (`Rig`, in
`src/app/rig_tests.blood`).

Whatever reads or changes the disk runs on the desk's workers: listings, every file operation (the
inline rename, New Folder and New File too), Show Original's link read, Get Info's details. What's
left on the UI thread is small and named: starting other apps (`fs.open`, reveal), making the
settings file when it's opened, and one `lstat` per item for a drop's "same disk?" and for a pasted
list of paths.

## Modules

A module is a namespace. `foo.blood` holds what others use of it, `foo/*.blood` its parts, and
`foo_tests.blood` its tests.

| Area | Modules | What they own |
| --- | --- | --- |
| Entry | `main` | `--version`, `--restore-folder-default`, handing folders to a running Satchel (Windows), then the loop |
| | `window`, `window/` | The loop, and `ui`'s half of each window: which field has the keys (`keys`), the pointer and its tooltips (`pointer`, `rest`), the speed log's part (`timed`) |
| | `desk`, `work` | The worker threads, their lanes and stop flags; every kind of work and answer, joined |
| | `os`, `package`, `wake` | The system services as one name (`Os`), the C functions Satchel may call, posting an event from another thread |
| State | `app`, `app/` | The `App` and its lanes; a window's `State`, what it's told (`msg`, `on`), navigation (`nav`), keys and `run`/`unavailable` (`dispatch`), commands on files (`doing`, `acts` and the files beside them), the startup read (`boot`), and the window's side of every feature below |
| | `folder`, `folder/` | One folder on screen: listing, cursor, selection, filter, sort, history; `TabMemo`; the column view's columns |
| | `panes` | Tabs and split view |
| Commands | `commands`, `commands/` | The command table (`Cmd`: id, title, default keys), key chords and their labels, palette scoring |
| | `config`, `config/`, `json`, `toml` | `settings.json`: settings and key bindings, its writer, taking over an older `config.toml`; the JSON and TOML readers |
| | `settings` | The Settings page: which settings it has, changing one in every window |
| | `theme`, `mode` | The themes' names (`view/themes` has their colours) and UI modes: the presets (`macOS`, `Windows`) over five settings |
| | `click` | When a click acts, as the button goes down or comes up |
| | `palette`, `menu`, `confirm` | The palette, the in-window context menu, the one dialog |
| File ops | `ops`, `ops/` | The operation worker (`worker`), copies and moves (`copy`), undo and redo (`undo`), batch rename (`batch`), fingerprints (`print`), Empty Trash and Put Back (`trashed`), New File and Make Symbolic Link (`links`, `lnk`), Compress and Extract Here (`archive`) |
| | `leftovers` | What an operation cut short by quitting left: the record, and the next launch's note |
| | `archive`, `archive/` | The formats Compress writes and Extract Here reads (`zip`, `tar`), what an archive's entries may become on disk (refusing paths and links out of the folder, renaming invalid names, the bounds against bombs), and writing them without following links (`out`) |
| | `noclobber`, `noclobber/` | Renames and copies that never replace anything; file ids |
| | `trash`, `trash/` | Each platform's trash, and telling a disk with none (`recycle`, `win`); what's in the trashes and how much (`contents`); `.trashinfo` records (`put_back`) |
| | `delete`, `delete/` | Permanent delete without following links |
| Features | `preview`, `preview/`, `thumb`, `thumb/` | Quick preview: text, Satchel's own image decoders; the OS's thumbnails |
| | `search`, `search/` | Recursive search: the walk (`walk`), its query, results and rechecks |
| | `jump/` | Jump to Folder: frecency and ranking, the history and its file |
| | `select`, `pattern` | Select by Pattern and other selection commands; globs |
| | `band`, `marked` | The selection rectangle; the rows on screen with running sums, and the selection as bits over them |
| | `grid`, `tiles`, `columns` | The icon and tile views' geometry; which thumbnails are wanted; the column view |
| | `batch`, `rename`, `rename/`, `casing` | Batch Rename's dialog; its rules as pure functions; full Unicode case mapping |
| | `complete` | Tab completion in go-to mode |
| | `info`, `openwith`, `openwith/` | Get Info and its streaming total; Open With, per platform |
| | `sidebar`, `sidebar/`, `volumes`, `volumes/`, `volinfo`, `drives` | Favorites and their file; Locations and Eject; free space; the Drives / This PC view |
| | `tree` | The sidebar's file tree: which folders are open, their folders read on a worker, and the rows they come to |
| | `listcols` | The list's columns after the name: which show, how wide, `columns.toml` |
| | `update`, `update/` | In-app updates: the check, the HTTPS download (by the system's `curl` or `wget`), verifying, the swap |
| Platform glue | `host/` | Everything `ui` leaves out: other mouse buttons, drags in and out, the clipboard, light or dark, raising a window, and the wait with no timeout. One set of files per system (`x11*`, `wl*`, `mac*`, `win*`) behind `Host` |
| | `handler`, `handler/` | Making Satchel the default for folders, and restoring |
| | `incoming`, `incoming/` | Folders other apps send (Apple events, D-Bus, a pipe); the desktop portal |
| | `signals` | SIGTERM, SIGINT and SIGHUP quit as ⌘Q does |
| UI | `view`, `view/` | Every element. `placed` works out where the parts lie from the state and the window's size; `themes` has every theme's colours, `look` the ones in use and the type; `parts`, `cards`, `rows` and `icons` are shared pieces that take plain values; the rest draw one part each |
| Shared | `fs/`, `persist`, `mounts`, `dirfd`, `ffi`, `stop`, `words` | See [Patterns](#patterns-to-reuse); folder reads, sorting, formatting |
| Tooling | `timing`, `timing/`, `coldstart`, `draglog` | Opt-in logs (`SATCHEL_TIMING`, `SATCHEL_TIMING_FILE`, `SATCHEL_BENCH`, `SATCHEL_DRAG_LOG`) |

C is used in two places, both because Blood can't say it: `view/fonts.c` (the built-in Inter, handed
to fontconfig and DirectWrite) and `thumb/block.c` (the shape of a block given to Quick Look).

`website/` is satchel.smr.gg, an Astro page with a README of its own. No build of the app reads it.

## Threads

Nothing runs in the background unless the user did something, and nothing polls.

- **The desk** (`desk.blood`). Work is asked for in a *lane*; a newer request in a lane makes the
  older one stale, so its answer is dropped and its `Stop` says to give up. A thread starts when
  there's work and none is free, at most 48 of each of two kinds, and sleeps in the kernel between
  jobs. One stuck on a dead network disk holds up nothing but its own lane. The two kinds never
  mix: the ordinary ones, and those *behind* the window, whose priority is lowered for processor
  and disk alike (`work.blood`, `behind`: the search's walk, free space, thumbnails).
- **Limits inside it.** One file operation at a time in the whole app, whose worker answers to its
  *owner*, the window that started it (a window closing hands it to another). At most four threads
  for a search, four for free space (`volinfo`, one query in flight per volume), two for thumbnails
  and two for the favorites' looks per window, one for each window's preview. Each file of user data
  is written one write at a time, in order.
- **The startup read** (`app/boot.blood`) is asked for before the first window is made: the settings,
  the favorites, the columns, then the first folder. The first window waits at most
  `FIRST_PAINT_WAIT` (8 ms) for it. A later window reads nothing but its folder.
- **Listeners** (`host/listen.blood`; not in the bench). A thread each for what comes from outside,
  blocked on its source: D-Bus and the portal on Linux, the pipe and drive changes on Windows, a
  termination signal on Linux and macOS, an app Satchel started (to reap it). macOS's Apple events
  and mount notifications arrive on the UI thread. The volume watcher starts once the first window
  is on screen.
- **The clipboard on X11** (`host/board.blood`) has a thread while Satchel holds something, since
  whoever copied must hand it over at each paste.
- **Quitting.** The windows go first. Then the running operation is stopped and given at most 2 s to
  clean up, with what it left on record (`leftovers.blood`), and each writer gets up to 100 ms
  (`App.drain`). Threads still stuck are left behind.

The graphics device is `ui`'s: Satchel can't make it ahead of the window (`BLOOD-GAPS.md`).

## Patterns to reuse

- **Lanes and request numbers.** Borrow a lane with `App.lane`, ask with `App.ask`. Every request
  has a number that's never used again, and an answer lands only while its lane still waits for that
  number: never for a newer request, another tab, or a lane given back and lent again. What must
  never be dropped (a write, a file operation) asks again only after its answer is in, in a lane
  nothing else uses.
- **One frame's grace.** `App.wait_for` waits a few milliseconds for an answer it would like to draw
  with: in time, it comes back from the call; late, it lands like any other. Never both, never
  neither. Used by listings, tab switches, typed paths, completion, Get Info, Open With and batch
  rename.
- **`Os`.** A function that touches the outside world says `needs { satchel.Os }`; only `main`, the
  tests and the functions the system calls provide it. A function without it can't read the disk,
  which is how the views and the rules are kept pure.
- **Identity, re-checked right before acting.** Two questions, two types. *Is it still the item
  chosen?* is `fs.Ident`, the object's identity: device and inode on Unix (Windows: its creation
  time), its type, and its birth time where the file system keeps one. Every listing reads it for
  each entry with the metadata it reads anyway (Windows: a listing that also gives the volume and
  NTFS file id); so does the search's walk. Every action on chosen items carries it (`ops.Checks`,
  `ops.Doomed`, a drop on the other pane, Empty Trash's items, which on Linux add the file handle),
  and the worker compares it immediately before each item is touched. An item replaced since is left
  alone ("…was replaced since the folder was read; press ⌘R"), and one with no identity is never
  moved or deleted. Size and times of change aren't in it, so a file edited after its folder was
  listed is still the item (Satchel watches nothing). Device and inode alone aren't enough: ext4
  hands a new file the inode just freed; the birth time tells them apart, and where there's none,
  Linux's file handle or else the ctime does (on such systems an edit then refuses too). Left: a
  replacement made in the original's clock tick (ext4), and on Windows one within NTFS's 15 s
  tunnelling where the identity came without a file id. *Is it unchanged?* is `ops.Print`
  (`ops/print.blood`: identity, type, size, mtime, and a tree for folders): undo, redo, batch rename
  (from its preview, and its rollback) and a cancelled copy's cleanup refuse if anything differs. A
  *folder's* identity, links followed (`noclobber.DirId`: where a paste, drop, New File or New
  Folder goes), has its birth time or Linux's handle the same way, but never its ctime.
- **Mount boundaries** (`mounts.blood`). `Mounts` (Linux's mount table, read once per operation) and
  the volume of each folder (macOS) decide what's "another disk"; `Fence` bundles them for a walk.
  Used by permanent delete, the cleanup of cancelled copies, moves between disks, Get Info's total
  and Compress's walk. Search uses device numbers alone.
- **User data on disk** (`persist.blood`). `replace` rewrites a file atomically (`Durable` also
  flushes it first, for the handler backup); `locked` holds a file's lock file around a
  read-then-write, so two Satchel processes don't interleave; `Failures` reports a run of failures
  once.
- **Walking without following links** (`dirfd.blood`, Unix): folders opened with `O_NOFOLLOW`
  relative to their open parent, checked against the identity they were listed with. Permanent
  delete, Get Info's total, Empty Trash, Compress's walk, and Extract Here's writes.
- **Names are bytes.** A path is a `std.path.OsPath`, never a `str`: a Unix name is any bytes, and a
  Windows one may hold half a surrogate pair. `ffi.blood` makes the NUL-terminated form each system
  takes.
- **Stop.** Everything slow holds a `Stop` and looks at it between entries, rows or reads.

## How a command flows

1. A key reaches `State.key` (`app/on.blood`, then `dispatch.blood`): text fields and overlays first, then the chord
   is looked up in the `Keymap` built from `commands.blood` and `settings.json`. The palette and the
   menus resolve to the same `Cmd`, and dim or skip it when `State.unavailable(cmd)` gives a reason
   (each command's own code says it again).
2. `State.run(cmd)` asks first through `confirm.blood` when `Cmd.asks` (what can't be undone, or
   changes the system), then matches on `Cmd` exhaustively, as `unavailable` does.
3. Navigation (`app/nav.blood`) asks for a listing in the folder's lane, landed by `State.land`. File
   commands (`app/doing.blood`) build an `ops.Op`, capturing identities, and start it (`app/job.blood`);
   the outcome goes on the app's undo stack, and every window reads the folders it changed, the
   others through their mail.

## Platform code

Per-platform code lives beside its portable logic, one file per system, and is declared with
`@target`. A call to it sits inside `if std.os.target() is …`, in the same function: that's what
lets one build leave the others out. `scripts/cross.sh` compiles for macOS and Windows from Linux
and fails where the rule is broken. What can be plain data is (Windows' registry plan, Linux's
desktop files, D-Bus messages, lists of dropped files) and is tested on every platform.

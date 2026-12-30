# Satchel in depth

How everything in Satchel works, how it's built and released, and what has been checked where. For
whoever works on it: [`README.md`](../README.md) says what it is and how to install it.

_The project was called Arbor until 14 November 2026._

It's written in [Blood](https://github.com/anomalyco/blood) with its `ui` package (native windows, drawn
on the GPU).

## Design rules

- **No caching.** Every navigation reads the folder fresh. There's no index, thumbnail store or
  prefetch. It's fast because it does very little work.
- **One read per navigation.** It runs `read_dir` plus one `lstat` per entry on a worker
  (`src/desk.blood`), so a slow or network disk never freezes the window. The newest request wins,
  and the old listing stays on screen until the new one arrives, so there's no blank flash.
- **Build only what's visible.** A 50k-file folder builds only the rows on screen, about 30.
- **No animation.** Every change is on screen whole in the next frame.
- **Idle means idle.** No timers and no polling. Nothing redraws until you do something.

- **File operations never block and never overwrite.** Copies and moves run on a worker with
  progress in the status bar (Esc cancels). A name that's taken gets a free one instead:
  "name copy" in the same folder, "name 2" elsewhere. Every move and rename is an atomic
  "rename unless the name is taken" (`renameat2(RENAME_NOREPLACE)` on Linux,
  `renamex_np(RENAME_EXCL)` on macOS, `MoveFileExW` without replace on Windows), and copies
  create each file and folder exclusively, so a name another app takes at the same instant is
  never replaced (`src/noclobber.blood`). A case-only rename (`a.txt` to `A.txt` on a
  case-insensitive disk) that the no-replace rename refuses takes two such steps through a
  temporary name. On a disk without a no-replace rename, files move by hard link and folders
  can't be moved or renamed at all, since every way to do it there could replace an empty folder. On APFS, copies are clones (instant). A move to another
  disk copies, then removes only the originals that haven't changed since they were copied.
  Each source's identity is taken when a copy, move or trash begins and checked again right
  before that item is acted on: one replaced or removed while an earlier one was being handled
  is left alone, and the status bar says so.
  A cancelled or failed copy removes what it made, each file known by the handle that wrote
  it, so a file another app put at the name meanwhile (a copy can stall on a slow source) stays
  and the status bar says so.
- **Undo refuses rather than guesses.** When an operation finishes, each result gets a
  fingerprint: identity (device and inode; volume and file id on Windows), type, size and
  modified time. For copies and new folders, which undo sends to the Trash, it also covers
  everything inside. Before undoing, the worker re-checks every item. If anything was moved,
  deleted, replaced or edited, or its spot is taken, nothing is undone and the status bar says
  which item changed and how. Each item is checked again right before it goes back, and one
  whose spot is taken in between stays where it is. A refused or failed undo stays on the
  stack. A partly failed one keeps only what didn't go back; an undo across disks that copied
  an item back but couldn't remove all of the original says where both halves are, and undoing
  again finishes the job if neither has changed.
- **Redo** (⇧⌘Z; Ctrl+Shift+Z, and Ctrl+Y on Windows) puts back what ⌘Z undid. Undoing an
  operation records its reverse, fingerprinted the same way as the disk was left after the
  undo: a move or rename goes forward again, a copy, duplicate or new folder comes back out of
  the Trash (from where the Trash put it), and a trashed item goes to the Trash again. A redo
  refuses on the same terms as an undo, stays on the redo stack when refused, and a redone
  operation can be undone again. A batch rename's undo and redo go through the same plan both
  ways (swaps included). Any new operation clears what could be redone. On Windows the Recycle
  Bin doesn't say where it put an item, so an undone copy or new folder can't be redone there.
- **Known limit:** contents aren't hashed (too slow for big files), so an edit that keeps a
  file's size and leaves its modified time unchanged isn't seen. That includes an edit within
  the disk's timestamp granularity (2 s on FAT, 1 s on HFS+ and ext3; ext4 and NTFS stamp from
  a clock that ticks every few milliseconds).

About 87,000 lines of Blood in `src/`, over a third of it tests. [`ARCHITECTURE.md`](../ARCHITECTURE.md)
maps the modules, the threads, the patterns they share and where platform code lives.

## Install

[`install.sh`](../install.sh) (macOS and Linux) and [`install.ps1`](../install.ps1) (Windows) are
the README's one-line commands. Each asks GitHub for the list of releases, takes the package with
the highest version (skipping tags that aren't versions, like previews) and puts it in its place;
run again, it updates. Nothing they download is marked as coming from the internet, so neither
Gatekeeper nor SmartScreen asks about it. On Windows it goes into `%LOCALAPPDATA%\Programs\Satchel`
with a Start menu shortcut; a running `satchel.exe` is renamed to `satchel.exe.old`, as the in-app
updater does. On Linux the new version has to start (`--version`) before it replaces the old one.
CI runs both after every release (`.github/workflows/install.yml`).

`scripts/package.sh` builds the package for the platform it runs on into `dist/`, and CI builds all
three on every push: they're the run's artifacts (`satchel-macOS`, `satchel-Linux`,
`satchel-Windows`). Each has the licences of what's inside the program in `licenses/`. Every push to
`main`, merged pull requests included, is released once CI passes ([Releasing](#releasing)).

- **macOS** (Apple Silicon, macOS 14.4 or later): unzip
  `Satchel-<version>-macos-arm64.zip` and move `Satchel.app` to Applications. It's signed ad hoc,
  not notarized (that needs an Apple Developer account), so the first time, right-click it, choose
  Open, and Open again (or run `xattr -d com.apple.quarantine /Applications/Satchel.app`). Finder
  then lists it under "Open With" for folders.
- **Windows** (x64): unzip `satchel-<version>-windows-x86_64.zip` into a folder that stays put
  (`%LOCALAPPDATA%\Satchel`, say) and run `satchel.exe`. It isn't signed, so SmartScreen may say
  "Windows protected your PC": choose More info, then Run anyway.
- **Linux** (x86-64): `tar xzf satchel-<version>-linux-x86_64.tar.gz`, then `./install.sh` in the
  folder it made. It installs for you only, no root: `~/.local/bin/satchel`, `satchel.desktop` in
  `~/.local/share/applications` (so menus list it) and its icons (the desktop file names the
  binary by its full path, quoted as the Desktop Entry spec says, so any home folder works).
  `./uninstall.sh` removes them, putting back the folder default first if Satchel has it: with
  the installed Satchel, or the one beside the script if that's gone, or with neither, by putting
  back the D-Bus activation file and folder default the backup recorded itself (or removing
  Satchel's when there was none) and saying what it did; a damaged backup stops it before
  anything changes, and the backup stays until everything is back. It needs glibc 2.35 (Ubuntu
  22.04, Debian 12) or later and libraries every desktop has, though a minimal one may not (see
  [Platform notes](#platform-notes)).

Installing never makes Satchel the default for anything. That's a command:

### In-app updates

Satchel keeps itself up to date. Once its window is up it checks `https://satchel.smr.gg/release/desktop/<channel>.json`
on a worker (reusing an in-memory `ETag` / `If-None-Match` so unchanged checks return `304 Not Modified`), then every
4 hours while it runs. Any different published version (including rollbacks) that applies to this rollout cohort is
downloaded and put in place in the background, and **"Restart to update"** takes the version's place in the
bottom-left corner of every window (hover it for the version). One click starts the new version; until then nothing
changes, and Satchel never restarts by itself. While files are being copied, moved or deleted the click only says so.
A check that fails says nothing, and the next is 4 hours later. Between checks it sleeps, so nothing runs or redraws.

**Settings → General → "Automatic updates"** (`updates.auto`, on by default) turns it off: a check or a
download on its way stops, and an update that's already in place stays ready. If a release uses a staged rollout
(`rollout_percent` between `1` and `99`), Satchel lazily assigns a sticky cohort `0..99` in `updates.rollout_bucket`
in `settings.json`; normal `100%` releases never touch the file.

To check yourself, click the version at the bottom of the sidebar (`v0.1.0 · Updates`), or run **"Check for
Updates…"** from the command palette: **"Download & Install"** shows its progress and then offers
**"Restart Satchel"**. Either way the platform package is downloaded over HTTPS from `https://satchel.smr.gg/release/`,
verified by exact byte size and SHA-256 before extraction (plus `codesign --verify --strict` on macOS), extracted with
Satchel's archive reader (or `ditto` on macOS for `.app` bundles), and the binary or app bundle is replaced atomically,
with rollback on failure (on Linux and Windows the binary is all there is to replace: the font and everything else it
brings is inside it; Windows renames the running `satchel.exe` to `satchel.exe.old` and cleans it up on the next launch).

### Make Satchel the default for folders

**"Make Satchel the Default for Folders…"** (in the palette) has other apps open folders in Satchel,
and **"Restore the System Default for Folders…"** undoes it. Both ask first, in Satchel's dialog,
saying what changes and how to undo it. Before the first change, whatever it replaces is saved in
`folder-handler-backup.txt` beside the settings file, and flushed to the disk before anything is
changed: if it can't be saved, nothing changes. A change that fails halfway (a registry write
refused, say) puts back what it had written and says nothing was changed; on Windows the
commands are written before what makes them the default, so a default never points at a
missing command. Restore puts exactly the backup back, but only where the setting is still
Satchel's (anything changed since is left alone, and the status bar says so), then deletes the
backup. Without a backup, Restore still takes back what Satchel wrote; a backup that's empty,
cut short or missing an entry is refused, and nothing changes.
`satchel --restore-folder-default` does the same without opening a window (the uninstall script
runs it).

Folders other apps send open in the running Satchel where the platform passes them to it (macOS,
Linux through D-Bus, and Windows through a named pipe: a second `satchel.exe <folder>` hands the
folder to the first and exits before opening a window): each in a new tab of the active pane,
or, when Satchel was started for it and nobody has used the window yet, in its first tab. "Show
item" requests open the item's folder with the item selected. On Windows, `satchel.exe` without a
folder still opens a window of its own, and two started at the same instant may both open. A
running Satchel that doesn't answer within a second (hung, say) doesn't hold the new one up: it
opens its own window.

- **macOS:** LaunchServices' viewer for folders (`public.folder`) becomes `gg.smr.satchel`, which
  only works from `Satchel.app` (the bare program says so). Restore sets back the viewer you had
  chosen, or Finder: LaunchServices' answer when nobody chose one is a guess among apps that
  declare folders (Archive Utility on the Mac here), so that isn't kept. In Satchel: `open ~/dir`,
  Open With, and apps that open a folder through macOS. **Still Finder** (macOS doesn't let
  another app take these): double-clicking in Finder and on the desktop, the Dock's folders,
  "Show in Finder" or "Reveal in Finder" from other apps (`activateFileViewerSelectingURLs`),
  and Satchel's own Show in Finder.
- **Linux:** `inode/directory=satchel.desktop` in `~/.config/mimeapps.list` (the freedesktop.org
  file `xdg-mime` and `gio` write), and a D-Bus activation file,
  `~/.local/share/dbus-1/services/org.freedesktop.FileManager1.service`, after which the session
  bus is asked to reload. In Satchel: `xdg-open` and `gio open` on a folder, and "Show in folder"
  (or "Open containing folder") in browsers, editors and other apps that ask
  `org.freedesktop.FileManager1` (ShowFolders, ShowItems; ShowItemProperties selects the item,
  since Satchel has no properties window). While Satchel runs it owns that name and opens a tab
  (from the moment Make succeeds, and it lets the name go when Restore does); when it doesn't
  run, the bus starts it. **Limits:** a desktop's own list (`gnome-mimeapps.list`, say)
  wins over `mimeapps.list` (Make says so when it finds one); a file manager already running
  that holds the D-Bus name and won't give it up (Nautilus running in the background on GNOME)
  keeps it until it exits; `xdg-open` on a folder starts a new Satchel window rather than a tab; and
  Satchel's own Show in File Manager opens the default, Satchel itself once it is.
- **Windows:** under `HKEY_CURRENT_USER\Software\Classes` only (no administrator rights, no
  other accounts): folders (`Directory`) and drives (`Drive`) get an "Open in Satchel" verb as
  their default (`"satchel.exe" "%1"`), and Win+E runs Satchel (This PC's `opennewwindow` verb, with
  an empty `DelegateExecute`), as Explorer replacements do. Not the `Folder` class: it also
  covers Control Panel, the Recycle Bin and other virtual folders Satchel can't show. Restore
  writes every saved value back exactly, type included, and removes the keys Satchel made once
  they're empty. In Satchel: opening a folder or drive in Explorer or on the desktop, Win+E, and
  apps that open a folder through the shell; with Satchel already running, each opens as a new
  tab there (below). **Still Explorer:** "Show in folder" from apps that call `SHOpenFolderAndSelectItems`,
  Explorer's own navigation pane, and Satchel's own Show in Explorer. Moving or deleting `satchel.exe`
  while it's the default stops folders opening: restore first. Never run on a real Windows machine
  yet; CI writes and restores the same plan under a test-only key.

## Run

```sh
scripts/vendor.sh                        # once: Blood's packages, into pkg/
blood run satchel.main                   # opens the current dir (or ~ when launched from /)
blood run satchel.main -- ~/Downloads    # open a folder
blood test src --skip-tag bench          # the tests
scripts/package.sh                       # a release build and its package, into dist/
```

A build needs [Blood](https://github.com/anomalyco/blood/releases) 0.0.25, which publishes native
compilers for Linux (x86_64 and arm64), Apple Silicon Macs (arm64), and Windows (x86_64,
experimental), plus:

- **macOS**: Apple Silicon Mac with Xcode's command line tools.
- **Linux**: Clang 19 or later and lld (`BLOOD_CC` says which Clang), wgpu-native
  (`sudo scripts/wgpu.sh`, which downloads the pinned version and checks it), and
  `libxcb1-dev libxcb-randr0-dev libwayland-dev libxkbcommon-dev libharfbuzz-dev libfreetype-dev
  libfontconfig-dev`.
- **Windows**: Blood for Windows, LLVM (Clang 19+, `lld-link`, `llvm-rc`), and Visual Studio C++
  Build Tools / Windows SDK in Git Bash. `scripts/package.sh` exports LLVM IR natively with Blood
  and links the windowed binary + `.res` icon/version resource via `scripts/windows-exe.sh`.

`pkg/` holds Blood's own packages (the UI library and what it needs), as they are at the commit in
`BLOOD_REV`; it's gitignored, and `scripts/vendor.sh` gets them. With them there, builds are offline.
`scripts/vendor.sh` also enables the repo's hooks (`scripts/install-hooks.sh`): the `commit-msg`
hook rejects any commit message line with a Claude or Anthropic name, email or attribution line,
and CI checks every commit too. Existing clones run `scripts/install-hooks.sh` once to turn the
hook on.

`scripts/package.sh` makes the package (see [Install](#install)) from a release build in `build/`:

- On a Mac it builds an Apple Silicon (`arm64`) `Satchel.app` for macOS 14.4 (`MACOSX_DEPLOYMENT_TARGET`,
  matching the Info.plist's `LSMinimumSystemVersion`). Intel Macs are not supported.
- On Linux it links wgpu-native and libxcb-randr into the program, so the program is one file, and
  refuses one that needs a library or a glibc that people who have Satchel may not have: an update
  brings nothing but the program.
- Programs run on any 64-bit PC, not only those from 2013 on that Blood builds for by itself.

`satchel --version` prints the version without a window. The icon is a Blender render of a leather
satchel: its 1024×1024 master is `assets/icon/satchel-1024.png` (the largest canvas any platform's
icon format uses), and `scripts/icon.py` (pure Python) resamples it into the 16–512 px PNGs,
`satchel.ico`, the macOS-grid `satchel-mac-1024.png` and `Satchel.icns` under `assets/icon/`;
`scripts/package.sh --icns` rebuilds the `.icns`. On Windows the icon and version information are in
`packaging/windows/satchel.rc`. Release builds there are windowed programs, so no console opens with
them.

CI (`.github/workflows/ci.yml`) runs on every push to a branch and on pull requests from forks, as
jobs side by side. A new push to a branch stops that branch's run in progress (never on `main`), and
nothing is cached between runs. Changes to only the website skip all but the check of the commit
messages ([Releasing](#releasing)). What it checks:

- **Linux (x86_64 and arm64), macOS (arm64), and Windows (x86_64)**: `blood test` runs natively on
  every target, and each target builds and checks its release package and verifies `--version`.
- **Nowhere**: that a window opens and draws. The runners have no real screen or GPU.

The OS thumbnail timings (`.github/workflows/thumbnails.yml`) are a measurement, run by hand.

## Releasing

Push to `main`, or merge a pull request into it. When that commit's CI run passes, its `release`
job tags the commit and publishes the three packages as a GitHub Release (a pre-release while the
version has a suffix like `-alpha.11`). Nobody makes a tag or bumps a version for it.

- **The version** is the one in `src/update/version.blood` plus the number of commits on `main`
  since it was set there (a merge is one): `0.1.0-alpha.10`, `0.1.0-alpha.11`, and so on.
  `scripts/version.sh` prints it, and CI writes it into the packages it builds. A push of several
  commits is one release, so numbers can skip.
- **To start another series** (`0.1.0-beta.1`, `0.1.0`, `0.2.0`), set `VERSION` in
  `src/update/version.blood` in the change you push: that commit is released as exactly that
  version.
- **If CI fails**, nothing is released. Re-run the failed jobs, or push a fix.
- **A push that changes only the website** (`website/` and its workflow) isn't tested or released.
  `scripts/app-changed.sh` decides. On another branch it's the whole branch that counts, not its
  newest push.
- `[skip ci]` in the commit message pushes without a release, and without the website.

A build made anywhere else has that file's version as it is.

## The website

[`website/`](../website) is the page at [satchel.smr.gg](https://satchel.smr.gg), made with Astro. A push
to `main` deploys it there (`.github/workflows/website.yml`, with SST, to Cloudflare Workers), and a push
to any other branch deploys that branch's to `<alias>-satchel.smr.gg` until the branch is deleted.
[Its README](../website/README.md) has how the alias is made, the secrets it needs and the pictures.

It serves `install.sh` and `install.ps1` from the root of the repository, so a change to them on `main`
is on the site once that deploys.

## Measuring speed

`SATCHEL_TIMING=1 satchel` logs to stderr how long the first frame took from `main`, each key press
to its frame, and each navigation to the frame showing the new listing (`src/timing.blood`). The
window waits at most 8 ms for the first folder; when it's slower, the listing's own frame is logged
as `first-listing`, and `SATCHEL_SLOW_FIRST_READ_MS=N` (timing only) slows that read to try it. All
times end at frame submission, a proxy: pixels reach the screen at least a refresh later. Off, it
costs nothing: the main loop reads the variable once, and then asks for nothing it would measure.
`SATCHEL_TIMING_FILE=<path>` appends the same lines to a file (Windows release builds have no
console), plus `satchel <ms>`, from the process's creation to the first frame on Windows;
`SATCHEL_EXIT_AFTER_FIRST_FRAME=1` quits right after that frame (`SATCHEL_EXIT_AFTER_MS=N`: N ms
after it), and on quitting, `launch-marks` lists the launch's steps. On Windows, the "Cold start
(Windows)" workflow makes a zip to take to a real PC (`coldstart-probes-4-windows`), in which
`coldstart-ab.ps1` compares main's program with this commit's. Showing a hidden tab is logged as
`tab`, with `same_frame=1` when its fresh read landed in time for the key's own frame.
`scripts/bench.sh` cold-starts Satchel on a 10,000-entry folder several times and reports median and
p95 against each budget (`--tabs N` adds N runs timing a tab switch to that folder, and `--preview
N` adds N runs timing the quick preview of a 256 KB text file and a 12 MP JPEG from Space to the
frame showing it, and keys while it's open, and `--search N` adds N runs searching a 120,000-file
tree: the key to the first results and to the end of the walk, and keys pressed while results stream
in, and `--rename N` adds N runs typing in Batch Rename over 10,000 items: each key to the frame
showing its preview, and `--grid N` adds N runs paging the icon view of the 10k folder and N in a
folder of 1,000 photos: each key, and the time to the first thumbnail and to a screenful, and
`--tiles N` the same paging in the tiles view, and `--columns N` adds N runs moving out of and back
into the 10k folder in the column view (← and →), each key to its frame, and `--window N` adds N
runs opening a new window on the 10k folder: ⌘N to the new window's first frame showing it, and
`--all-columns` shows every list column in every run, and every bench ends with `--idle N` (default
1, 0 skips it): N starts left idle in each view (list, icons, tiles, columns), after switching to
it, and N in the list with a second window open, each failing the bench if it uses more than 0.05 s
of CPU in 5 s; `--pace MS` spaces the steps as a person types and `--gap MS` idles between cold
starts, since a cooled CPU is several times slower than a busy one: report both). It opens and
closes windows, so leave the machine alone while it runs. `scripts/bench.py` does the measuring, and
says how. `blood test src/fs_tests.blood --release --tag bench -k '10,000 entries'` times reading
and sorting alone. Results are in [`BENCH.md`](../BENCH.md).

## Keys and the command palette

Every action is a command with an id, a title and default keys, in one table
(`src/commands/table.blood`). Keys, the palette, the context menu and the settings file all read it.

**⌘K** (or **⇧⌘P**) opens the command palette: type part of a command's name, see its keys,
press Enter (or click) to run it. ↑↓ and Page Up/Down move, Esc or a click outside closes it.
Matches that start the name, then ones that start a word, come first; initials work too ("nf"
for New Folder), and so do ids once you type a `.` ("file.tr"). Commands that can't run right
now (Rename with nothing selected) are dimmed, and choosing one says why.

Typing, outside the palette:

- **Type anything** to filter the folder. The first name starting with what you typed gets
  selected. While the filter has text, typing, ⌫ and ⌥⌫ edit it.
- **Type `/` or `~`** (or ⌘L) for go-to-path mode. Enter navigates, or opens a file. Backspace
  that empties the field leaves it open ("Go to" with nothing typed), so holding it down never
  goes on to the parent folder; Esc closes it. **Tab**
  completes the last part of the path against what's in its folder: the first Tab as far as
  every match agrees (all of a single match, with a `/` after a folder) and, with several, lists
  them in a small card over the status bar; Tab again cycles through them, ⇧Tab backwards (each
  Tab reads the folder again, so a name removed meanwhile is skipped and a new one joins).
  Typing anything else carries on from there. Capitals count on Linux and don't on macOS and
  Windows; hidden items are matches while hidden files are shown, or once you type a dot. The
  folder is read fresh on a worker for each completion (no cache), and the key waits at most a
  frame for it; a slower folder completes when it answers, unless you've typed on.
- **Space** with nothing typed opens or closes the quick preview (below). While the filter has
  text, Space types a space, since names have spaces; a filter never starts with one.
- Tab switches to the other pane (in go-to mode it completes the path, above).

Off macOS, ⌘ is Ctrl. **Clicks act as the button goes down**, not when you let go; "Click on mouse
down" in the [settings](#settings) turns that off. (What still waits for the release: the buttons of a
dialog that asks before something that can't be undone, and ⌘-click on a selected item, which may be the
start of a drag.) Mouse: click to select, ⇧-click and ⌘-click to select several,
double-click to open, click a breadcrumb or place to jump there (in a narrow pane the
leading folders fold into “…”, which opens the deepest hidden one), click a column header to sort
(click again to reverse). The mouse's **Back** and **Forward** side buttons go back and forward
in the active pane's history, exactly as Go Back and Go Forward do (including returning to This PC
from a drive root opened from it). Right-click opens a context menu, Satchel's own in the window on
every system (↑↓, Home, End or a letter move, Enter or Space runs, Esc or a click outside closes; the
system's own menus are out of reach: `BLOOD-GAPS.md`). Drag rows out of the window to other apps. A row let go where nothing takes it (a folder row in the same
window, one pane) says how to move it instead: ⌘X, ⌘V, or split view. Drop files on a folder row
or on the list: same disk moves, another disk copies, and ⌥ forces a copy.

### Views and drag-select

Each tab shows its folder in one of four views: **as a list** (rows with Kind, Size and
Modified columns, and others you can add: [below](#list-columns-folders-first-and-the-status-bar)), **as icons** (a grid of icons with names under them), **as columns** (a
column per folder, like Finder's column view) or **as tiles** (a grid of wide tiles: a larger
icon beside the name, kind, size and date). **⌥⌘1** to **⌥⌘4** (Ctrl+Alt+1 to 4 off macOS),
"As List", "As Icons", "As Columns" and "As Tiles" in the palette, or the four buttons at the
right of the path bar. The tab remembers its view while it's hidden; new tabs (and the second
pane of a split) start with `view.default` from the settings. In the icon view **⌘+** and
**⌘-** make the icons larger or smaller (small, medium, large; one size for the window,
starting at `view.icon_size`; tiles have one size). In the icon and tiles views the arrows move
by cell and row (⌘↑ and ⌘↓ still go up and open, ⇧ extends), and everything else is the
list's: typing filters, F2 renames in the cell, Space previews, ⌘I, the context menu, drags and
drops. Column headers are shown only in the list view; the Sort commands work in all four.

**The column view** shows the folder's path as columns, from the deepest sidebar place it's in
(a favorite or a volume; else the disk's root) down to the folder, and on the right the selected
folder's contents, or the selected file's preview (the quick preview's, with its rules). → opens
the selected folder as the next column, ← goes back a column, ↑↓ move within one; selecting a
folder in a column to the left replaces every column after it. The active column (the one with
the accent selection) is the tab's folder: every command, the context menu, drags, drag-select,
F2, ⌘I, F5/F6, paste and undo act on it, and a click, right-click or drag in another column
makes that column the active one first, so an action always resolves against the folder of the
column it was in. Each column is a fresh read of its folder (nothing is kept): only the columns
on screen hold their listing, and one scrolled back into view is read again. The columns scroll
whole: the deepest are shown after every move; the horizontal wheel (or Shift + wheel) and the
"‹ N" at the left edge show the ones before, as far as the active column stays on screen. Drag
any column's divider to change every column's width (this session). Space turns the column
view's preview off and on. Drag a file from one column onto a folder or another column to move it
there (Satchel's own drag in the window, as between split panes; on macOS that means rows can't be
dragged out to Finder from the column view, as when split: another view brings it back). A search shows its results as a list.

Images (PNG, JPEG, GIF, WebP, BMP) show **thumbnails** in the icon view, decoded by the quick
preview's own decoders (with its size limits) and shrunk to the icon; on macOS (Quick Look) and
Windows (what the shell has cached) documents, video and other formats get the system's
thumbnail too. Cells show a type icon at once; thumbnails fill in for the cells on screen only,
two at a time, and scrolling past or leaving cancels the rest. Nothing is kept: a thumbnail goes
when its cell leaves the screen, and scrolling back decodes it again.

**Drag-select:** press in empty space and drag to draw a selection rectangle; everything it
touches is selected as it moves. Empty space is the room after an unselected row's name (its
Kind, Size and Date cells too), the space below the rows, and the gutters between
icons. A press
on a name or icon, or anywhere on a row that's already selected, still acts on the item (a drag
drags files). ⇧ adds what the rectangle touches to the selection; ⌘ (Ctrl) toggles it; Esc puts
the selection back. Dragged above or below the list it scrolls, a step for each pointer move
(holding still doesn't scroll: Satchel runs no timers). A click in empty space below the rows (or
in a grid's gutter) deselects everything.

### List columns, Folders First and the status bar

The list (and a search's results) shows **Kind**, **Size** and **Date Modified** after the name
to start with. **Right-click the header row** for a menu of columns, each checked while it's
shown: Kind, **Extension**, Size, Date Modified, **Date Created** and **Permissions**
(`drwxr-xr-x`, as `ls -l`; on Windows **Attributes**, `RHSA` as Explorer writes them), then
Folders First and Reset Columns ("Column Options…" in the palette opens it from the
keyboard). The palette has the same: "Show the Date Created Column", "Hide
the Kind Column" and so on, and "Reset Columns". **Drag the line before a column's header** to
make that column wider or narrower; the name takes what's left, and never gets narrower than
180 pt, so a column can't be dragged past that. A pane too narrow for every column leaves out
the least needed first (Permissions, Date Created, Extension, Kind, then Date Modified; then
Size narrows, and goes last), only on screen: the widths you set are kept. A click on a header sorts by it (Extension sorts as Kind does, by extension; Permissions
doesn't sort), and "Sort by Date Created" is in the palette. Every column comes from what the
listing reads anyway (one `lstat`/`statx` per item, or Windows' directory record), so showing
one costs nothing more per item; Date Created shows "—" where the disk keeps no creation time
(ext2/3, some network disks). A search's results also have their Folder column.

The columns and their widths are the same in every window and every tab, and are kept in
`columns.toml` beside the settings file (user data; `settings.json` is never
rewritten). Satchel rewrites it, whole, when you show, hide or resize a column (a resize when you
let go); delete it to go back to the defaults. A file that can't be read or isn't valid gives
the defaults and a note in the status bar, and your next change replaces it.

**Folders First** keeps folders above files whatever the sort, as Satchel always has (Explorer's
way; Finder's default mixes them). Turn it off with "Turn Off Folders First" in the palette or
the header's menu: folders then sort among the files (by name, size, date, or as the kind
"folder"). That lasts until the window closes; `folders_first = false` in the settings starts
every window with it off.

**The status bar** says, on the right, how many items the folder has ("120 items", or "12 of
120 items" while a filter hides some) and the free space on its disk ("120 items · 84 GB
free"). With two or more items selected it adds their number and the files' total size first
("3 selected · 4.2 MB · 120 items"); folders are counted, not measured ("5 selected · 4.2 MB +
2 folders"), since nothing walks them. The free space is one `statvfs` (Windows:
`GetDiskFreeSpaceExW`) read when a folder's listing lands and after a file operation, never on a
timer, on at most four threads of its own (never the listings' workers), one question at a time
per disk: a disk that doesn't answer (a dead network share) holds up only its own free space,
and while four don't answer, no free space is shown for the others either. It's left out while a note or an
operation's progress is showing on the left.

### Tabs and split view

**⌘\\** splits the window into two panes side by side, the new one on the same folder (and
active); ⌘\ again closes the other pane. Each pane has its own **tabs**: **⌘T** opens one on the
current folder, **⌘W** closes it, **⌃Tab** / **⌃⇧Tab** (or ⇧⌘] / ⇧⌘[) go to the next and previous,
**⇧⌘T** reopens the last closed one. Each tab has its own folder, back and forward history,
selection, scroll, filter and sort. The tab bar appears only when a pane has two or more tabs:
click a tab to show it, middle-click to close it, hover for its full path, "+" for a new one.
**Drag a tab** along its strip to put it elsewhere (where it would land is highlighted, Esc
leaves it), or onto the other pane of a split window to move it there: over that pane's tab
strip it goes where you let go, anywhere else in the pane at the end. **Move Tab Left** and
**Move Tab Right** (⌃⇧Page Up / ⌃⇧Page Down) do the first from the keyboard, and **Move Tab to
Other Pane** (⇧⌘\\) the second. A moved tab keeps its folder, history, selection, scroll,
filter and sort (the same lightweight state a hidden tab keeps); moved into the other pane it's
shown there, read fresh, and that pane becomes active. Moving a pane's only tab closes that
pane. The drag is Satchel's own inside the window, so it works the same on every platform.
When they don't all fit, the bar shows the tabs around the active one, with "‹ 3" and "5 ›"
for how many are hidden on each side (click one to show the nearest).

One pane is **active**: it gets the keys, the palette's commands and the status bar, and in a
split window it has a thin accent line along its top and the accent-coloured selection (the
other pane's selection is grey). **Tab** or a click anywhere in a pane makes it active. The
sidebar drives the active pane. File operations stay global: one at a time, one undo stack, one
clipboard. **F5** copies and **F6** moves the selection into the other pane's folder (on a
worker, never over anything, undoable), and rows can be dragged from one pane onto the other
(same disk moves, another copies, ⌥ copies).

Closing a split pane's last tab closes that pane. On the last tab of a window's last pane, ⌘W
closes the window when other Satchel windows are open; in the only window it does nothing, on every
platform: closing it would quit Satchel and lose every tab's history, which a habit of pressing ⌘W
to tidy tabs shouldn't do. The window's close button still closes it.

No caching: only the visible tab of each pane has a listing. A hidden tab keeps its path,
history, selected names, scroll offset, filter and sort, and does no work at all (no reads, no
watching). Showing it reads its folder fresh, waiting at most 8 ms so a local folder lands in
the same frame; a slower one shows the tab's path and an empty list until it arrives. The
selection comes back by name and the list scrolls to where it was. ⌘T and ⌘\ show the folder
already on screen, so they need no read. Closed tabs (up to 20, lightweight state only) are kept
in memory for ⇧⌘T, never on disk.

### Windows

**⌘N** (Ctrl+N) opens a **new window** on the folder on screen, and **Open in New Window** (in
the context menu of a folder, a favorite or a volume, and in the palette) on that folder. Each
window is independent: its own panes, tabs, selection, back and forward history, view (list,
icons, tiles or columns, with its own thumbnails and columns) and preview. Every window is a real one of the system's, in the same Satchel (one process).

What there's one of is shared: the settings and keys (Reload Settings in any window applies in
all), the Jump history, the sidebar's favorites and Locations (a change in one window shows in
every window), the clipboard, and **file operations: one at a time for the whole app, and one
undo stack**, as in Finder. The window that started an operation shows its progress and cancels
it with Esc; the others say "Another file operation is running in another window" until it
lands. ⌘Z in any window undoes the last operation, wherever it was done. Closing the last window
(or quitting) while an operation runs cancels it at once; its cleanup (a cancelled copy removing
what it made) gets up to 2 s after the window has gone, and anything it couldn't remove is named
in the status bar at the next launch, with a Show button. When an operation
lands, every window showing a folder it changed reads it again (by the folder's identity, as
panes do, in any of its columns too; a hidden tab reads when it's shown). A window closed while its operation runs hands
it to another window, which lands it. Folders other apps ask Satchel to show (Open With, "Show in
folder", a second `satchel.exe <folder>` on Windows) open as a tab in the window used last.
Satchel's own drags (rows between panes and columns, tabs) stay inside their window. Rows drag from
one window to another where they drag out to other apps (macOS), arriving as a drop from outside
that goes only into the folder as it was listed there; elsewhere ⌘X in one window and ⌘V in the
other moves them.

A second window costs nothing until it's used: an idle window does no work and draws nothing,
and a window only does what it shows. It reads its folder for itself while the system makes
the window (⌘N itself takes well under a millisecond), so a local folder is in its first frame;
a slow one shows "Loading…" until it lands, as a navigation does.
Windows aren't remembered: Satchel starts with one window, as before (BACKLOG.md).

### The sidebar: favorites and Locations

The sidebar lists **Favorites**, in your order, then **Locations**, the volumes mounted now.
⌘1–9 go to the first nine (favorites first), and so do "Go to …" in the palette.

- **Favorites** start as the usual folders (Home, Desktop, Documents, Downloads, Pictures,
  Music, Movies or Videos, Applications on macOS, and the root outside Windows), or the
  settings file's `places`. **"Add to Sidebar"** (palette, or a right-click on a folder or on
  empty space) adds the selected folders, or the folder on screen; dropping folders on the
  sidebar from another app, or dragging rows there from the list, adds them too. Right-click a favorite for **Open**, **Open in New Tab**, **Remove from
  Sidebar** (the folder itself stays), **Move Up** and **Move Down**; or drag it up or down
  the list. "Remove from Sidebar" in the palette removes the folder on screen.
- The list is yours (user data, not a cache), kept in `sidebar.toml` beside the settings file
  (not in `settings.json`). It's read at startup by the thread that
  reads the first folder, never the window's, and written by a thread of its own after each
  change (a temporary file renamed over the old one; several changes in a row are written
  once; quitting gives it up to 100 ms). Each change is applied to the file as it is then,
  holding its lock file (`sidebar.lock`), so two Satchel windows keep each other's changes,
  and each shows the other's after its own next change. A failed write shows in the status bar. A file that
  can't be read gives the default list and says so; the next change replaces it. Delete the
  file to go back to the defaults; while it exists, the settings' `places` are left alone.
- **A favorite that isn't there any more** is dimmed, and clicking it says so instead of going
  there. Each favorite is looked at once per launch, once the window's first frame is on
  screen, by at most two threads that share the list (a dead network folder holds up one of
  them, never the window), never again until the next launch, and never watched. One that vanishes later is marked when a click finds it gone.
- **Trash**, below the favorites (not one of them: no ⌘ number, no reordering): opens the
  Trash folder, on Linux the home trash's `files/` (`~/.local/share/Trash/files`; "The Trash is
  empty" before anything has gone there) and on macOS `~/.Trash` (which macOS lets Satchel read
  only with Full Disk Access; the status bar says how to grant it). Right-click it for
  **Empty the Trash…**. Windows has none: the Recycle Bin is a shell folder, not one Satchel can
  list. "Go to the Trash" in the palette does the same.
- **Locations**: starts with **This PC** (on Windows; **Drives** on macOS and Linux), which shows
  every mounted disk as a card with its capacity and a storage usage bar (red at or
  above 90% used, as in Windows Explorer). On Windows, Satchel opens in **This PC** by
  default when launched without a folder; on macOS and Linux it opens at your current or home
  folder (set `"start_folder": "drives"` in the settings to open Drives on any platform, or
  `start_folder = "~"` on Windows to start at Home). Pressing Backspace / ↑ from a drive root
  (`C:\`) on Windows goes up to This PC; double-clicking or pressing Enter on a drive opens it,
  a click in empty space deselects, typing filters drives by name, and ⌘R (or
  plugging/unplugging a drive) refreshes the list and each drive's space on background threads
  without blocking the UI. Below it are the mounted
  volumes: on macOS what's mounted in `/Volumes` (not the boot volume's alias, a volume macOS marks
  as not for browsing, such as `Recovery`, or a folder left there with nothing mounted); on Linux
  the mounts under `/media/$USER`, `/run/media/$USER`, `/media` and `/mnt` from `/proc/self/mounts` (not the kernel's own file
  systems); on Windows the drive letters, with each drive's label (not asked of network drives,
  which can take seconds when disconnected). They're read on a worker once the first frame is
  up, and again only when asked: opening a sidebar item's menu, ⌘R, after an eject, and when
  the OS says a volume came or went, where it can without polling (macOS's mount
  notifications; Windows' `WM_DEVICECHANGE`, through a hidden window of Satchel's own). Linux
  has no such notification short of watching, so there it's a right-click or ⌘R.
- **The file tree** (Settings → Sidebar → File tree; Windows' preset has it) puts folders under the
  volumes, as Explorer's navigation pane does; on macOS and Linux the disk
  the system is on comes first (“Macintosh HD”, “File System”).
  A click on a chevron opens or closes a folder there and goes nowhere; a click anywhere else on the row
  goes to it. Right-click a folder for **Open**, **Open in New Tab**, **Open in New Window**, **Add to
  Sidebar** and **Show in** the system's file manager; a volume has the menu above, with Eject. A name
  that's cut is said whole, as a path, when the pointer rests on it.
  Opening a folder reads its folders then, on a worker, and closing it forgets them: nothing is kept or
  watched. Those that are open are read again by ⌘R, when hidden files are shown or hidden, and after
  Satchel changes something in them. The first 500 folders in each show, and "+12 more…" goes to the folder for the
  rest. However many there are, only the rows near those on screen are built.
  **Focus Sidebar** (⇧⌘E, Ctrl+Shift+E) puts the keys on the tree: ↑↓, Page Up and Down, Home and End move,
  → and ← open and close a folder or go in and out of it, Space opens or closes it, a letter goes to the next
  name that starts with it, Enter goes to the folder, and Esc or Tab goes back to the files. The row the keys
  are on has a ring; the folder on screen keeps its fill, tinted when it's the same row. The files'
  selection is grey meanwhile.
- **Disk images** (`.dmg`, on macOS): the mounted ones are kept apart from the drives, under a
  heading of their own in the sidebar and in Drives. There each is a low chip with the app's icon
  (or a drawn disc), its name, its size and "Read-only", but no usage bar: an image is made as big
  as what's in it. Resting on a chip shows where it's mounted. The icons are read on a worker, only
  for the images on screen, and dropped on leaving. With none mounted there's no such heading.
- **Eject** (⏏ beside the volume, its menu, or ⌘E for the volume the active pane is on): a pane
  showing the volume goes to the home folder first, and searches that could walk into it stop;
  then it runs on a worker and says how it went: "Ejected “USB”", or "“USB” is in use by
  another app, so it wasn't ejected". It ejects the volume that was picked, never another: each
  volume's identity (its device and what it's mounted from; the volume GUID on Windows) is
  read with the list and checked again right before ejecting, so a menu left open while the
  list refreshed, or another disk mounted at the same place since, says "“USB” changed since;
  refresh and try again" and nothing happens. While a file operation reads or writes on the
  volume, Eject waits for it (or a cancel). When udisks unmounts but can't power the drive off,
  it says "Unmounted “USB”, but it couldn't be powered off: …", since it isn't safe to pull. macOS asks
  NSWorkspace (`unmountAndEjectDeviceAtURL:`); Linux runs `udisksctl unmount`, then `power-off`
  (or `gio mount -e` when udisks isn't there); Windows locks, dismounts and ejects the volume
  (`DeviceIoControl`), which fails while another app has a file open on it. Offered for
  removable drives and discs on Windows, everything in `/Volumes` on macOS (an internal disk's
  other volumes refuse, and say so), and udisks' mounts under `/media` and `/run/media` on
  Linux (a mount in `/mnt` needs root to unmount).

### Quick preview

**Space** opens a panel showing the active pane's selected item; Space again or **Esc** closes
it. With one pane it docks on the right and the list stays usable beside it: ↑↓ (or a click)
move the selection and the preview follows. In a split window it takes the other pane's place,
as a two-panel commander's quick view does (Tab swaps which pane shows; F5 and F6 still copy and
move into the covered pane's folder). Esc closes the palette first, then the preview, then
clears the filter or cancels a file operation.

- **Text** (found by its bytes, not its name: few NULs and control characters; UTF-8, UTF-16
  with a byte order mark, or other 8-bit text, which is read as Windows-1252, the superset of
  Latin-1 that Windows writes, and the panel says "Shown as Windows-1252"): the first 256 KB in
  the system's monospaced font, no wrapping (scroll sideways: a trackpad swipe, a horizontal
wheel, Shift + the wheel, or ← → once it has focus), lines over 1,000 characters cut.
  The panel says when it's showing only the start, and when UTF-8 has a few invalid bytes (they
  show as �). Only the lines in view are laid out.
- **Images**: PNG, JPEG, GIF (its first frame), WebP and BMP, also found by their bytes. Decoded
  on a worker and shrunk to the panel's size in pixels before they're uploaded: a PNG shrinks row
  by row as it decodes, and a JPEG decodes at 1/2, 1/4 or 1/8 size straight from its DCT. JPEGs
  are turned as their EXIF orientation says. A GIF decodes 16 rows at a time, shrinking as
  they come, and stops at the next 16 when you move on (under a millisecond after a 24 MP GIF
  is told to stop). The header gives the size first, and anything over 100 megapixels (24 for
  BMP, interlaced PNG and GIF, and progressive JPEG, which decode whole first), or wider or
  taller than 65,535 pixels, is refused with a "Too large to preview" card, so a huge image
  never takes gigabytes. WebP can't be stopped once it starts decoding (its decoder has no way
  to), so it's held to 4 megapixels (lossy, lossless and animated): a decode you've moved on
  from still runs to the end on the preview's thread, up to about 0.6 s for the worst 4 MP image
  here (random pixels with alpha, on a busy machine; a photo-like one under 0.1 s), and its result is dropped. That's an
  exception to the "cancels it immediately" rule, signed off by the owner (NORTHSTAR.md). Larger
  ones say "Too large to preview", and so does a JPEG with over 16 MB of metadata (its markers
  are walked before it's decoded); a WebP's bitstreams are checked against its canvas before
  decoding.
- **PDF, video, audio, office and iWork documents, fonts, HEIC, TIFF, RAW, and any other file
  that isn't text or one of the images above**: the OS's own thumbnail, sized to the panel in
  device pixels, shown like an image under the same header (`src/thumb.blood`). Video shows a still
  frame and audio its artwork, whatever the OS's thumbnailer gives; nothing plays. Satchel stores
  nothing; the OS may keep what it makes in its own thumbnail cache, the one Finder and Explorer
  fill. When the OS has nothing (a broken file, nothing that reads it), the card says "Can't
  preview this file", never a blank panel; a request that hasn't answered in 10 s is cancelled
  and gets the same card.
  - **macOS:** Quick Look (`QLThumbnailGenerator`), asked for its best thumbnail (never a
    generic icon). Moving on or closing calls `cancelRequest:` at once, and a late answer is
    dropped.
  - **Windows:** the shell's thumbnails (`IShellItemImageFactory`), **only those the shell has
    already cached** (what Explorer made when it showed the folder), which come back at once.
    Making a new one can't be cancelled once it starts, so it's off until the owner decides on a
    NORTHSTAR exception: `UNCANCELLABLE_WINDOWS_THUMBNAILS` in `src/thumb.blood` (a build-time
    flag, `false`) turns it on, after the cache is asked.
  - **Linux:** none. Its thumbnailers keep a thumbnail cache, and Satchel keeps no caches, so the
    card says there's no preview for these formats.
- **Everything else**, and folders: name, kind, size and date, and for a folder how many items
  it has (one read of it).
- A link previews what it points to and says where; a broken link, an unreadable file, or a
  pipe or device (never opened: reading a pipe would wait forever) says so. A file swapped for a
  pipe after that check is still never waited on: the open doesn't block, and the opened
  file's own type is checked before anything is read.

It costs nothing while closed: no reads, no decoding, nothing per key. Open, it's background
work that follows the rules for it: the list moves at once and the header (from the listing)
changes in the same frame, then the contents land when they're read. Moving on or closing stops
the read in flight (every read call and decoded row checks) and its result is dropped. One read
per item, no watching, nothing kept: coming back to a file reads it again. A Quick Look request
is waited on by that thread, which the stop wakes at once (no polling), so it's cancelled the
moment you move on. All of it runs on one
thread of its own, started by the first preview and kept across opens, one read or decode at a
time: tapping Space quickly queues at most one more (each new request replaces the one
waiting), so decodes never pile up, and a slow or hung disk slows previews, never the list or
other folders.

### Get Info

**⌘I** (or "Get Info" in the context menu) opens a panel where the quick preview goes (Space
switches to the preview, ⌘I or Esc closes it), following the selection as the preview does.
For one item: its name, kind, full path (selectable, and "Copy Path"), size in bytes, when it
was created, modified and last opened, its permissions as `ls -l` writes them and owner (macOS,
Linux) or its attributes (Windows: Read-only, Hidden, System…), and where a link points.
"Rename…" starts the list's own rename (undoable). With nothing selected it's the folder on
screen; with several items, how many files and folders and their total.

**A folder's size and item count** (or the total of several items) are counted on demand.
A folder's count is what's in it, as Finder and Explorer say ("2,000 items · 8.9 KB", or
"Empty"); several items say how many are selected apart from what's inside the selected
folders ("3 selected · 2,014 items inside · 9.1 MB"; just "3 selected · 62 B" with no folder
among them). The count follows NORTHSTAR's rules for view-triggered work: the panel shows at
once with what the listing knows (name, kind, size, modified; the key never waits for the rest, which a worker
reads and which lands in the same rows, "…" until then), and the count streams
in ("7,041 items · 414 MB so far…") on a thread of its own that wakes the window at most every
30 ms. Moving the selection or closing the panel stops it at the next entry. It never follows
links (on macOS and Linux each folder is opened without following one, and only while it's
still the folder that was listed, as Delete Permanently does; a selected folder is opened that
way too, while the folder on screen is reached as you reached it, a link to it included), reads
each folder a name at a time (so a stop reads nothing more, and a read error counts the folder as
unreadable rather than ending it quietly), never enters another file system
mounted inside (as Delete Permanently tells them apart: the device, and on macOS the volume;
Get Info on a mount point itself, `/` or a volume's top folder, counts what's on it) and says
how many it left out, counts folders it couldn't read (or whose entries it couldn't look at)
instead of guessing, and keeps nothing: come back and it counts again. Sizes are the files'
own lengths (a hard-linked file counts each time, as Finder does).

Changing attributes (hidden, read-only) isn't offered: it couldn't be undone.

### Open With

**"Open With…"** (palette, or the context menu on a file) lists the apps that can open the
selected files, the default first; ↑↓ and Enter (or a click) opens them all with that app, Esc
closes. The list is read on a worker when Open With opens and dropped when it closes; opening
runs off the window's thread too.

- **macOS:** Launch Services' list (`URLsForApplicationsToOpenURL:`, or
  `LSCopyApplicationURLsForURL` before macOS 12), the default from
  `URLForApplicationToOpenURL:`; "Open With…" in the context menu opens the same list as the
  command. Opening runs `open -a`. There's no "Other…" to pick any app yet (see
  `DECISIONS.md`).
- **Linux:** the file's MIME type from `xdg-mime query filetype` when it's installed, otherwise
  from its name through the shared MIME database's `globs2` (and a look at its first bytes for
  text); then the freedesktop.org associations: every `mimeapps.list` in the spec's order (its
  defaults, added and removed associations), each applications folder's `mimeinfo.cache` (or its
  `.desktop` files where there's none), and each app's `.desktop` file for its name (translated
  for `$LANG`) and `Exec` line, whose field codes are filled in (`%f` runs it once per file).
  Any text file also lists the apps for plain text.
- **Windows:** the system's own Open With dialog (`SHOpenWithDialog`), which lists the apps with
  the default first and lets you choose any other.

### Jump to Folder

**⌘J** opens a box over the window. Type parts of a folder's path and it ranks the folders
you've been to, best first, with the matched letters in bold; ↑↓ move, Enter (or a click) goes
there in the active pane, Esc closes. Each word must appear in the path in order, case aside,
and the last word should be in the folder's own name: "proj sat" finds `~/projects/satchel`
before `~/projects/satchel/src`. Among matches, folders you go to often and lately come first
(frecency, as zoxide does: every visit adds 1, weighted ×4 within the hour, ×2 within the day,
×½ within the week, ×¼ after; when the total passes 10,000, all shrink to 90% and folders
under 1 are forgotten). Typing a path (`/…`, `~/…`, or `C:\…` on Windows) works as go-to does:
Enter goes there, and the folders below it you've visited are listed under it.

The history is user data, kept in `history.log` beside the settings file, and costs nothing
until Jump opens:

- Each navigation that lands (opening a folder, back, forward, a sidebar place, Jump itself;
  not reloads or tab switches) sends its folder to one writer thread, which appends a line.
  The window does no disk I/O for it, and nothing is read at startup. A write that fails (a
  full disk, a read-only folder) shows in the status bar. The writer holds a lock file
  (`history.lock`) while it appends, compacts or clears, so two Satchel processes never lose each
  other's visits, and quitting gives it up to 100 ms to finish what's queued.
- The first time Jump opens, the writer reads and adds up the log. The box waits at most 8 ms
  for it, then says "Loading history…" until it lands. It then stays in memory for the session.
  Past 10,000 lines the writer rewrites the log as one line for each of the top 5,000 folders.
- Nothing checks that the folders still exist. Going to one that's gone says so and forgets it.
- `[jump] enabled = false` stops recording and reading it (and Jump says it's off);
  `[jump] exclude` lists globs of folders never recorded. "Clear Jump History…" forgets it all.
  It can't be undone, so it asks first, in Satchel's one dialog (only for actions that can't be
  undone): it says so plainly, and Cancel has the focus, so Enter (or Esc, or a click outside)
  cancels. Tab or ← → moves to "Clear History", and Enter (or a click on it) clears. Starting
  with Cancel means an Enter pressed twice, or out of habit, can't destroy anything.

### Select by Pattern

**⌘S** opens a small box: type a glob and it counts the matches as you type ("14 of 27
match") without changing the selection. **Enter** selects the matches, **⇧Enter** adds them to
the selection, **⌥Enter** takes them out. `*` is any run of characters, `?` one, `[abc]`,
`[a-z]` and `[!abc]` one from (or not from) a set, and `{png,jpg}` either; a name has to match
whole (`IMG_*`, `*.jpg`, `*.{png,jpg}`). It matches the rows on screen: hidden files only while
they're shown, and only what the filter lets through. Capitals count on Linux and don't on macOS
and Windows, as their usual file systems do; `[select] case_sensitive` changes that (the box
shows "Aa" or "aA"). Glob only for now: regular expressions (regex-lite, which Batch Rename
uses) take 20–40 ms to test 50,000 names here against about 1 ms for a glob, over a frame a
key, so `re:` waits until the count runs off the UI thread.
**⇧⌘I** inverts the selection, and "Select All of This Kind" (palette) selects every row with
the cursor row's extension (or every folder). The selection is a set of names, so a listing that
refreshes keeps it.

### Batch Rename

With two or more items selected, **F2** (or ⇧⌘R) opens Batch Rename instead of renaming inline,
as Finder does; "Batch Rename…" in the palette opens it for any selection. It works on search
results too: each item is renamed in its own folder.

- **Find**: plain text, every occurrence. **.\*** (⌥R) makes it a regular expression
  (regex-lite: Perl syntax; `\d`, `\w` and case folding are ASCII only). Capitals don't count
  unless **Aa** (⌥C) is on. An empty Find makes Replace the whole new name.
- **Replace with**: text and tokens. `{n}` is the counter (`{n:3}` pads it to 3 digits),
  `{name}` the original name without its extension, `{ext}` the extension without its dot, and
  `{parent}` the item's folder's name. In regex mode `$1`, `${1}` and `${name}` are what a group
  matched (`$$` is a dollar sign; write `${1}x`, since `$1x` names a group "1x"). Anything else
  in braces stays as typed.
- **Number**: the counter starts at Start and goes up by Step (which can be negative) for each
  item Find matches, in the order the items are listed; one it leaves alone takes no number.
- **Case**: Keep, lower, UPPER or Title, applied last.
- **Include extension** (⌥E): off by default, so the extension stays as it is. Folders have no
  extension, and neither has a name like `.bashrc`.

The preview lists every item, old name → new name, updating as you type; rows that don't change
are dim. Problems are red, with why: two items given one name; a name already in the item's
folder (the batch's own old names don't count: those items move); what the platform doesn't
allow (everywhere `/`, NUL, an empty name, `.` and `..`; on Windows also `<>:"\|?*`, control
characters, a trailing dot or space, and CON, PRN, AUX, NUL, COM1–9 and LPT1–9 with or without
an extension); a name over 255 bytes (255 UTF-16 units on Windows); and names that differ only
in case on a disk that ignores case (each folder's disk is asked, by looking up one of its names
with the case swapped). An item inside another item that's being renamed too (search results can be a
folder and something in it) is a problem as well: the folder's rename would move it from under
its own, so rename them separately. A summary says "12 will change · 2 problems". Rename is disabled while
there are problems; Enter renames (every field is one line), Esc or a click outside closes, and
the rule is kept for the next time this session.

Renaming is one file operation on the worker, with progress, and Esc cancels it:

- Before anything moves, every item is checked against the fingerprint taken when the dialog
  opened (identity, type, size, modified time), and every new name must be free or be the old
  name of another item in the batch. Otherwise nothing is renamed, and the status bar says
  which item and why.
- Swaps and chains (a → b and b → a; a → b and b → c) work: an item whose new name is another
  item's old one (or its own in another case) first steps aside to a temporary `.satchel-…` name
  in its folder, the others take their new names, then it takes its own. Every step is a
  no-replace rename (`src/noclobber.blood`).
- Each item is checked against that fingerprint again right before each of its own steps: one
  replaced or edited by another app while the batch runs (a big batch takes a while) is never
  renamed, and the batch is put back, saying which item changed.
- A failure or a cancel midway puts every item back, last step first, again never over
  anything, and only while what's at each new name is still the item that went there. If
  another app took an old name meanwhile, or replaced or edited an item since it was renamed,
  that item stays where it is and the message says exactly where, and how many items got their
  old names back ("1 of 2 items have their old names again; “a.txt” is now “b.txt” in …").
- It's one undo entry: ⌘Z puts every item back through the same plan, and changes nothing if
  any of them changed since.

Afterwards the renamed items are selected under their new names.

It costs nothing until it opens. Opening reads each item's folder once, on a worker (what else
is in it, its case rule, the fingerprints), and waits at most a frame for it with a few items;
with many, Rename waits until it lands. Up to 500 items are previewed on the spot (well under a
millisecond); more on a worker, which each key waits at most 3 ms for: a plain-text change to
10,000 names lands with the key, and a regex over 10,000 names (about 20 ms here) shows the last
preview until the new one lands (Enter then renames once it has). Only the rows in view are
built. Not checked: two names that are the same to APFS only after Unicode normalization (é as
one character or as e and an accent); the no-replace rename still refuses the second, and the
batch is put back.

### Trash and Delete Permanently

**⌘⌫** (or Delete) moves the selection to the Trash (the Recycle Bin on Windows), and ⌘Z puts it
back on macOS and Linux. **A trash never silently becomes a permanent delete.** When an item's
disk has no trash that will take it, it stays where it is, and Satchel asks, in its one dialog,
whether to delete it permanently ("“a.txt” and “b.txt” can't go to the Trash: … Delete them
permanently? This can't be undone."). With several items, those that can go to the trash go
first (that part can be undone as usual), and the rest are gathered into that one question,
since nothing permanent has happened yet and only the disk can say which items it takes.
Cancel has the focus, and Esc keeps them.

- **macOS:** `NSFileManager` puts the item in the Trash, or fails on a disk without one (many
  network shares, some FAT, exFAT and NTFS disks); that failure is the question. A write or
  permission failure (which a disk without a usable Trash also gives, but so do other causes) is
  the question too, with macOS's own reason rather than a claim about the disk.
- **Linux:** the freedesktop.org trash: the home trash (`~/.local/share/Trash`) for items on its
  disk; on another disk its own `$top/.Trash/$uid` (only if `.Trash` is a sticky folder, not a
  link) or `$top/.Trash-$uid` (made if missing). An item is only ever renamed into a trash on its
  own disk, never copied. If neither can be used (a read-only top folder, no permission, a FUSE
  disk that refuses), the question; if the item's own folder can't be changed either, an error,
  since a delete couldn't remove it.
- **Windows:** items on network shares and mapped drives, discs and RAM disks get the question
  without the shell being asked. On a local disk, before the shell is asked, the worker reads the
  Recycle Bin's settings for the item's volume from the registry (`HKCU\…\Explorer\BitBucket\
  Volume\{GUID}`: `NukeOnDelete` and `MaxCapacity`; the parent key's `NukeOnDelete`; the
  `NoRecycleFiles` and `RecycleBinSize` policies, the latter a percentage of the drive) and adds up the item's size (never following
  links, junctions or mounted volumes; Esc stops it). An item the bin wouldn't keep (turned off,
  bigger than the bin, or any of it unknown, as on most removable drives, which have no bin) gets
  the question instead; a removable drive with a bin of its own is used. Then the shell's
  `IFileOperation` recycles each item, and Satchel stops the
  delete before it begins unless the shell says it's about to recycle the item (it doesn't for
  an item too big for the bin, a bin turned off for the drive, or a virtual drive such as
  Cryptomator's or another WinFsp one that doesn't support it). If the shell ever deleted an item
  without putting it in the bin anyway, the status bar says so plainly. Restore from the Recycle
  Bin: Windows doesn't say where an item went, so Satchel can't undo it.

**Empty the Trash…** (palette, or the sidebar's Trash) deletes what's in the Trash for good, so
it asks first, in the same dialog, saying it can't be undone. The dialog opens at once, saying
it's counting, with only Cancel: a thread of its own counts the items (each with its identity)
and then adds up their size, and the Empty Trash button comes with the count, the dialog saying
"The 12 items in the Trash (1.4 GB) will be deleted permanently" as each lands
("The Trash is already empty", when it is: then the dialog only says so, with Close and no
Empty Trash button). Closing the dialog stops the count. Emptying runs
on the worker with progress, and Esc stops it between items: it deletes exactly the items the
count found, each only while it's still that item (one replaced since is left alone and
named; one put in the Trash after the count stays), the way Delete Permanently deletes (never
following a link, never crossing into another disk), then the item's `.trashinfo`. The result
says what happened: "Emptied the Trash: deleted 12 items permanently", or how many went and
what stopped it. There's no undo.

- **Linux:** the home trash and, on each local disk mounted now, `$top/.Trash/$uid` (under a
  sticky `.Trash` that isn't a link) and `$top/.Trash-$uid` (each a real folder of yours), the
  trashes Satchel's own Move to Trash uses. Network shares and FUSE mounts other than `fuseblk`
  (sshfs, rclone, gvfs) aren't looked at (a dead one could hang the count); empty their trash
  from the share itself.
- **macOS:** `~/.Trash`, and `.Trashes/<your uid>` on each local volume under `/Volumes` (from
  `getmntinfo` without waiting on any file system). Recent macOS lets an app read `~/.Trash`
  only with Full Disk Access; without it, the dialog says: "Satchel needs Full Disk Access to see
  what's in the Trash: open System Settings → Privacy & Security → Full Disk Access, turn on
  Satchel (or the app you started it from), then quit and reopen Satchel", with **Open Privacy
  Settings** (Full Disk Access's pane) and Close, and no Empty Trash button. When a volume's
  trash can be read but `~/.Trash` can't, it counts what can be emptied, names the trash it
  can't read, still says it can't be undone, and empties only the readable ones. Finder isn't
  asked (through AppleScript), so nothing outside Satchel's own dialog shows.
- **Windows:** the Recycle Bin of every drive: `SHQueryRecycleBinW` counts it for the dialog,
  and `SHEmptyRecycleBinW` empties it after Satchel's dialog, with no confirmation of its own,
  no progress window (Satchel's status bar shows it, and a second window would be a second
  dialog) and no sound. The shell empties in one call, so Esc can't stop it (the status bar says
  so). Afterwards it's counted again, and the result says if anything is still in it.

**Put Back** (Linux; palette, or the context menu of an item in a Trash folder) puts the
selected items back where they came from, which each item's `.trashinfo` says (a relative path
in a disk's own trash is from that disk's top folder). It never replaces anything: when the
original name is taken it goes beside it under a free one ("report 2.txt"), and the status bar
says so ("“report.txt” went back as “report 2.txt”: “report.txt” is taken in ~/docs"). An item
whose folder isn't there any more stays in the Trash, said so. It runs on the worker, the items'
records go once they're out, and ⌘Z puts them in the Trash again. macOS has no public way for
an app to do Finder's Put Back (Finder keeps where each item came from to itself), so there
it's dimmed and says to use Finder; Windows doesn't let Satchel list the Recycle Bin.

**Delete Permanently…** (⌥⌘⌫ on macOS, as in Finder; Shift+Delete on Windows and Linux, as in
Explorer and Files) always asks first. The dialog names the count and the first few items, says
folders go with everything in them, and that it can't be undone. It runs as a file operation on
the worker, with progress, and Esc cancels it: what's already deleted stays deleted, and the
status bar says how many went and which folder was left partly deleted. A folder it can't
finish (an item it can't remove, a mount, a folder moved meanwhile) stops there and says so
truthfully: "Partly deleted “x”: stopped at “x/y” (permission denied); 12 items deleted, 3 left"
(what's left is counted on the worker; when part of it can't be read, it says "some items left
(count unknown: couldn't read “x/z”)" rather than a number that's too low). There's no undo entry.
Each item is deleted only while it's still the item you chose (its identity from the listing, or
the walk's for search results, checked right before it goes); one replaced or removed since is
left alone and named. It never crosses into another disk: a folder something is mounted on
(a USB disk, a FUSE or network mount, a bind mount; on Linux the mount table is read once per
operation, elsewhere a different device gives it away; on macOS also a different volume, since the
APFS volumes of one group share a device and firmlinks such as `/Users` lead to the Data volume; on Windows a volume mounted in a folder)
is neither entered nor removed, the delete stops there and says "Skipped “x”: another disk is
mounted there", and so does deleting a mount point itself. A move to another disk leaves the
originals of anything mounted inside the moved folder where they are, and says so. Folders go with everything inside, and links are removed, never followed
(on Unix each folder is opened relative to its parent without following links, so one swapped
for a link meanwhile is refused; the folder opened must be the one checked, and before it's
removed its name must still lead to it, so one moved aside and replaced meanwhile is left alone
and named). Unix deletes a read-only file as it is (its folder's
permission is what counts) and reports what it can't remove; Windows clears the read-only
attribute first, as Explorer does.

### New File, links and Show Original

**⌥⌘N** (Ctrl+Alt+N off macOS; also in the palette and the background's context menu) makes an
empty `untitled.txt` in the folder on screen (the active column's in the column view), or
`untitled 2.txt` and so on when that's taken, and starts renaming it with "untitled" selected,
as New Folder (⇧⌘N) does. It's made on the worker with `create_new`, so a file another app makes
at the name first is never opened or replaced, and only in the folder as it was listed: one put
at its path since makes nothing ("Nothing was made: … is another folder now"; New Folder checks
the same). ⌘Z sends it to the Trash only while it's still exactly as made (empty, same identity
and time); once you've written to it, undo refuses and keeps it. ⇧⌘Z takes it back out.

**Make Symbolic Link** (palette and the item's context menu; no default key, bind
`file.make_link` in the settings) puts a link beside each selected item: `photo link.jpg` for `photo.jpg` (" link" goes before
the extension, so the link keeps its type for opening, icons and previews), `Projects link` for a
folder, `… link 2` when taken; never over anything. It points at the item's **absolute** path, so
it keeps working when you move the link alone (to another folder or the Desktop), as Finder's
aliases do; moving or renaming the original breaks it. Each item must still be the one listed.
⌘Z removes the links, each only while it's still the link Satchel made (same identity, time and
target), and ⇧⌘Z makes them again. On Windows a symbolic link needs Developer Mode (or an
administrator); without it, or on a drive with no links (FAT), Satchel makes a shortcut
(`photo link.jpg.lnk`) instead and says so in the status bar.

**Show Original** (palette, and the context menu of a symbolic link) selects what the link
points at: in place when it's in the same folder, else in its folder in the same pane (⌘[ comes
back), clearing a filter that would hide it and showing hidden files when it's hidden. A link
to nothing says the original isn't there. Not for Windows shortcuts.

### Compress and Extract Here

**Compress** (palette, or the context menu; no default key) puts the selection into one `.zip`
beside it: "Photos.zip" for one item ("notes.txt.zip" for a file, as Finder names it),
"Archive.zip" for several, and "Photos 2.zip" when the name is taken. **Extract Here** (palette,
or the context menu on `.zip`, `.tar`, `.tar.gz` and `.tgz` files) unpacks each selected archive
into a new folder beside it, named after the archive, or after the one folder it holds when
everything in it is inside one ("Photos.zip" holding "Photos/…" makes "Photos", never
"Photos/Photos"), again with a free name ("Photos 2"). Opening an archive (Enter, double-click)
still hands it to the system's app for it, as it does any file. Both run on the worker with
progress in bytes, and Esc cancels; neither ever replaces anything. ⌘Z sends the archive or the
folder to the Trash, only while it's exactly as it was made (a file added inside, or the archive
edited, and the undo refuses and says so), and ⇧⌘Z takes it back out.

- **Compress** writes the archive under a hidden temporary name and renames it into place with the
  no-replace rename, so a half-written `.zip` never has the real name. Folders are walked without
  following links: on macOS and Linux a link is stored as a link (Unix mode in the archive, as
  `zip -y` and Finder do), on Windows links are left out with a note. Another disk mounted inside
  a folder is left out and said, and so are devices, sockets and FIFOs. Files are compressed with
  deflate (level 3), except formats that already are (JPEG, PNG, MP4, ZIP, DOCX…), which are
  stored, as is a big file whose first 256 KB don't compress. Archives over 4 GB, or files over
  4 GB, use ZIP64; names are UTF-8 (flagged so); times are kept to the second. A cancelled or
  failed archive's temporary file is removed, only while it's still the file Satchel wrote.
- **Extract Here reads the whole list first** and refuses the archive, writing nothing, when any
  entry's path would land outside its folder: an absolute path, `..`, a drive letter, a UNC path
  or a NUL in a name. A link is judged by its target alone, never by other entries' names: it
  must be relative, with `..` only at its start and no more of them than the link is deep in the
  folder (`lib/libfoo.so → libfoo.so.1` and `bin/foo → ../lib/foo` are fine; `/etc`, `../..`
  at the top, or `a/../../x` aren't). Links that fail are left out and named in a note, and the
  rest is extracted. An empty archive says so and makes nothing. Names that aren't valid on this system (`a:b.txt` or `CON` on Windows, a name over 255
  bytes) are changed to valid ones (`a_b.txt`, `_CON`) with a note, and a name the archive has
  twice (or twice to a disk that ignores case) gets a free one. Every file, folder and link is
  created relative to its open folder without following a link (`O_NOFOLLOW`, `O_EXCL`), and
  links are made last, so nothing is ever written through a link, one the archive made or any
  other. Files keep their modification time and their owner's read, write and run permissions,
  never setuid or setgid; links are left out on Windows (they need Developer Mode there).
  Hard links, devices and FIFOs in a tar, and macOS's `__MACOSX` folder, are left out.
- **Against decompression bombs:** an archive is refused before anything is written when it has
  more than 1,000,000 entries, folders more than 256 deep, entries whose data overlap (one
  compressed stream counted many times), contents over 1 TB, or contents that wouldn't leave the
  disk at least 1 GB or 5% of its free space ("too large to extract", saying the sizes). There's
  no ratio rule: logs, zeros and disk images compress hundreds of times and extract. While
  writing, each entry is cut off at the size it declared and must reach it with a matching CRC,
  and Esc stops it, even in the middle of a big entry.
- **A damaged archive leaves nothing behind:** a bad CRC (a `.tar.gz`'s gzip CRC and length
  too, read after the tar's end), a cut-off file or a broken stream stops
  the extraction, and everything it made is removed again, each item only while it's still what
  Satchel made (anything another app put there stays, and the status bar says so). A cancel does
  the same. Encrypted entries and compression methods other than deflate (bzip2, LZMA,
  Zstandard, AES…) are refused by name, as are archives split across files.
- **Formats:** ZIP (stored and deflate, ZIP64, data descriptors, UTF-8 and code page 437 names,
  Unix modes and links, extended and NTFS times), tar (ustar, pax and GNU long names), gzipped
  tar. A plain tar's list seeks past the files' data; a gzipped tar is decompressed twice (the
  list, then the files), so its progress counts the compressed bytes while the list is read. Browsing inside an archive is for later
  (NORTHSTAR).

### Search in This Folder

**⌘F** turns the active tab into a search of its folder and everything inside it: a query field
over the results, which stream in while the folder tree is walked. There's no index: every
search walks again, and nothing is kept once it ends.

- **Matching names** (files and folders): each word is a substring, case aside, unless it has
  a capital (then capitals count: `README`). A word with `*`, `?` or `[` is a glob matching the
  whole name (`*.rs`, `IMG_[0-9]*`), with the same rule for capitals. Several words must all
  match (`report 2024 *.pdf`).
- **Results** show the name, the folder it's in below the search's root (dim), size and date.
  They stay in the order found, shallow folders first, and nothing reshuffles under the pointer;
  click a header to sort them (results found after that join the order when the walk ends).
  The status bar says "Searching… 1,234 found in 18,000 items", then "1,234 found in 52,113
  items · 1.8 s". While the walk goes on, the list holds the first 1,000 results, and the rest
  join when it ends or Esc stops it, so what a frame costs doesn't grow with the results.
- **Keys:** typing edits the query; ↑↓ and Page Up/Down move through the results while you
  type; Enter or Tab hands the keys to the results, so Space previews, ⌫ goes back to the query
  and everything else works as in a folder: open, Show in Finder, copy, cut, Move to Trash,
  rename, duplicate, Copy Path, drag, F5 and F6, the context menu, Select by Pattern. Each acts
  on the result's own full path (a rename stays in the item's folder; two `report.txt` in
  different folders are two items). Paste, New Folder and drops onto the list wait until you
  leave the search (where would they go?); a drop onto a folder in the results works.
  Duplicate works on items from one folder at a time.
- **Each result is the item the walk found.** It keeps that item's identity (device and inode,
  from the `lstat` the walk already does; on Windows its creation time, since the file index
  needs the file opened). Move to Trash, cut and paste, copy, F5 and F6, drops, Duplicate,
  Rename and Batch Rename check it first (on the worker for operations, at the spot for an
  inline rename and a drag out to another app), and leave out any item whose path now holds
  something else or nothing, saying so; the rest go ahead. Operations check each item again
  right before acting on it, so one replaced while an earlier one was handled is left alone too. On Windows a file deleted and
  recreated under the same name within 15 seconds keeps the old creation time, so a replacement
  that quick isn't seen there.
- **After a file operation**, the results it could have touched are checked again on a worker
  (not the whole walk): what's gone, or isn't the item the walk found any more, drops; what
  changed updates; and what landed inside the search's root and matches joins. A renamed folder
  takes its results with it. A change made through another path to the same folders (another
  pane on the folder a symlink leads to) is matched by the folders' canonical paths, which the
  operation and the walk each look up on their own threads. While a walk is still going, it
  remembers what operations moved or removed: results it delivers later under a changed path
  (read before the change) are checked again by identity, found where they went, or dropped.
  A newer recheck stops the one in flight and takes over its work; a new query or leaving the
  search stops it too.
- **Esc** stops a walk that's still going, keeping what it found; Esc again (or Back, ⌘[, or
  clearing the query) goes back to the folder, read fresh, with its selection, scroll and filter
  as they were. Opening a folder in the results goes there (Back comes back to the folder). A
  tab hidden while searching keeps only its query, and searches again when it's shown.
- **The walk** runs on a few threads of the window's own (at most four), started by its first
  search, kept, and idle between searches, below the window's priority (nice 10 and the lowest
  disk priority on Linux, the utility class on macOS, below normal on Windows). They share one queue of folders and check a stop flag
  before every entry, so a new query, Esc, navigating, or hiding or closing the tab stops the
  old walk at once. Starting one touches no disk on the window's thread: the root's device and
  canonical path are looked up by the thread that reads it. What they find goes into one shared
  batch (a big folder hands its matches over 256 at a time while it's read), and the window
  takes it at most once a frame and only appends it, so a slow disk slows the results, never the
  window. It doesn't enter links to folders (no loops), a folder it has already entered by
  another path (a bind mount on the same disk; known by device and inode), hidden folders while
  hidden files are hidden, other file systems mounted inside (`[search] cross_devices = true` to
  search those), or `/proc`, `/sys` and `/dev` on Linux. Folders it can't read are counted ("3
  folders couldn't be read"). It stops at 100,000 results and says so, and stops reading a
  folder as soon as the cap is reached in it. Closing the window stops walks and rechecks
  before the Jump history's last write.

Every command, with its default keys (generated from `src/commands/table.blood`; a test keeps it in
sync, `SATCHEL_WRITE_GUIDE=1 blood test src/commands_tests.blood` rewrites it):

<!-- commands:start -->
| Command | macOS | Windows, Linux | Id |
| --- | --- | --- | --- |
| Open | ↩, ⌘O, ⌘↓, ⌥↓ | Enter, Ctrl+O, Ctrl+↓, Alt+↓ | `nav.open` |
| Open Folder | → | → | `nav.into` |
| Go to Parent Folder | ←, ⌫, ⌘↑, ⌥↑ | ←, Backspace, Ctrl+↑, Alt+↑ | `nav.parent` |
| Go Back | ⌘[, ⌥← | Ctrl+[, Alt+← | `nav.back` |
| Go Forward | ⌘], ⌥→ | Ctrl+], Alt+→ | `nav.forward` |
| Go to Path… | ⌘L | Ctrl+L, Alt+D, F4 | `nav.goto` |
| Jump to Folder… | ⌘J | Ctrl+J | `nav.jump` |
| Search in This Folder… | ⌘F | Ctrl+F | `nav.search` |
| Clear Jump History… |  |  | `nav.clear_jump_history` |
| Reload | ⌘R | Ctrl+R | `nav.reload` |
| Show in Finder / Explorer / file manager | ⌘↩ | Ctrl+Enter | `nav.reveal` |
| Show Original | ⇧⌘L | Ctrl+Shift+L | `nav.show_original` |
| Go to the Trash / Recycle Bin | ⇧⌘⌫ | Ctrl+Shift+Backspace | `nav.trash` |
| Go to Drives / This PC | ⇧⌘D | Ctrl+Shift+D | `nav.drives` |
| Open With… |  |  | `file.open_with` |
| Get Info / Properties | ⌘I | Ctrl+I, Alt+Enter | `file.info` |
| Command Palette | ⌘K, ⇧⌘P | Ctrl+K, Ctrl+Shift+P | `app.palette` |
| Settings… | ⌘, | Ctrl+, | `app.settings` |
| Keyboard Shortcuts… | ⌘/ | Ctrl+/ | `app.shortcuts` |
| Open Settings File |  |  | `app.settings_file` |
| Reload Settings |  |  | `app.reload_settings` |
| Check for Updates… |  |  | `app.check_updates` |
| Make Satchel the Default for Folders… |  |  | `app.make_default` |
| Restore the System Default for Folders… |  |  | `app.restore_default` |
| Clear Filter and Selection | ⎋ | Esc | `app.clear` |
| Copy | ⌘C | Ctrl+C | `file.copy` |
| Cut | ⌘X | Ctrl+X | `file.cut` |
| Paste | ⌘V | Ctrl+V | `file.paste` |
| Move Here (Paste and Move) | ⌥⌘V | Ctrl+Alt+V | `file.paste_move` |
| Copy to Other Pane | F5 | F5 | `file.copy_to_other` |
| Move to Other Pane | F6 | F6 | `file.move_to_other` |
| Copy Path | ⇧⌘C, ⌥⌘C | Ctrl+Shift+C, Ctrl+Alt+C | `file.copy_path` |
| Duplicate | ⌘D | Ctrl+D | `file.duplicate` |
| Make Symbolic Link |  |  | `file.make_link` |
| Rename… | F2, ⇧⌘R | F2, Ctrl+Shift+R | `file.rename` |
| Batch Rename… | ⌥⌘R | Ctrl+Alt+R | `file.batch_rename` |
| New Folder | ⇧⌘N | Ctrl+Shift+N | `file.new_folder` |
| New File | ⌥⌘N | Ctrl+Alt+N | `file.new_file` |
| Compress |  |  | `file.compress` |
| Extract Here |  |  | `file.extract` |
| Move to Trash | ⌘⌫, ⌦ | Ctrl+Backspace, Delete | `file.trash` |
| Delete Permanently… | ⌥⌘⌫ | Shift+Delete | `file.delete` |
| Put Back |  |  | `file.put_back` |
| Empty the Trash / Recycle Bin… |  |  | `file.empty_trash` |
| Undo | ⌘Z | Ctrl+Z | `file.undo` |
| Redo | ⇧⌘Z | Ctrl+Shift+Z, Ctrl+Y | `file.redo` |
| Cancel File Operation |  |  | `file.cancel` |
| Move Up | ↑ | ↑ | `select.up` |
| Move Down | ↓ | ↓ | `select.down` |
| Move Up a Page | ⇞ | Page Up | `select.page_up` |
| Move Down a Page | ⇟ | Page Down | `select.page_down` |
| Move to First | ↖ | Home | `select.first` |
| Move to Last | ↘ | End | `select.last` |
| Extend Selection Up | ⇧↑ | Shift+↑ | `select.extend_up` |
| Extend Selection Down | ⇧↓ | Shift+↓ | `select.extend_down` |
| Extend Selection Up a Page | ⇧⇞ | Shift+Page Up | `select.extend_page_up` |
| Extend Selection Down a Page | ⇧⇟ | Shift+Page Down | `select.extend_page_down` |
| Extend Selection to First | ⇧↖ | Shift+Home | `select.extend_first` |
| Extend Selection to Last | ⇧↘ | Shift+End | `select.extend_last` |
| Select All | ⌘A | Ctrl+A | `select.all` |
| Select by Pattern… | ⌘S | Ctrl+S | `select.pattern` |
| Invert Selection | ⇧⌘I | Ctrl+Shift+I | `select.invert` |
| Select All of This Kind |  |  | `select.kind` |
| Show or Hide Hidden Files | ⌘., ⇧⌘. | Ctrl+., Ctrl+Shift+. | `view.hidden` |
| Sort by Name |  |  | `view.sort_name` |
| Sort by Kind |  |  | `view.sort_kind` |
| Sort by Size |  |  | `view.sort_size` |
| Sort by Date Modified |  |  | `view.sort_modified` |
| Sort by Date Created |  |  | `view.sort_created` |
| Reverse Sort Order |  |  | `view.sort_reverse` |
| Keep Folders First (Toggle) |  |  | `view.folders_first` |
| Quick Preview (Toggle) | Space | Space | `view.preview` |
| Close Preview |  |  | `view.close_preview` |
| As List | ⌥⌘1 | Ctrl+Alt+1 | `view.as_list` |
| As Icons | ⌥⌘2 | Ctrl+Alt+2 | `view.as_icons` |
| As Columns | ⌥⌘3 | Ctrl+Alt+3 | `view.as_columns` |
| As Tiles | ⌥⌘4 | Ctrl+Alt+4 | `view.as_tiles` |
| Larger Icons | ⌥⌘+, ⌥⌘= | Ctrl+Alt++, Ctrl+Alt+= | `view.larger_icons` |
| Smaller Icons | ⌥⌘- | Ctrl+Alt+- | `view.smaller_icons` |
| Zoom In | ⌘+, ⌘= | Ctrl++, Ctrl+= | `view.zoom_in` |
| Zoom Out | ⌘- | Ctrl+- | `view.zoom_out` |
| Actual Size | ⌘0 | Ctrl+0 | `view.zoom_reset` |
| Show or Hide the Kind Column |  |  | `view.column_kind` |
| Show or Hide the Extension Column |  |  | `view.column_extension` |
| Show or Hide the Size Column |  |  | `view.column_size` |
| Show or Hide the Date Modified Column |  |  | `view.column_modified` |
| Show or Hide the Date Created Column |  |  | `view.column_created` |
| Show or Hide the Permissions (Windows: Attributes) Column |  |  | `view.column_permissions` |
| Reset Columns |  |  | `view.reset_columns` |
| Column Options… |  |  | `view.column_options` |
| New Window | ⌘N | Ctrl+N | `window.new` |
| Open in New Window | ⇧⌘O | Ctrl+Shift+O | `window.open_folder` |
| New Tab | ⌘T | Ctrl+T | `tab.new` |
| Close Tab | ⌘W | Ctrl+W | `tab.close` |
| Next Tab | ⌃⇥, ⇧⌘] | Ctrl+Tab, Ctrl+Shift+] | `tab.next` |
| Previous Tab | ⌃⇧⇥, ⇧⌘[ | Ctrl+Shift+Tab, Ctrl+Shift+[ | `tab.previous` |
| Reopen Closed Tab | ⇧⌘T | Ctrl+Shift+T | `tab.reopen` |
| Move Tab Left | ⌃⇧⇞ | Ctrl+Shift+Page Up | `tab.move_left` |
| Move Tab Right | ⌃⇧⇟ | Ctrl+Shift+Page Down | `tab.move_right` |
| Move Tab to Other Pane | ⇧⌘\ | Ctrl+Shift+\ | `tab.move_to_other_pane` |
| Split View (Toggle) | ⌘\ | Ctrl+\ | `pane.split` |
| Switch to Other Pane | ⇥ | Tab | `pane.switch` |
| Focus Sidebar | ⇧⌘E | Ctrl+Shift+E | `sidebar.focus` |
| Add to Sidebar | ⇧⌘B | Ctrl+Shift+B | `sidebar.add` |
| Remove from Sidebar |  |  | `sidebar.remove` |
| Eject | ⌘E | Ctrl+E | `volume.eject` |
| Go to sidebar place 1…9 | ⌘1 … ⌘9 | Ctrl+1 … Ctrl+9 | `place.1` … `place.9` |
<!-- commands:end -->

Notes: paste copies, or moves what you cut; ⌥⌘V always moves. A paste goes into the folder it
was asked for in, each paste on its own (two asked before the clipboard answers keep their own
folders), and is refused if that folder was moved or replaced before the clipboard answered.
Two panes on one folder by different paths (a symlink to it) are known to be the same folder.
The palette names ⌘\ "Split View" or "Close Split View", and Space "Quick Preview" or "Close
Preview", whichever it will do. Delete Permanently is ⌥⌘⌫ on macOS and Shift+Delete on Windows and
Linux, each platform's own convention. Undo and redo refuse if any item changed since. Ctrl+Y
(redo) is Windows' only; Linux has Ctrl+Shift+Z. Move Tab Left and Right are ⌃⇧Page Up and
⌃⇧Page Down on every platform, as in browsers off macOS. ⌘R also reads the sidebar's Locations again. ⌘E ejects the volume the active pane is on; the palette names it ("Eject “USB”"). Add to Sidebar has no key: Finder's ⌃⌘T is ⌘T (New Tab) off macOS, so a settings file shared between machines would clash. Rename selects the name before the extension; Enter saves, Esc cancels. With two or more items selected, Rename opens Batch Rename. Esc also cancels
a running copy or move.

## Accessibility

**Blood's `ui` can say less than Satchel would need, and nothing at all on Linux.** What's missing, and what
Satchel does about it, is in [`BLOOD-GAPS.md`](../BLOOD-GAPS.md). No screen reader has been run against this
version on any system: what follows is what the tests check in the tree `ui` hands over
(`src/a11y_*tests.blood`) and what its adapters' source says they pass on.

- **Linux:** a screen reader hears nothing. `ui`'s Linux adapter is switched off.
- **Windows:** files, folders, lists and panels have no name of their own there, so each carries its words as
  text inside it. Whether an item is selected is only among those words.
- **macOS:** nearly every part has its words, with plainer roles than before. VoiceOver's press does nothing
  on a file; the arrow keys and Enter do.

On macOS and Windows:

- **The file list** is a list named for its folder ("Files in Downloads"). Each row is an item named from its
  cells in reading order (name, kind, size, modified: "notes.txt, txt, 5 KB, Today 10:30"; a folder says
  "Folder" when the Kind column is hidden), with its place in the whole folder. The keys act on the list
  whenever no field has them, and each item they go to is announced; the reader's own cursor doesn't follow.
  The columns of the column view are lists the same way.
- **The sidebar's places, the tabs, the path bar, the column headers and the menus' rows** are buttons. The one
  that's on says "selected", the header that sorts says which way, and a shortcut is read as the button's value.
- **What Satchel says by itself:** results ("Moved 3 items to the Trash") when the user is idle, failures at
  once, a question's title and text as it opens, the command or folder the arrows are on in the palette and
  Jump, how many items a pattern matches, and Get Info's total once it's counted. Progress isn't announced
  (it changes many times a second).
- **Cards and dialogs** take what's behind them out of reach, take the keys as they open and give them back when
  they close.

**Keyboard only.** Every command is in the palette (⌘K), including those with no key (Sort by
Name, Kind, Size or Date, Batch Rename, Select All of This Kind, Open With, Add to Sidebar…),
and every column's Show/Hide and Folders First; "Column Options…" opens the header's menu
itself, under the header, for the arrows and Enter. Widths
can't be changed from the keyboard yet (Reset Columns puts them back).
Sidebar places are ⌘1–9 and "Go to …" in the palette, ⌘I is Get Info and ⌘E ejects; the breadcrumbs are ⌘↑ (parent) and ⌘L (type a path, Tab completes).
Tab walks the window's buttons and fields and the preview's contents (and switches panes
when the window is split). Focus shows as the selection (the accent colour in the active pane,
grey in the other, with an accent line along the active pane's top), the caret in a field, a
ring on the dialog's focused button, the menu's highlight, and a ring on the preview's contents.

**The tree is built with every frame**, reader or not: `ui` has no way to build it only when one asks.

**OS settings.** Satchel never animates, so reduce motion changes nothing. `ui` doesn't report
increased contrast or a larger text size, so those settings don't change Satchel.

## Settings

**The Settings page** (⌘, or Ctrl+,, "Settings" at the foot of the sidebar, or the palette) has the
everyday ones. A change applies at once, in every window, and is saved. ↑ ↓ move, Space or Enter
changes, ← → step through choices, Esc closes. **Zoom** has − and +, and Reset when it isn't 100%.
In a window too short for all of them (a zoomed one is) the settings scroll, by the wheel or with the row the
keys are on, and the tabs and Done stay where they are. Under 346 points the card is drawn tighter.

**Its Shortcuts tab** (⌘/ or Ctrl+/) lists every command with its keys; a dot marks those you changed.
Type to search by command, group or keys, and "Modified" shows only what's different from the defaults.
Enter, Record or a double-click takes the next keys you press as the command's shortcut, ⇧Enter or
"+ Add" adds them to those it has, and Esc cancels. If another command has those keys, Satchel says
which and asks before it takes them. Under the list, a click on one of the selected command's keys
removes it, Clear removes them all, and Reset brings its defaults back. Keys that don't fit on one line go on
more, as long as a row of the list still shows; in the smallest window at a high zoom the rest are counted
("+2") and come up as those before them are removed. **Reset All** asks first, in red: only its own button
does it, and Esc or Cancel doesn't.

**The theme** is the colours and nothing else: **Leather** (brown leather, brass and paper, as the icon;
the default) or **Blue** (cool greys). Each has light and dark colours, and which of the two shows is
your system's setting. All of them are in `src/view/themes.blood`.

**The mode** chooses the layout, chrome and conventions. It's a preset over the five settings under it:
**macOS** (Finder-inspired; default on macOS) or **Windows** (Explorer-inspired; default on Windows and
Linux). Change one of the five and the mode says **Custom**, which can't be picked itself; pick macOS or
Windows to set all five again.

| Setting | macOS | Windows |
| --- | --- | --- |
| Sidebar (`sidebar`) | Places (`places`) | File tree (`tree`) |
| Tab bar (`tabs`) | Below path (`below`) | Top (`above`) |
| Address bar (`address_bar`) | Flat, the view switcher beside it (`flat`) | Framed, the view switcher in the status bar (`framed`) |
| Rows & chrome (`row_style`) | Striped rows, solid selection, ▸ on folders (`macos`) | No stripes, a mark at the left edge, folder icons, crisper corners (`windows`) |
| Labels & shortcuts (`labels`) | Favorites, Drives, Get Info (`macos`) | Quick access, This PC, Properties; starts in This PC; `Alt+Enter`, `Alt+D`, `F4` (`windows`) |

**Everything is in one JSON file**, `settings.json`, keybindings included, so you can keep it with
your dotfiles. The page's "Open settings.json" (or "Open Settings File" in the palette) opens it,
and makes it first if it isn't there, with every setting at its default. Nothing watches the file:
run "Reload Settings" after saving (or restart).

| Platform | File |
| --- | --- |
| macOS | `~/Library/Application Support/Satchel/settings.json` |
| Linux | `$XDG_CONFIG_HOME/satchel/settings.json` (default `~/.config/satchel/settings.json`) |
| Windows | `%APPDATA%\Satchel\settings.json` |

The page changes only the setting you change, in place: your comments, order and layout stay. If the
file is a link (as dotfile managers make them), what it points to is written and the link stays. A
file with a mistake in it is never written: the change applies, and the status bar says which line
to fix.

```jsonc
{
  "general": {
    "show_hidden": false,       // show hidden files in new windows (⌘. toggles)
    "sort": "name",             // "name", "kind", "size", "modified" or "created"
    "sort_descending": null,    // null: size and the dates sort largest and newest first
    "folders_first": true,      // folders above files under any sort ("Folders First" toggles it)
    "start_folder": null,       // when none is given on the command line: "~/Projects", or "drives" for This PC / Drives
    "places": null              // the sidebar's default favorites, until you change them in Satchel: ["~", "~/Projects"]
  },
  "mouse": {
    "click_on_press": true      // clicks act as the button goes down; false: when you let go
  },
  "view": {
    "theme": "leather",         // the colours: "leather" or "blue"
    "mode": null,               // "macos", "windows" or "custom"; null: macOS on macOS, Windows on Windows and Linux
    "sidebar": null,            // "places" or "tree"; this and the next four: null is what the mode has
    "tabs": null,               // "below" or "above" the path
    "address_bar": null,        // "flat" or "framed"
    "row_style": null,          // "macos" or "windows"
    "labels": null,             // "macos" or "windows": the names of things, and the keys that go with them
    "default": "list",          // how new tabs show their folder: "list", "icons", "columns" or "tiles"
    "icon_size": "medium"       // the icon view's icons to start with: "small", "medium" or "large"
  },
  "jump": {
    "enabled": true,            // remember visited folders for Jump (⌘J)
    "exclude": []               // never remembered: ["/tmp/**", "**/node_modules"]; "dir/**" is dir and all in it
  },
  "search": {
    "cross_devices": false      // Search in This Folder also walks file systems mounted inside it
  },
  "select": {
    "case_sensitive": null      // Select by Pattern; null: true on Linux, false on macOS and Windows
  },
  "updates": {
    "auto": true                // check on launch and every 4 hours, and install in the background
  },
  "keys": {                     // ids are in the key table above
    "file.trash": ["cmd+backspace", "delete"], // replaces the command's default keys
    "file.duplicate": [],                      // unbinds it
    "app.palette": ["cmd+p"]
  }
}
```

Comments and trailing commas are fine; what Satchel writes itself is plain JSON. `null`, or leaving a
setting out, is its default.

**From `config.toml`:** the settings file was `config.toml` up to v0.1.0-alpha.11. It's still read
while there's no `settings.json`. The first change on the page (or "Open Settings File") makes
`settings.json` with everything it says, and from then on only that is read; `config.toml` is left
as it was, yours to delete.

In a key, `cmd` is ⌘ on macOS and Ctrl elsewhere; `ctrl`, `alt` (`option`), `shift` and
`super` name those keys. A binding takes its key from any command that had it by default, and if
two lines bind the same key the later one gets it (and the status bar says so). Off macOS
`cmd+g` and `ctrl+g` are the same key. Only `[]` unbinds: a list whose keys are all typos keeps
the defaults. Mistakes never stop Satchel: the status bar shows the first one ("Settings: line 12:
unknown command 'file.trahs' (did you mean 'file.trash'?)"), everything valid still applies, and
the rest keeps its default. A missing comma is read past; after a worse slip, the rest of
the file isn't read. `places` is the sidebar's default list: once you add,
remove or move a favorite, the list lives in `sidebar.toml` beside this file (see
[The sidebar](#the-sidebar-favorites-and-locations)), and `places` waits until that file is
deleted. The file is read at
startup on the thread that reads the first folder, and by Reload Settings on a worker, so it
never holds up the window. Only a regular file up to 1 MB is read; anything else (a folder, a
pipe, a huge file) is reported and ignored.


## Platform notes

All three build, pass tests and pass clippy in CI. How much has been run for real differs:

- **macOS** (main target, used daily): content sits under a transparent titlebar, with the
  traffic lights in the sidebar. The sidebar's Locations are what's mounted in `/Volumes`.
- **Linux**: needs glibc 2.35 or later, a Vulkan driver (a software one will do), and `libxcb`,
  `libwayland-client`, `libxkbcommon`, `libfontconfig`, `libfreetype` and `libharfbuzz`, on X11 and
  Wayland both: every desktop has them, a minimal install may not (`apt install libxcb1
  libwayland-client0 libxkbcommon0 libfontconfig1 libfreetype6 libharfbuzz0b mesa-vulkan-drivers`).
  Without one of them it doesn't start, and only a terminal says why. Opens files (and Show in
  folder, the settings file) with `xdg-open`, or `gio open` where there's no `xdg-open`; with
  neither, it says so. The sidebar's Locations are the mounts under `/media`, `/run/media` and
  `/mnt`. Checked at runtime only under Xvfb with Mesa's software Vulkan (Ubuntu 24.04): the window
  opens and lists a folder, and synthetic X key presses (XTest) filter, move the selection and drive
  the command palette and settings reload. Under Xvfb too: the in-window context menu, Delete
  Permanently, and a trash on a disk with no usable trash (a folder on `/`, which this user can't
  write, with the home trash on another disk) asking before it deletes. Also under Xvfb, from the
  tarball installed into a fresh home: the desktop file's `Exec` opens the folder, "Make Satchel the
  Default for Folders…" through the palette and its dialog, a ShowItems call starting Satchel
  through D-Bus activation with the item selected, a second call opening a tab in it, and
  `--restore-folder-default`. Milestone 12 under Xvfb: the sidebar with a custom favorite, a missing
  one dimmed and a Locations entry (`/mnt/local`), its context menus, dragging a favorite to reorder
  (and the file rewritten), Open With's list for a text file (Mousepad, Vim), and Get Info for a
  file and for `/usr`, whose total streamed in and matched `find /usr -xdev | wc -l` and `du -sb`
  exactly. Not ejected (nothing removable there). Not yet checked: Wayland, a real GPU, a real
  keyboard and input methods, drag and drop, clipboard, undoing a trash, `xdg-open`.
- **Windows**: drive letters, hidden attribute, Recycle Bin, `explorer /select,`. Compiles and
  passes tests in CI but **has never been run**: everything at runtime is unchecked.
- **Milestone 14, not run for real:** emptying a real Trash on any platform (tests use fixture
  trashes, never the user's), the Full Disk Access message on a Mac without it, Windows'
  `SHEmptyRecycleBinW`, and dragging tabs with a real pointer. The universal package's Intel
  slice is run only on CI's macOS runner, and only when that runner has Rosetta (otherwise CI
  warns and goes on); the M4 Pro here has no Rosetta.
- **macOS packaging**, checked on the M4 Pro: `Satchel.app` passes `plutil -lint` and `codesign
  --verify`, its icon has every size, it launches with `open` and quits, a folder passed at
  launch (`open -a Satchel.app dir`) opens in its first tab, and one sent to the running app opens
  a new tab. Making it the default wasn't tried there (it would change the Mac's real setting);
  the logic is tested with a stand-in for LaunchServices, and reading the current viewer is
  tested for real.

Trash uses NSFileManager on macOS, the freedesktop.org spec on Linux, and the Recycle Bin on
Windows (see [Trash and Delete Permanently](#trash-and-delete-permanently)). Undoing a trash puts
the item back on macOS and Linux (on Linux its `.trashinfo` is removed too). Windows doesn't
report where the item went, so restore it from the Recycle Bin there.

### Test by hand on the Mac

Built, tested and linted on the M4 Pro, but not run there yet (its GUI session was unavailable).
On the Mac, check:

- [ ] Plug in a USB stick: it appears under Locations by itself (the mount notification), and
      the boot volume's "Macintosh HD" alias doesn't.
- [ ] Eject it with ⏏: "Ejected “USB”", and it leaves the list. With a file on it open in
      another app (Preview), Eject says it's in use and nothing is ejected. A disk image
      (`.dmg`) and a network share eject too.
- [ ] With a pane inside the stick, ⌘E ejects it and the pane goes to Home first.
- [ ] Right-click a `.txt` file, Open With…: TextEdit (default) comes first, then the other
      editors; picking one opens the file in it. "Open With…" from the palette lists the same
      apps.
- [ ] Get Info (⌘I) on `~/Library`: the total streams in, and moving the selection stops it.
      Created and accessed dates show; permissions and owner look like `ls -l`.
- [ ] Add a folder to the sidebar, quit, reopen: it's still there. Drag a favorite up and down.
      Rename the folder in Finder, relaunch: it's dimmed, and a click says it isn't there.
- [ ] Without Full Disk Access, the sidebar's Trash and "Empty the Trash…" say how to grant it;
      with it, the dialog counts the items and size, Cancel keeps them, Empty Trash empties
      `~/.Trash` (and a USB stick's `.Trashes`), and Finder's Trash shows empty.
- [ ] ⌥⌘N in each view (list, icons, columns, tiles): `untitled.txt` with "untitled" selected
      for renaming. Make Symbolic Link on a file: `… link.txt` opens the file from Finder too, and moved to the
      Desktop it still does. Show Original on it selects the file.
- [ ] On an Intel Mac (or `arch -x86_64` with Rosetta), the universal `Satchel.app` opens.
- [ ] Drag a tab along its strip, and onto the other pane of a split window.
- [ ] Flick a file row a short way and let go at once (one pane), then press ⌘J: Jump opens,
      and the status bar says how to move files. Run it with `SATCHEL_DRAG_LOG=1` (from a
      terminal) to log the drag's events: each drag-out asked, started (with the buttons down
      then, and "released" when Satchel gave the session its release) and ended, the run loop's
      mode as it changes, every key and click AppKit dispatches, and every key that reaches
      Satchel (`src/draglog.blood`).

### Test by hand on Windows

CI builds and tests Windows (including a real Recycle Bin trash of a file on `C:` and a refused
one through `\\localhost\C$`), but nobody has run Satchel there. On a real machine, check:

- [ ] Trash a file and a folder on `C:`: they're in the Recycle Bin, and Restore puts them back.
- [ ] Trash on a USB stick: the "Can't Move to the Recycle Bin" question appears; Cancel keeps
      the files, Delete Permanently removes them.
- [ ] Trash on a network share (a mapped drive and a `\\server\share` path): the question.
- [ ] Trash on a Cryptomator or other WinFsp drive: the question, and nothing disappears
      without it (the reported case where Windows deleted for good with no warning).
- [ ] Trash a file bigger than the drive's Recycle Bin limit (Recycle Bin properties, "Custom
      size"): the question, and the file is still there after Cancel.
- [ ] Shift+Delete asks, names the items, and deletes; a read-only file and a folder with a
      junction inside (the junction's target stays) go too.
- [ ] Right-click opens Satchel's menu with the same items as on macOS.
- [ ] With Satchel running, `satchel.exe C:\Users` from a terminal (and a folder opened from
      Explorer once Satchel is the default) opens a tab in the running window, which comes to
      the front, and no second window opens.
- [ ] `satchel.exe` shows its icon in Explorer and the taskbar, and Properties → Details shows
      Satchel and its version; no console window opens with it.
- [ ] Plug in a USB stick: its drive appears under Locations by itself (`WM_DEVICECHANGE`), with
      its label. Eject it (⏏): "Ejected “…”"; with a file on it open in Notepad, it says it's in
      use. A card reader with no card adds no "insert a disk" dialog.
- [ ] Right-click a file → Open With…: Windows' own dialog, with the default app first.
- [ ] "Empty the Recycle Bin…": the dialog counts the items and size; Empty Recycle Bin empties
      it with no Windows dialog, progress window or sound, and the result's count matches.
- [ ] Get Info (Ctrl+I) shows attributes (Read-only, Hidden…) and a folder's total.
- [ ] Make Symbolic Link on a file and a folder without Developer Mode: the status bar says
      they're shortcuts, and double-clicking `… link.lnk` in Explorer opens the item; with
      Developer Mode on, they're symbolic links (`dir` shows `<SYMLINK>` and `<SYMLINKD>`).
      ⌘Z (Ctrl+Z) removes them either way; Ctrl+Y makes them again.
- [ ] "Make Satchel the Default for Folders…": double-clicking a folder in Explorer, a drive in
      This PC and Win+E open Satchel; "Restore the System Default for Folders…" brings Explorer
      back for all three, and `reg query HKCU\Software\Classes\Directory\shell` is as before.

## Not yet

File watching (use ⌘R), Open With's "Other…" on macOS and Linux, Put Back on macOS and
Windows, emptying the trashes of network shares, the
sidebar's Locations refreshing by themselves on Linux (right-click or ⌘R), changing attributes
in Get Info, rich previews and icon-view thumbnails
(PDF, video, documents) on Linux and
new (uncached) thumbnails on Windows (see Quick preview), syntax highlighting in the text
preview, regular expressions in Select by Pattern, more than one operation
at a time, dragging a tab out into a window of its own, windows remembered across launches,
and notarized and signed packages. What Blood's `ui` holds back is in
[`BLOOD-GAPS.md`](../BLOOD-GAPS.md).

# Satchel

A small, fast file manager for macOS, Windows and Linux. It works the way Finder and Explorer do,
looks the same on all three, and does everything from the keyboard too.

![Satchel](docs/satchel.png)

- **Fast.** No indexing, no cache, no animations, and nothing runs in the background.
- **Safe.** It never overwrites a file. Moves, copies and renames can be undone, what you delete goes
  to the Trash, and it asks before anything permanent.
- **Tabs and split view**, with list, column, tile and icon views.
- **One box for every command** (⌘K on macOS, Ctrl+K elsewhere), which also shows its shortcut.
- **Also built in:** quick preview, search, jumping to folders you use often, batch rename, zip and tar.

Satchel is in alpha: expect rough edges.

## Install

**macOS and Linux**

```sh
curl -fsSL https://satchel.smr.gg/install.sh | sh
```

**Windows**, in PowerShell

```powershell
irm https://satchel.smr.gg/install.ps1 | iex
```

No administrator rights needed. Then open Satchel from Applications, the Start menu or your app
launcher.

It needs an Apple Silicon Mac (macOS 14.4 or later), 64-bit Windows 10 or 11, or 64-bit Linux
(x86_64 or arm64) from 2022 or later, such as Ubuntu 22.04 or Debian 12, with a Vulkan graphics
driver.

**To update,** Satchel checks for and installs updates automatically in the background—click
**"Restart to update"** in the bottom-left corner when it appears. You can also click the version
number at the bottom left to check manually, or run the same install command again.

## Uninstall

- **macOS:** move Satchel from Applications to the Trash.
- **Windows:** delete the folder `%LOCALAPPDATA%\Programs\Satchel`, and Satchel in the Start menu.
- **Linux:** `curl -fsSL https://raw.githubusercontent.com/smrdotgg/satchel/main/packaging/linux/uninstall.sh | sh`

If you made Satchel the default for folders, first run "Restore the System Default for Folders…"
in it. On Linux the command does that for you.

## More

- [How everything works](docs/GUIDE.md): every feature, all the shortcuts and the settings, and how to
  build it
- [All releases](https://github.com/smrdotgg/satchel/releases)
- [Report a problem](https://github.com/smrdotgg/satchel/issues)

[MIT licence](LICENSE)

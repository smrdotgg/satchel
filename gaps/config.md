# What Blood leaves out for settings and keys, and what Satchel does instead

Nobody using Satchel notices any of these, unless it says so.

## Keys (`ui.KeyIn`, `ui.Mods`)

- **The key's own character and its place.** `ui` reports one character for a key: on Linux the one
  Shift makes, on macOS and Windows, with a modifier held, the one without. It says neither which of
  them it is nor where the key sits. `Chord.matches_on` knows each system's way and turns a shifted
  character back by the US layout. **People notice:**
  - On a Cyrillic or Greek layout, Ctrl+C and every other letter shortcut does nothing on Linux and
    macOS until they switch to a Latin one. Satchel doesn't guess: a table from Russian letters to US
    keys would fix that one layout, and is the owner's to choose.
  - On a layout whose Shift differs from the US one, a shortcut on Shift and a digit or a sign isn't
    found on Linux: Ctrl+Shift+7 on a German keyboard arrives as `/`.
- **Keys never reported.** Insert, Menu, Print Screen, Scroll Lock, Pause and F13 to F24. The settings
  file still takes them, so a file that has them stays as it is, but pressing them does nothing.
- **Keys `ui` keeps.** Ctrl+Q and F11 on Linux and Windows never reach Satchel, so they can't be bound
  to anything else there.
- **Alt and a letter on Windows** seems not to arrive as a shortcut. Read from `ui`'s source, not
  tried.

## The standard library

- **Settings with comments.** `std.json` drops comments and places. `satchel.json` keeps both, says
  what's wrong with a line, and changes one value where it stands.
- **TOML.** There's no reader. `satchel.toml` reads all of TOML 1.1, for `columns.toml` and the older
  `config.toml`.
- **White space.** `str.trim` knows ASCII's only. `satchel.words.trim` knows Unicode's.
- **The environment** can only be read on the main thread. `config.Dirs.read()` takes what's needed
  once, there, and everything else is given it.

## The language

- **Enums and numbers.** An enum has no number, so a command's row in the table is found by a `match`
  that names all of them (`src/commands/table.blood`).

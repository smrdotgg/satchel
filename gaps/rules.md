# Gaps met by the rules modules

- **No full Unicode case mapping in `std.text`.** It maps one character to one, so `ß`, `İ`, `ŉ` and a
  final sigma come out wrong. `src/casing.blood` has the full mapping, tables included (Unicode 17).
  Everything that compares names must use it. Users notice nothing.
- **`pkg/regex` has no limit on how big a pattern compiles, and no way to ask.** `src/rename/regex.blood`
  reads the pattern first, counts its size and gives the messages. About 600 lines that a size limit and
  typed errors in the package would replace.
- **`pkg/regex` takes time with the square of a row of `a*`.** `pike_add_thread` follows a repeat head's
  exit even when it has been there for this character. `(?:(?:a*)+){510}` took 650 ms on a 255-character
  name. Patterns are held to 256 such repeats (about 40 ms). Users notice only that a pattern with more
  is "too big".
- **`pkg/regex` refuses a repeat right after flags (`a(?i)+`) and groups more than 32 deep.** The rename
  dialog shows its message.
- **`ui` counts clicks with a fixed 400 ms, for each target.** The system's double-click time isn't
  offered. `src/click.blood` asks macOS itself, and uses half a second on Windows and Linux. Views should use `Clicks.second_click`, not
  `ui`'s count.
- **An iterator can't borrow what it walks and be stepped by hand.** `Marked` has `next(after)` and
  `each` instead of an iterator.
- **`blood test` clears the environment for tests without effects**, `LD_LIBRARY_PATH` too, so they can't
  find `libwgpu_native.so` once the package links `ui`. Worked round outside the tree with a linker
  wrapper that adds an rpath.

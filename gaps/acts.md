# What Blood leaves out for the commands on files, and what Satchel does instead

- **No menus of the system's.** `ui` has no context menu and no menu bar (Satchel had no menu bar before
  either). The right-click menu, which was the system's on macOS and Windows, is Satchel's own card in the
  window on every platform (`src/menu.blood`, `src/app/menus.blood`), as it was on Linux: same items, same
  order, same words, same keys. What people notice on macOS and Windows:
  - It doesn't look like the system's menus, and can't reach past the window's edge.
  - It's one level deep. "Open With" was a submenu of the apps on macOS and Windows; now it's one row, "Open
    With…", which opens the box that lists them (on Windows, the system's own dialog).
  - What a screen reader loses is in `gaps/panels.md`.
- **A dialog left open while the item is renamed** can only come about in a listing of more than 50,000 items
  now: each pane has a listing of its own, which takes a rename at once. The identity taken when the dialog
  opened is what keeps the wrong item from being deleted, and says so.
- **No stand-in for a disk that stalls halfway through a file.** What quitting does to such a copy is tested
  with a desk that never answers (`src/app/job_tests.blood`) and, in the worker, with steps told and refused
  (`src/leftovers_tests.blood`). Nothing to notice.
- **A field that `ui` keeps itself (`View.field`) loses its place.** After a key, `ui` builds the window once
  more before Satchel can act on what the field said. The field gets its old text back and then the new one, and
  each time its cursor goes to the end and its undo history is dropped. So in the search's field, the cards'
  and Batch Rename's, a second letter typed in the middle of the text lands at its end, and Ctrl+Z does
  nothing. The rename's field is kept in the state instead (`edit_field`, `Rename.edit`), and has neither
  problem; it also opens with the name before the extension selected, which `View.field` can't do. The others
  need the same. Nor does `ui` measure a field's letters by itself: it draws the cursor as if all were as wide,
  through the letters, and puts it there on a click. The rename's are measured (`measure_rename`); the others
  need that too.

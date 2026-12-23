# Gaps met by the folder

- **No plain value can be shared for reading.** A listing can't be held by a folder on screen, a second pane
  and a worker at once, as an `Arc` would let it. The folder owns its listing. A reload that keeps the
  selection copies the selected names and identities for its worker: everything selected in a folder of
  100,000 takes 9 to 25 ms, once, when the reload is asked for. A split copies up to 20,000 entries, and
  reads a bigger folder again. Users notice at most a frame or two late with a very big selection, and a
  moment before the second pane of a very big folder fills.
- **Going through a vector of structs costs a few cache misses each.** Filtering 100,000 entries took 7 to
  15 ms and sorting them 90 to 2,000 ms. The reading worker now also builds `src/folder/index.blood`: names,
  sizes and flags side by side, and the order by name. It takes about 25 ms more on the worker for 100,000
  entries, and some 50 bytes an entry with the names. Users notice nothing.
- **Freeing a big listing takes longer than a frame**, a string at a time. It's sent to a worker
  (`Ask.Gone`). Users notice nothing.
- **A function can't give out a view of a struct from an `Option` once that struct is big.** The checker says
  `view_escapes` for the same code that passes with one field less. `Index` keeps its parts in a list of one.
- **What's in an `Option` can't be changed in place.** It's taken out, changed and put back everywhere
  (`std.mem.take`). Users notice nothing.

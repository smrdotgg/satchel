# What Blood leaves out for file operations, and what Satchel does instead

Everything here is worked around in `src/ops/` and `src/leftovers.blood`; nothing in `pkg/` is touched.

- **A foreign address can only be called where it was provided.** A Windows shortcut is written by
  objects of the shell, called through a table of addresses, so each call is a function of its own
  with a C name (`ops/lnk.blood`). Nothing to notice.
- **A stored function can't use the system or fail.** The Rust worker was given the trash as a function,
  and tests theirs. An operation is told which one instead (`Bin`), and tests step in through the
  callback that hears how far it is (`Told`). Nothing to notice.
- **What a closure captured can't be moved afterwards**, and `blood check src` doesn't say so: only
  checking that one file, or its tests, does. Those values are copied. Nothing to notice.
- **No stand-in for a disk that stalls.** Copying from a pipe, how the tests made a copy wait halfway, is
  refused now ("not a file or folder"), which it wasn't before: copying a pipe used to wait for ever.

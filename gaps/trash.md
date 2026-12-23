# Gaps found while writing the Trash

## No shared value without a hand-kept count

- **Missing:** a read-only value several others can point at (`Shared` must be released by hand, so it
  can't sit in a plain list that's cloned and dropped).
- **What Satchel does:** each item counted for Empty Trash carries its own copy of what its trash was
  (`satchel.trash.Pin`: the paths and the folders' identities).
- **What users notice:** nothing. A Trash with many thousands of items at its top level takes more
  memory while Empty Trash's dialog is open.

## Calls through a COM object's table only from a root

- **Missing:** `@indirect` calls from an ordinary function, which would let `IFileOperation` be called
  where it's used.
- **What Satchel does:** the whole delete (flags, item, perform) is one C function of its own,
  `satchel_bin_recycle`, called by its C name; its address is named so that it stays in the program.
- **What users notice:** nothing.

## Nothing tells a test build apart

- **Missing:** a way to compile something only for tests, or never for them, so that the user's own
  Trash can't be reached from a test at all.
- **What Satchel does:** whoever counts says which trashes (`satchel.trash.Trashes`, `System` or `Only`),
  with no default, and an operation run with the tests' trash (`satchel.ops.Bin.Beside`) never looks for
  the system's. A test must not say `System`.
- **What users notice:** nothing.

# What Blood leaves out for archives and Jump's history, and what Satchel does instead

Nobody using Satchel notices any of these, unless it says so.

## Compression

- **Unpacking a piece at a time.** `std.compress.deflate` takes the whole packed data and gives back
  the whole result, so an entry of 5 GB would need 5 GB of memory. `satchel.archive.Inflate` reads any
  length in under 1 MB. The tests hold it against the standard library's, on thousands of damaged
  streams too.
- **Packing a piece at a time.** The same the other way. `satchel.archive.Deflate` packs 1 MB at a
  time and joins the results into one stream. A piece can't refer to the one before it, so archives
  come out about 1% bigger than they could.
- **Where a gzip member ends.** `std.compress.gzip.Decoder` does stream, but goes on into the next
  member by itself. Extract has to stop with the member the tar ends in, so what a stranger put after
  it isn't unpacked for nothing. `satchel.archive.tar.Gz` does that, over our own `Inflate`.
- Blood's `zip` and `tar` packages weren't fetched or tried. Ours have the exact refusals and
  messages Satchel had.

## Files

- **Shortening an open file.** `satchel.fs.File` has no call for it, and `std.sys.Fs.truncate` takes
  the standard library's handle. `satchel.archive.cut` makes the system's call. It belongs in
  `fs/file.blood`.

## The language

- **Changing a value inside an `Option` or an enum.** A pattern gives a copy, never the value in its
  place. Jump's history takes the aggregate out, changes it and puts it back.
- **Closures can't be kept in a variable**, so a test's small helpers are functions.

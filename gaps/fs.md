# What Blood leaves out for files, and what Satchel does instead

Nobody using Satchel notices any of these, unless it says so.

## The standard library

- **What a file is.** `std.sys.Stat` has no birth time, device, permissions of the exact kind or
  Windows file ids. `satchel.fs.Meta` reads them with calls of our own (`src/ffi/`): `statx`,
  `fstatat`, `GetFileInformationByHandle` and a folder's own records.
- **Why something failed.** A `std.sys.IoError` can't be made with a system error's number or in our
  own words. `satchel.fs.IoError` has both, and the kinds Satchel tells apart.
- **Staying in an open folder.** Nothing in `std.sys.Fs` opens, reads, asks about or removes a name
  relative to a folder held open, which a delete that never follows a swapped link needs. `dirfd`
  has it.
- **Never replacing.** There's no rename that refuses a taken name, and no copy that reports how far
  it is, stops, or keeps the times and extended attributes. `noclobber` has them.
- **Starting programs.** `std.sys.Command` takes text only, and a file's name needn't be text.
  `satchel.fs.spawn` passes bytes.
- **Lower case.** `std.text.lower` goes letter by letter, so `İ` and a `Σ` at a word's end come out
  differently from what other programs give. `satchel.fs.lower` does those two itself.

## The language

- **Closures that fail.** A closure's type can't say which error it fails with, so `persist.locked`
  takes one that returns a `Result`.
- **System calls in closures.** A call that only some systems have, inside a closure, is compiled for
  every system, whatever check stands around the closure. Each "try again after a signal" loop is
  written out where its call is (`fs.retry`).
- **Two closures, one value.** Two closures given to one call can't both change the same value.
  `noclobber.copy_file` tells everything through one (`Copying`).
- **No values that live as long as the program.** Temporary names are random instead of counted, and
  the list of writers to wait for at exit belongs to the window's side.

## Testing

- `blood test` runs tests that touch nothing outside in an empty environment, where the graphics
  library isn't found on a machine that has it in a folder of its own. `BLOOD_TEST_VM=1` runs them
  without it.

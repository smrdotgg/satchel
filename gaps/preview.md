# What Blood leaves out for the preview, and what Satchel does instead

Satchel shows the same formats as before (PNG, JPEG, GIF, BMP, WebP, and what the OS makes a
thumbnail of), at the same limits. Nobody using it notices any of these, unless it says so.

## `image`

- **No way to stop.** Its decoders take a whole file and give a whole picture. The preview has to
  stop within a few rows and never hold more than it must, so PNG, JPEG, GIF and BMP have decoders
  of Satchel's own (`src/preview/`), which take the file 64 KB at a time and shrink it as rows come.
- **WebP** uses `image`'s, one call that can't be stopped: held to 4 megapixels, as before (NORTHSTAR's
  Exceptions log). It wants the file in memory, so Satchel hands it only the parts that hold the
  picture, once their sizes are checked. No encoder either: the tests carry small WebP files.
- **Large JPEGs decoded small.** `image`'s reduced sizes differ from other viewers' by up to 107 of
  255 for some blocks. Satchel's own are within 1 of what it showed before.

## The standard library

- **No inflating a bit at a time.** `std.compress` takes all the data and gives all of it back, which for
  a PNG is the whole picture. `src/preview/inflate.blood` does it a row at a time.
- **Links and folders by name.** `std.sys.Fs.list` and `read_link` take text, and a name needn't be
  text. The preview uses `satchel.fs` and `satchel.dirfd`.

## The language

- **A crash can't be caught.** An index out of range or an overflow ends the program, so there's no
  "Couldn't preview it: reading it failed unexpectedly" any more: a decoder with a bug would close
  Satchel. The decoders check every number a file gives before using it, and have been run over
  millions of broken files. (`image`'s WebP decoder too.)
- **Closures called after a lock.** A function that takes a closure and calls it after a block on a
  `Mutex` is refused by the compiler ("reading from an already-moved slot"). `Worker.run` keeps the
  two in separate functions, and `thumb.wait` leaves cancelling to its caller.
- **An unsafe service can't be shared.** Whatever needs `std.Unsafe` can't stand behind a service that
  threads share, so the tests' stand-in for the OS's thumbnailer is asked before it, not put in its place.
- **Calls through an address** (the Windows shell's object) are only allowed in a function that is a
  root of its own, called by its C name (`shell_image`).

## macOS and Windows (compiled, never run)

- **Quick Look's answer** comes through an Objective-C block put together by hand (`thumb/mac.blood`).
- **The Windows shell** is started and ended on the thread for each thumbnail; it was once for the
  preview's thread, which isn't one thread any more.

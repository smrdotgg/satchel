# What Blood leaves out for Compress, Extract and updates, and what Satchel does instead

## Updates

- **HTTPS that may be shipped.** Blood's own `http` and `tls` packages call themselves unaudited and
  not for production, so they weren't added. `satchel.update.Fetcher` runs the system's `curl`, which
  checks certificates against the system's trust store, with `wget` in its place off Windows. Nobody
  notices, unless a Linux system has neither: the check then says so and offers the releases page.
- **A setting of the user's own that turns the check off.** `insecure` in `~/.curlrc` and
  `check_certificate = off` in `~/.wgetrc` used to apply to updates too. Both are now overruled
  (`--no-insecure`, `--check-certificate`). Someone who relied on that behind a company's proxy has to
  add its certificate to the system's store.
- **wget and a redirect out of HTTPS.** `wget --https-only` still follows one to plain HTTP (tried with
  1.21.4). It's told to follow none, and Satchel reads each and asks for the next itself, over HTTPS
  only. wget2, which some systems install as `wget`, wasn't tried.
- **Which processor this is.** `std.os` doesn't say on Windows, so the environment is asked.
- **One file is no longer all of Satchel on Linux.** A Blood binary needs `libwgpu_native.so`. The
  updater swaps both, the library first, and puts both back if either fails. The package, the install
  scripts and the binary's `rpath` don't carry the library yet. Satchels already installed take only
  `satchel` out of a package, so one that needs the library beside it would leave them unable to
  start.

## Compress and Extract

- **A callback can't be stored in a struct**, so what hears of each item made is handed to every call
  of `satchel.archive.out.Out`. Nothing to notice.
- **How packed data is read and written a piece at a time** is in `gaps/archive.md`.

## Not tried

- Nothing here has run on macOS or Windows: it was compiled for both. That covers `ditto` and the
  bundle's swap, the renamed `satchel.exe`, starting the new version, and links on Windows.
- A file over 4 GB through Compress and Extract, and how fast either is.

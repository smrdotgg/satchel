# Volumes, free space, Drives and the sidebar: what Blood leaves out

- **Waiting for a program to end.** `std.sys.run_bytes_batch` naps between looks at its children (1 to
  50 ms) instead of sleeping until one ends. Eject waits that way for `udisksctl` or `gio`, on a
  worker, only while it runs. Eject can be said to be done up to 50 ms late; nobody notices.
- **What the system says about a failure.** `std.sys.IoError` keeps the kind and not always the
  number, so `satchel.volumes.os_text` puts the number back ("Permission denied (os error 13)"). On
  Windows the words are Blood's, not the system's, until `satchel.fs.IoError` is in.
- **`provide std.Unsafe`** is allowed only in the package's entry (and tests), so
  `scripts/cross.sh some.other.main` can't compile code that needs `Os`. For the macOS and Windows
  checks the entry was changed for the length of the check. Nothing to notice.
- **`-lwgpu_native` in tests.** Tests that need no window are run with an empty environment, so
  they don't find `libwgpu_native.so` unless the linker is told where it is (`-rpath`).
- **Volumes on macOS** come from the Objective-C runtime and `statfs`, `getattrlist` called
  directly (`src/volumes/mac.blood`); nothing in `pkg/` knows them. On Intel Macs plain `statfs`
  fills in an older, shorter structure than on Apple silicon; `mac_source` reads both.

# What Blood leaves out for building, packaging and releasing, and what Satchel does instead

Nobody using Satchel notices any of these, unless it says so.

## Building

- **No Blood for Windows.** Linux writes Satchel out as LLVM IR and Windows compiles and links it
  (`scripts/windows-exe.sh`). The export doesn't say which system libraries the packages ask for, or
  that Clang's own runtime is needed for half-precision numbers on processors from before 2013; the
  script adds both.
- **`blood test` runs only where Blood does**, and can't write its tests out for another system.
  `scripts/tests-exe.py` copies the sources, makes a function of every test and one program of them
  all. It knows the few forms tests take here, and stops at one it doesn't.
- **No say in the link.** `ui` names its libraries and the run path `/usr/local/lib`, and `blood build`
  has no option for static ones, other objects or another run path. `scripts/package.sh` gives
  Blood a compiler of its own that puts them in or takes them out. Blood also clears the
  environment, so what Clang needs from it is written into that compiler.
- **Newer glibc's names.** Blood's runtime, compiled on Ubuntu 24.04, asks for versions of three
  functions that 22.04 doesn't have. `packaging/linux/older-glibc.c` answers to them.
- **Processors.** Blood builds for AVX2, so for PCs from 2013 on. `BLOOD_CPU` asks for any 64-bit one; for
  another architecture it takes `generic` only, which on an Intel Mac is the oldest there is.
- **macOS 15.** Blood's own floor. `MACOSX_DEPLOYMENT_TARGET` moves it to 11, and CI has Clang refuse
  anything newer in the parts written in C and Objective-C. **Not tried** on a Mac older than CI's.
- **No Blood for Intel Macs** either, so an Intel Mac can't build Satchel. The Intel slice is made on
  an Apple silicon one.
- **`--target x86_64-apple-darwin` doesn't build.** What Blood hands Clang measures from one file to a
  name in another, which can't be written for Intel Macs, so Clang stops with "unsupported relocation
  with subtraction expression". `scripts/package.sh` gives Blood a compiler of its own that puts an
  empty, weak name in each file; the linker then takes the real one. If Blood writes these names
  another way, the build stops with the same error, or because the names aren't in the program.

## What `ui` asks for

- **A font has to be a path or an installed font's name.** On Linux Satchel's fonts are files in memory
  (`/proc/self/fd/N`). On Windows there's nothing like it, so Satchel stands in for
  `DWriteCreateFactory` and has DirectWrite answer to made-up paths from memory (`src/view/fonts.c`).
  It needs Windows 10 1703; before that, or if it goes wrong, text is in another font. **Never
  run on Windows.**
- **Libraries that must be there on Linux.** Wayland, xcb, xkbcommon, HarfBuzz, FreeType and fontconfig are
  linked, not looked for as it runs. **People notice:** without one of them, X11-only desktops
  included, Satchel doesn't start, and an update from a Satchel that didn't need them can't tell
  beforehand. Desktops have them all. wgpu-native and xcb-randr, which many don't have, are inside
  the program. The rest can't be: the connection to the screen is handed to the Vulkan driver,
  which has the system's xcb or Wayland; fontconfig reads the system's settings and cache; and
  HarfBuzz has to be made for the FreeType it's used with, and Ubuntu has no static one.
- **Nothing for screen readers on Linux.** `ui` has the code and leaves it switched off. **People
  notice:** Orca finds nothing in the window.

## Measuring

- **Satchel can't say which renderer drew the first frame**, or list the renderer's own steps: see
  `gaps/info.md`.

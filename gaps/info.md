# What Blood leaves out for Get Info, the logs and the Linux package, and what Satchel does instead

Nobody using Satchel notices any of these, unless it says so.

## The Linux package

- **Where the binary looks for its libraries.** `ui` links with the run path `/usr/local/lib`, and
  `blood build` has no option for another. `scripts/package-blood.sh` gives Blood a compiler of its own
  that swaps it for the folder the binary is in, and `../lib/satchel`. It stops if anything else got in.
- **The compiler's environment.** Blood clears it, so `CPATH` and `LIBRARY_PATH` don't reach Clang, and
  optional libraries then go missing at the link. The same script writes them into that compiler.
- **Old processors.** Blood builds for AVX2 unless `BLOOD_CPU` says otherwise. The script asks for any
  64-bit PC.
- **No Vulkan driver.** wgpu ends the program (`wgpuInstanceCreateSurface`: Validation Error, then
  abort) where it could say that no window can be drawn. **People notice:** on a machine without a
  Vulkan driver, not even a software one, Satchel doesn't start, and says why only in a terminal.
- **Libraries that must be there.** Wayland, xcb, xkbcommon, HarfBuzz, FreeType and fontconfig are
  linked, not looked for as it runs. **People notice:** without one of them, X11-only desktops
  included, Satchel doesn't start.
- **wgpu-native's licence** isn't in the archive it's downloaded as. It has to go into the package
  before one is published.

## The logs

- **No variables outside functions.** The main loop keeps the speed log (`satchel.timing.Timing`), and
  whoever logs is given the drag log (`satchel.draglog.Log`). AppKit's event monitor gets the time it
  started inside the block it's handed.
- **What the renderer did on the way to the first frame.** `ui` reports no marks, totals or notes.
  The main loop has to mark the steps it sees itself (`Timing.mark`); the rest of `launch-marks`, and
  the marks nobody makes on the `first-frame` line (`NaN`), are missing.

## The language

- **A callback used in a closure inside a loop** is given away the first time round, and the second is
  refused ("reading from an uninitialized or already-moved slot"). The walk has a function for each
  folder instead.

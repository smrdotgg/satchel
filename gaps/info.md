# What Blood leaves out for Get Info, the logs and the Linux package, and what Satchel does instead

Nobody using Satchel notices any of these, unless it says so.

## The Linux package

How it's built and what it needs is in `gaps/ship.md`.

- **No Vulkan driver.** wgpu ends the program (`wgpuInstanceCreateSurface`: Validation Error, then
  abort) where it could say that no window can be drawn. **People notice:** on a machine without a
  Vulkan driver, not even a software one, Satchel doesn't start, and says why only in a terminal.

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

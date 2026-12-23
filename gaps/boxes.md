# Gaps met by the cards, the panels and the thumbnails

- **256 pictures a window.** `ui` keeps at most 256 uploaded pictures in a window (`MAX_IMAGES`), and gives
  nothing for one more. A folder of photos with more cells than that on screen (Small icons in a window of
  about 2560 × 1440 points shows some 400) has the type's icon in the rest. Pictures go as their cells do.
- **A read can't be ended from outside.** A decode that nobody wants any more ends at its next look, which
  for a WebP is after the whole picture. A desk alone would start the next beside it, so each place for
  reads (`src/app/seat.blood`) waits for its last one to end. Moving on from a big WebP can take as long as
  that takes, as before.
- **Opening a web page.** `ui.desktop`'s `open_url` isn't there on Linux. A release's page opens with
  what opens files (`satchel.fs.open`), and only an address that starts with `https://github.com/`, plain
  ASCII all through.
- **No window without the keys.** `ui.Window.open` always takes the focus, so the bench (`SATCHEL_BENCH`)
  takes it from whatever the user is doing while it runs. Real keys are dropped then, as before.
- **What the speed log can't say.** The screen's rate (`refresh_hz=?`) and when the window came on screen and
  the GPU first drew (`uncloaked_at_ms`, `gpu_starting_at_ms`, `gpu_drew_at_ms`: `NaN`): `ui` tells none
  of them. `window_at_ms` comes before `init_at_ms` now: the window is made while the first folder is read.
- **A second thread in tests.** `fork` takes no work that reaches a system function that isn't marked
  shareable, so a test can't hold a real read partway and act on the window meanwhile. The tests of that use
  Satchel's own threads and hold at any timing, with one more that stops a read from inside it.

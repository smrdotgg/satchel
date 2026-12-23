# What `ui` leaves out of how Satchel looks, and what Satchel does instead

Everything here is worked around in `src/view/`; nothing in `pkg/` is touched.

## Drawing

- **Blending.** `ui` blends in linear light, where a little white over dark is much brighter than the
  look means it. Every see-through colour is laid over what's behind it first (`Look.flat`), so what's
  drawn is opaque and exact. Only the selection rectangle and shadows lie over several colours at
  once: they're right over the window's own colour and a little off over the rest.
- **Shadows** are black only. The light look's is nearly black, so nobody will notice.
- **Text on Linux at 1x** is drawn a pixel or two shorter, and lighter, than the look means it: `ui` fits
  letters to the pixel grid differently. Widths and baselines are the same.
- **Equal-width digits.** Font features work on macOS only, so a copy of Inter with equal-width digits
  is shipped (`assets/fonts/Inter-Tabular.ttf`, made by `scripts/tabular.py`).
- **Fonts are files.** `ui` loads a font from a path, so Inter lies beside the program instead of in
  it: `fonts/` next to it on Windows, `Resources/fonts` in the app on macOS, `share/satchel/fonts`
  on Linux. Without them text is in the system's font. Packaging has to copy `assets/fonts` there, and
  an update that replaces only the program won't bring them.
- **Weights.** The extension on a file's icon is semibold, not bold.
- **Two centred lines** of a name in the icon view, and text of several lines, are broken by Satchel,
  between words and by character widths. Scripts without spaces break anywhere.
- **Cutting text in the middle or at its start** is Satchel's. Characters beyond ASCII count as wide as
  the widest letter, so a name in another script may be cut a little earlier than it has to be.
- **The selection's colour in a text field** is `ui`'s own blue in both looks.

## Input

- **The pointer's shape** can be set for the window only, by whoever runs it. The parts don't say.
- **Tooltips.** `ui` has none. `tip` draws one; the wait before it shows is the window's to time.
- **Hovering over a row** is `ui`'s only for controls. A list tells where the pointer is, and the state
  keeps it and lights the row.
- **Modifiers with a click** don't come with it on Linux: see `gaps/host.md`.

## Assistive technology

`ui` knows these roles: group, list, list item, heading, text, button, switch, text field, dialog.

- **A list** is a list of items, not a list box of options. Rows say their place, how many there are
  and whether they're selected.
- **An item in a grid** is a group with its name: it can't say its place, and the grid's rows are read
  as list items around it.
- **Menus** are buttons with their shortcut as a value; a menu isn't called one. A tick is said.
- **Choices** ("List", "Icons") are buttons that are selected, not radio buttons. A checkbox is a button
  that's checked.
- **A column's heading** is a button named with its arrow ("Size ↑"). There's no column header or sort.
- **Alerts.** A question is a dialog, never an alert dialog, and nothing can be announced as it changes
  (what's copying, how many were found).
- **A box's name** (a list's, a dialog's, a panel's) is read as its value: `ui` names only controls.
- **An empty field** is called by its hint ("Text to find"), since `ui` shows a field's name in it. Once
  something is typed it has its own name.

## For whoever writes views

- A closure that captures locals, passed on by a function that draws, is refused by the borrow checker
  in many shapes. Parts are written flat (`open_…` and `end`), and a part whose body needs a look of
  its own hands it over by `move`.

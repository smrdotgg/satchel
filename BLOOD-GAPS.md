# What Blood leaves out

Satchel uses Blood 0.0.25 (`BLOOD_REV`) as it is: nothing in `pkg/` is changed and the compiler isn't
patched. Where the language, its standard library or its UI package `ui` lacks something, Satchel works
round it, and it's written down here with what people notice of it. Take an entry out when Blood has what it
asks for.

Tests run on Linux, macOS and Windows with every push. **Nobody has looked at a window of this version on
macOS or Windows**, and on Wayland only on a small compositor written for the purpose.

## What people notice

The rest of this file is for whoever works on Satchel. This is what anybody using it can run into.

**Everywhere**

- Screen readers are told less than before, and on Linux nothing at all
  ([Assistive technology](#assistive-technology)).
- A broken picture that crashes a decoder would close Satchel: a crash can't be caught
  ([The preview](#the-preview)).
- A window holds 256 pictures; past that, icons stand in ([The cards, the panels and the
  thumbnails](#the-cards-the-panels-and-the-thumbnails)).

**Linux**

- Satchel doesn't start without a Vulkan driver, or without one of the libraries `ui` links, X11-only
  desktops included ([Building and releasing](#building-and-releasing)).
- Letter shortcuts do nothing while a Cyrillic or Greek layout is on (macOS too), and Shift with a digit or a
  sign isn't found on layouts whose Shift differs from the US one ([Settings and keys](#settings-and-keys)).
- Ctrl+Q and F11 can't be given to another command (Windows too).
- Text looks lighter, a touchpad scrolls in steps on X11, and the pointer is always an arrow on Wayland
  ([Drawing and the pointer](#drawing-and-the-pointer)).
- On Wayland, files copied in Satchel reach other programs only through XWayland ([The system's side of a
  window](#the-systems-side-of-a-window)).

**macOS and Windows**

- The right-click menu is Satchel's own, not the system's, and Open With is a box, not a submenu
  ([The commands on files](#the-commands-on-files)).
- macOS: files cut in Satchel and pasted in Finder are copied.
- Windows: Satchel's windows don't redraw while files are dragged out of one, and an operation that's running
  when Windows shuts down isn't recorded as cut short.

## How Satchel looks

Everything here is worked around in `src/view/`; nothing in `pkg/` is touched.

### Drawing

- **Blending.** `ui` blends in linear light, where a little white over dark is much brighter than the
  look means it. Every see-through colour is laid over what's behind it first (`Look.flat`), so what's
  drawn is opaque and exact. Only the selection rectangle and shadows lie over several colours at
  once: they're right over the window's own colour and a little off over the rest.
- **Shadows** are black only. The light looks' are nearly black, so nobody will notice.
- **Text on Linux at 1x** is drawn a pixel or two shorter, and lighter, than the look means it: `ui` fits
  letters to the pixel grid differently. Widths and baselines are the same.
- **Equal-width digits.** Font features work on macOS only, so a copy of Inter with equal-width digits
  comes along (`src/view/fonts/Inter-Tabular.ttf`, made by `scripts/tabular.py`).
- **Fonts inside the program.** `ui` loads a font from a path or by an installed one's name only. See
  [Building and releasing](#building-and-releasing).
- **Weights.** The extension on a file's icon is semibold, not bold.
- **Two centred lines** of a name in the icon view, and text of several lines, are broken by Satchel,
  between words and by character widths. Scripts without spaces break anywhere.
- **Cutting text in the middle or at its start** is Satchel's. Characters beyond ASCII count as wide as
  the widest letter, so a name in another script may be cut a little earlier than it has to be.
- **The selection's colour in a text field** is `ui`'s own blue in every theme.

### Input

- **The pointer's shape** can be set for the window only, by whoever runs it. The parts don't say.
- **Tooltips.** `ui.kit` has one, with a look and timing of its own. Satchel doesn't use it: `tip` draws one in
  Satchel's look, and the wait before it shows is the window's to time.
- **Hovering over a row** is `ui`'s only for controls. A list tells where the pointer is, and the state
  keeps it and lights the row.
- **Modifiers with a click** don't come with it on Linux: see [The system's side of a window](#the-systems-side-of-a-window).

### For whoever writes views

- A closure that captures locals, passed on by a function that draws, is refused by the borrow checker
  in many shapes. Parts are written flat (`open_…` and `end`), and a part whose body needs a look of
  its own hands it over by `move`.

## Drawing and the pointer

What's marked *seen* changes something for whoever uses it; the rest is only a longer way round.

### Drawing

- **Text looks lighter than before on Linux** (*seen*). The same Inter at the same sizes and weights, but `ui`
  hands FreeType's coverage to the GPU as it comes, where the version before thickened small light text a
  little. It shows most in white on a colour: the extension on a file's icon. There's no setting for it.
- **Letters sit on whole pixels, lines too.** FreeType rounds a line's height up, so text in a box of its own
  height stands up to a pixel low. `Look.sit` and `Look.lift` work out by how much and move it back. A shape
  that ends between two pixels is blurred, so `Look.whole` puts every shape on whole ones.
- **Tooltips are Satchel's own** on every system. On macOS they were AppKit's.
- **A start waits for the graphics card.** `ui` sets it up on the window's own thread before the first frame, and
  can't be told to do it beside something else. It's most of what a start takes; Satchel's own part is about 8 ms.
- **Window buttons on macOS stay at AppKit's default place** and the window can't be moved by extra drag
  regions below the title bar (*seen*): `ui` opens macOS windows with a transparent full-size title bar
  (so the sidebar reserves `BAR_H` at its top for the traffic lights), but has no word for repositioning
  the buttons or marking custom drag regions.

### The pointer

- **Only the topmost thing that listens hears a press or the wheel,** even if it has no use for it. So a column's
  title passes the right button on to the header by itself (`on_down_over`), and so do the buttons over a list.
- **Moves and clicks carry no modifiers on Linux.** `src/host/` asks for them.
- **On X11 the wheel comes a notch at a time**, so a touchpad that scrolled smoothly before scrolls in steps
  (*seen*). A notch is five times as far as `ui` says, which is what it was before; on Wayland a finger's way is
  left as it is.
- **Nothing says that the pointer left the window** on X11, Wayland and Windows. `src/host/` hears it and passes
  it on.
- **No pointer shapes on Linux.** `ui` takes them and does nothing. On X11 Satchel sets them itself, from the server's
  own cursor font and not the desktop's theme (*seen*). On Wayland the pointer is always an arrow (*seen*); it
  needs `wp_cursor_shape_v1`.
- **A drag of rows on macOS becomes the system's as the pointer leaves the window**, not before: `ui` has the mouse
  until then.
- **A move redraws what it's over.** `ui` finds out what's under the pointer from a frame, so each move that changes
  it builds one.

### Keys, focus and windows

- **No call to give a field the keys, or to take them.** `ui` moves them only while it handles an event or by the
  order of its fields. `src/window.blood` steps an event of its own through it until the wanted field has them.
- **Nothing tells of the system's light and dark.** `src/host/tone.blood` listens for it.
- **No way to bring a window forward.** `src/host/raise.blood` does it: `_NET_ACTIVE_WINDOW`, `xdg_activation_v1`,
  `activateIgnoringOtherApps:`, `SetForegroundWindow`. On Wayland without a token from the app that asked, nothing
  is allowed to: the window stays where it is and nothing asks for attention.
- **The functions a view hands over can't use a service**, so nothing in them can read the clock or the disk. They
  only send a `Msg`, which is what a view should do anyway.

Not tried: a window on macOS or Windows, and Wayland beyond the small compositor written for it.

## The main loop and the windows

- **No public command for focus or scrolling.** `ui` moves the keys and scrolls only while it handles an
  event. `src/window.blood` steps events of its own for the keys, and the views place each list where the
  state says ([Drawing and the pointer](#drawing-and-the-pointer)). Nothing to notice.
- **A view can't tell how far its own scroll area is scrolled,** and a turn of the wheel doesn't build it again, so
  all of what scrolls has to be there. The sidebar's file tree can have thousands of rows: before each frame
  `src/window.blood` asks the scene (`Scene.scroll_of`), and past each ten rows or so has the view built with the
  ones near the screen (`follow_sidebar` in `src/view/sidebar.blood`). Nothing to notice.
- **No key hook for a window.** `ui` gives keys to whatever has them and drops the rest. `src/window.blood`
  turns the raw event into a key itself (`Window.event_input`) and asks Satchel first while no field has the
  keys. Nothing to notice.
- **No place for a new window.** `Window.open` takes a size only: where a window opens "beside" the one it
  came from is up to the system.
- **No way to bring a window forward.** `src/host/raise.blood` does it on each system ([Drawing and the pointer](#drawing-and-the-pointer)).

## The system's side of a window

Everything here is worked around in `src/host/`; nothing in `pkg/` is touched.

### Linux on X11

- **Buttons.** `ui` reports the left button and the vertical wheel, and drops the rest. Satchel grabs
  the others on each window over a connection of its own and hands right, middle and the
  horizontal wheel back to `ui`; Back and Forward it takes itself. Nothing to notice.
- **Modifiers on clicks.** `ui`'s clicks and moves carry none on Linux. `Host.mods()` asks the server
  at each click.
- **Drops.** `ui` drops every message but the close button's, so no drag can land on its windows.
  They name a window of Satchel's to send to (`XdndProxy`), which every toolkit honours. A program
  that doesn't know that part of the protocol can't drop on Satchel.
- **Drags out.** `ui` has none. Satchel runs the protocol itself, driven by what `ui` hears of the
  pointer. There's no picture of the files under the pointer, only the pointer's own shape.
- **Clipboard.** `ui` holds text only, and blocks for up to 100 ms on whoever owns the clipboard
  when a text field is pasted into. Satchel holds files and text itself and serves them from a thread, so
  that a field in Satchel can paste what Satchel copied.

### Linux on Wayland (tested on a small compositor written for it, never on GNOME, KDE or sway)

- **The connection.** `ui` keeps its display to itself. Every listener it adds goes through
  `wl_proxy_add_listener`, so Satchel's binary has a function of that name that passes each call on and
  learns `ui`'s seat and data device from it (`src/host/wl.blood`). The graphics driver's calls come by
  there too and are left alone. If `ui` ever adds its listeners another way, these features go quiet
  and nothing else changes.
- **Buttons, sideways wheel, modifiers.** From a pointer and a keyboard of Satchel's own on `ui`'s seat.
  Nothing to notice.
- **Held keys.** `ui` repeats them only from a wait with a timeout, and Satchel's has none. While a key is
  held the wait ends in time for its next repeat; otherwise it never does.
- **Drops.** `ui` turns every drag away; Satchel's answer comes right after and stands. `ui`'s data device
  is of a version that knows only copies, so the pointer shows a copy whatever Shift says, and the
  program the files come from hears of a copy. What Satchel does with them is its own choice.
- **Drags out.** Copy and move both work. There's no picture of the files under the pointer.
- **Pointer position after zoom.** After zooming in or out while the pointer stays still, `ui`'s
  cached pointer coordinates (`wayland_linux.c`) update on the next pointer motion.
- **Files on the clipboard** still go through X11, so through XWayland. Desktops pass them on to
  Wayland programs only at times (KDE only while an X11 window is active, as far as we know), and with
  no XWayland they stay inside Satchel. The parts for doing it properly are here (a source, and reading
  an offer), but a text field in Satchel couldn't paste what Satchel copied: `ui` waits for the answer on
  the thread that has to give it.

### macOS (tests only: nobody has used a window there)

- **Buttons, drops, drags out.** `ui` handles left, right and middle clicks itself, and drops
  mouse Back and Forward (`buttonNumber` 3 and 4). Satchel installs an AppKit local event monitor
  (`NSEvent addLocalMonitorForEventsMatchingMask:handler:`) for Back and Forward
  (`src/host/mac.blood`), and adds drop methods to `ui`'s window delegate class at run time
  (`src/host/mac_taught.blood`). If `ui` grows one of those delegate methods itself, `ui`'s wins.
- **A drag of Satchel's own over its own windows.** AppKit may hold on to the loop until the button
  comes up. If it does, the drop still arrives, but the row under the pointer isn't lit on the way
  and `Host.hover`'s answer isn't asked for. A real Mac has to say.
- **A quick flick.** The release can come before AppKit's drag has the mouse, which then waits for
  another and eats the keyboard until Esc. Satchel posts the release again when the button is up at
  the start of a drag, or when the window hears it during one.
- **Cut.** The Mac's pasteboard has no word for it. Satchel adds one of its own, so a cut in Satchel
  pasted in Finder copies.
- **Large pasteboards** are read where the paste happens, on the main thread.

### Windows (tests only: nobody has used a window there)

- **Buttons.** `ui`'s window procedure handles the left button and the wheels only. Satchel takes the
  others out of the thread's messages on their way to it (`WH_GETMESSAGE`).
- **The window's handle.** `ui` doesn't give it out. Satchel looks for `ui`'s window class among its own
  process's windows, so a change of that name in `ui` turns all of this off.
- **Drops.** The window takes them from just after its first frame, since the first one loads half
  the shell.
- **A drag of Satchel's own.** Windows runs it inside one call, and `ui` draws only from the loop, which
  waits for that call. Until the button comes up Satchel's windows don't redraw: the row under the
  pointer isn't lit, a copy that's running shows no progress, and `Host.hover`'s answer isn't asked
  for. The drop itself arrives.
- **Clipboard.** Read and written on the main thread. If another program has it open, Satchel tries for
  up to 50 ms.
- **Calls through an address.** Blood lets only a root (`main`, a test, a C function) provide a
  service with an `@indirect` call, and leaves a C function out of the program unless its address is
  taken. COM is nothing but such calls, so each is a C function of Satchel's own
  (`src/host/win_com.blood`). Nothing to notice.
- **Logging off or shutting down.** `ui` doesn't answer `WM_QUERYENDSESSION`, so Windows ends Satchel
  without its quit: an operation that's running isn't recorded as cut short. Satchel can't mend it
  from the side, since the quit runs in the loop and Windows waits inside a call.

### Signals (Linux and macOS)

- **What a handler can reach.** Blood has no variables outside functions, so a signal handler can't
  look up the pipe it writes to. (Wayland's listeners have the same trouble, and use 251.) Satchel puts the pipe's end at descriptor 250, if that's free when
  it starts; if it isn't, it says so and the signals keep their default action. Nothing to notice.
- **`std.sys.Signals`** wasn't used: it blocks the signals on one thread only, and the others would
  still end the program.

## The commands on files

- **No menus of the system's.** `ui` has no context menu and no menu bar (Satchel had no menu bar before
  either). The right-click menu, which was the system's on macOS and Windows, is Satchel's own card in the
  window on every platform (`src/menu.blood`, `src/app/menus.blood`), as it was on Linux: same items, same
  order, same words, same keys. What people notice on macOS and Windows:
  - It doesn't look like the system's menus, and can't reach past the window's edge.
  - It's one level deep. "Open With" was a submenu of the apps on macOS and Windows; now it's one row, "Open
    With…", which opens the box that lists them (on Windows, the system's own dialog).
  - What a screen reader loses is in [Assistive technology](#assistive-technology).
- **A dialog left open while the item is renamed** can only come about in a listing of more than 50,000 items
  now: each pane has a listing of its own, which takes a rename at once. The identity taken when the dialog
  opened is what keeps the wrong item from being deleted, and says so.
- **No stand-in for a disk that stalls halfway through a file.** What quitting does to such a copy is tested
  with a desk that never answers (`src/app/job_tests.blood`) and, in the worker, with steps told and refused
  (`src/leftovers_tests.blood`). Nothing to notice.
- **A field that `ui` keeps itself (`View.field`) loses its place.** After a key, `ui` builds the window once
  more before Satchel can act on what the field said. The field gets its old text back and then the new one, and
  each time its cursor goes to the end and its undo history is dropped: a second letter typed in the middle of the
  text would land at its end, and Ctrl+Z would do nothing. So the state keeps every field itself, as a
  `ui.TextField` (`field` in `src/view/fields.blood`). A name being renamed can then also open with the part before
  its extension selected, which `View.field` can't do. Nor does `ui` measure a field's letters by itself: it would
  draw the cursor as if all were as wide, through the letters, and put it there on a click. `measure_fields` does
  it before each frame, for the fields that are open and whose text changed. Nothing to notice.

## The cards, the panels and the thumbnails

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
- **A field forgets what's typed fast.** `ui` works out a field's new text from what it built last, and what its
  messages do can only be done after it has routed the key (its handler takes nothing that reaches the
  system). Two letters in one batch gave the second on the old text, and one was lost. The window is built again
  between them (`Win.catch_up`), which costs a build for each letter that comes before the last was drawn.
- **What's painted after a child is dropped, saying nothing.** `paint_text` and `paint_rect` give `false` for a
  part that holds another one already. A cell's picture, and the words a reader finds on Windows, come last in it.

## Assistive technology

**No screen reader has been run against this version, on any platform.** What follows was found by reading
`ui`'s adapters (`mac/a11y_mac.m`, `win/uia_win.c`, `linux/a11y_linux.c`) and checking the tree `ui` hands
them in tests on all three (`src/a11y_*tests.blood`). The version in Rust had not been tried with a screen reader either, but AccessKit, which it goes through, is made for
VoiceOver, Narrator, NVDA, JAWS and Orca.

In short: **on Linux a blind user can't use this version at all. On Windows they can probably get around,
through workarounds nobody has tried. On a Mac most of it is there, with poorer names for what things are.**

### Linux: everything

`ui` tells Orca nothing. Its adapter is switched off, and by its own comment isn't finished: it registers no
objects on the accessibility bus, so switching it on wouldn't help. No name, no role, no focus, no typed
letter and no announcement is heard, and nothing can be pressed or read by assistive technology (Orca,
Accerciser, switch and voice control that go through AT-SPI). The Rust version had all of it.

There is no workaround inside Satchel short of writing an AT-SPI service of its own. The keyboard works
throughout, which helps those who can see the window and not those who can't.

### Windows: most of the window has no name

- **Files, folders, places, lists, dialogs and panels have an empty Name.** `ui` gives UI Automation a Name for
  buttons, text and fields only. A list's, a dialog's or a panel's goes in HelpText, which readers say late or
  only when asked. **A list item's goes nowhere at all.** Satchel's workaround: each row, icon and drive
  carries its words a second time as see-through text, for a reader to find inside it. Narrator and NVDA may
  still say just "list item" as the keys move, and the words only when the reader's own cursor goes in.
- **Selected is never told**, nor expanded: `ui` offers neither SelectionItem nor ExpandCollapse. The
  workaround is the word "selected" in the row's words. A reader's commands for what's selected find nothing.
- **Text fields can't be read by letter or word.** There's no Text pattern, so the caret, the selection and
  what an arrow key passed over aren't told. A field has its name and its whole value. It always calls itself
  read-only, so a reader may say a field can't be typed in when it can.
- **Nothing scrolls for a reader**: there's no Scroll or ScrollItem pattern. Rows off the screen don't exist to it.
- **A heading is plain text.** Going from heading to heading doesn't work.
- **A dialog is a window** by its control type, and isn't marked as a dialog or as modal. What's behind it is
  taken out of the tree, so a reader can't stray there.
- **The right-click menu** was the system's. It's drawn in the window now, as buttons (see below).

### macOS

- **Pressing a file with VoiceOver (VO-Space) does nothing.** `ui` answers that every element can be pressed,
  and drops the press on those that aren't controls: every file, folder and icon in a list or a grid, and every
  drive's card. Before, they offered no press, and VoiceOver then clicks instead, which selects the item (as far as
  we know; it wasn't tried). The arrow keys and Enter work, and so does pressing buttons and places.
- **Fields can't be filled or edited by assistive technology** (Voice Control's "replace", dictation into a field
  through accessibility): the value and the selection are told and can't be set.
- **Scrolling from VoiceOver isn't there**, and neither is its "show menu" (VO-Shift-M): right-click menus open from
  the pointer only, and what's in them is in the palette (⌘K).
- **A list item's role is told as its place**: "3 of 120" stands where "option" or "row" would. The list is a list of
  rows, not a list box.
- **A heading** is static text described as "heading". VoiceOver's rotor and VO-Command-H don't find it.
- **The right-click menu** was the system's. It's drawn in the window now, as buttons (see below).

### Lost on macOS and Windows alike

What `ui` has no word for, and what Satchel says in its place:

| Before | Now |
| --- | --- |
| A file is an option in a list box | A list item in a list. An icon or a tile is a group inside its row's list item: `ui` counts the rows ("1 of 4"), so the icon's own place is among its words |
| The list names its active row (active descendant) while the focus stays on it | Satchel announces each item the keys go to. The reader's own cursor doesn't follow, so "read this again" reads something else |
| Tab goes to the list | The list isn't on Tab's way: `ui` focuses only buttons and fields. The keys act on it whenever no field has them |
| The palette, Jump and path completion name the highlighted row from their field | The row is announced as the highlight moves; its own element is never focused |
| A question is an alert dialog, described by its text | A dialog. Its title and text are announced at once as it opens; after that the text has to be looked for |
| The status bar and each card's result are live regions | Announced by Satchel when they change. A reader's list of live regions is empty |
| Menu, with menu items and their shortcuts | A group of buttons, the shortcut read as the button's value. Opening it announces "Actions, menu". A menu isn't left or gone through with a reader's menu commands |
| Radio buttons in a group (Batch Rename's case, the settings' choices) | Buttons, the chosen one "selected". Which group they belong to isn't told |
| Checkbox, checked or not | A button. When it isn't checked nothing says that it could be |
| Tab list and tabs | Buttons, the shown one "selected". "Tab 2 of 3" isn't said |
| Column header with its sort | A button with its arrow in its name ("Size ↑") and "sorted, ascending" as its value. A cell doesn't know its column |
| Column edge: a splitter with its width as a value | A button with its width as text. Pressing it does nothing; only the pointer moves it (before, the keyboard couldn't move it either) |
| Breadcrumbs are links in a toolbar | Buttons in a group |
| Preview and Get Info are complementary regions, a text file a document, a picture an image | Groups. The text is under a button named "Contents", so that Tab reaches it. A picture has its file's name as text |
| Places in navigation | A group named "Places" |
| A setting's explanation is its description | Text beside it, not tied to it |
| Shortcuts are a property of the command | Part of the value that's read |

Also:

- **A list's, a dialog's or a panel's name is its value**, as `ui` gives names to controls only. A reader says "group"
  or "list" first and the name after it, and lists of landmarks or windows may show none.
- **An empty field goes by its hint** ("Text to find"), not by its name, until something is typed.
- **Text of several lines is read a line at a time**, each a separate element: a question's text, an error, the
  release notes. The lines are Satchel's own, broken by the card's width.
- **A command that can't run now** is dimmed and says "can't run now". Readers that skip dimmed elements skip it.
- **"…" in the path bar and the chips over the list** have no tooltip a reader can ask for.
- **Get Info's total** is announced once, when it's counted. Before, as it changed.
- **Progress of a copy** isn't announced. It wasn't before.
- **Increased contrast and larger text** are ignored, as before. `ui` doesn't tell of them.
- **The tree is built for everyone.** `ui` builds it with every frame that changed something, reader or not, and so
  Satchel words every row on screen each time. The Rust version built nothing until a reader asked. The test
  that said so, `nothing_is_built_until_a_client_asks`, can't be ported. What it costs hasn't been measured.

What's kept: every button, field, row, icon, place, tab and dialog has words; nothing behind a dialog is in the
tree; the focus goes into a card and comes back; the buttons of a question, a menu's rows, the apps of Open With
and the settings are focused in turn as the arrows move; every command is in the palette.

What would mend the most, all of it in `ui`: names for groups, lists and list items on Windows; SelectionItem; the
Linux adapter; active descendant; presses on list items; roles for option, menu item, radio, checkbox and tab.

### `ui`'s input

- **A left press reaches only the topmost control under the pointer**, whether that control listens or not. So a row
  that's a button hears the press itself, and what it's in hears none. Nothing to notice.
- **The wheel and the other buttons reach only the nearest thing that listens for anything**, and are lost if that has
  no use for them. Rows on cards pass the wheel on by hand, and column titles the right button. Nothing to notice.
- **What's under the pointer is what the last frame drew.** If the wheel turns past everything that was on screen
  (seven or eight rows of a card) before the next frame, the rest of that turn is lost. It takes a very fast wheel.
- **`View.describe`** is about the last thing declared inside, not about what's just been closed. Nothing to notice.

## Settings and keys

Nobody using Satchel notices any of these, unless it says so.

### Keys (`ui.KeyIn`, `ui.Mods`)

- **The key's own character and its place.** `ui` reports one character for a key: on Linux the one
  Shift makes, on macOS and Windows, with a modifier held, the one without. It says neither which of
  them it is nor where the key sits. `Chord.matches_on` knows each system's way and turns a shifted
  character back by the US layout. **People notice:**
  - On a Cyrillic or Greek layout, Ctrl+C and every other letter shortcut does nothing on Linux and
    macOS until they switch to a Latin one. Satchel doesn't guess: a table from Russian letters to US
    keys would fix that one layout, and is the owner's to choose.
  - On a layout whose Shift differs from the US one, a shortcut on Shift and a digit or a sign isn't
    found on Linux: Ctrl+Shift+7 on a German keyboard arrives as `/`.
- **Keys never reported.** Insert, Menu, Print Screen, Scroll Lock, Pause and F13 to F24. The settings
  file still takes them, so a file that has them stays as it is, but pressing them does nothing.
- **Keys `ui` keeps.** Ctrl+Q and F11 on Linux and Windows never reach Satchel, so they can't be bound
  to anything else there.
- **Alt and a letter on Windows** seems not to arrive as a shortcut. Read from `ui`'s source, not
  tried.

### The standard library

- **Settings with comments.** `std.json` drops comments and places. `satchel.json` keeps both, says
  what's wrong with a line, and changes one value where it stands.
- **TOML.** There's no reader. `satchel.toml` reads all of TOML 1.1, for `columns.toml` and the older
  `config.toml`.
- **White space.** `str.trim` knows ASCII's only. `satchel.words.trim` knows Unicode's.
- **The environment** can only be read on the main thread. `config.Dirs.read()` takes what's needed
  once, there, and everything else is given it.

### The language

- **Enums and numbers.** An enum has no number, so a command's row in the table is found by a `match`
  that names all of them (`src/commands/table.blood`).

## The preview

Satchel shows the same formats as before (PNG, JPEG, GIF, BMP, WebP, and what the OS makes a
thumbnail of), at the same limits. Nobody using it notices any of these, unless it says so.

### `image`

- **No way to stop.** Its decoders take a whole file and give a whole picture. The preview has to
  stop within a few rows and never hold more than it must, so PNG, JPEG, GIF and BMP have decoders
  of Satchel's own (`src/preview/`), which take the file 64 KB at a time and shrink it as rows come.
- **WebP** uses `image`'s, one call that can't be stopped: held to 4 megapixels, as before (NORTHSTAR's
  Exceptions log). It wants the file in memory, so Satchel hands it only the parts that hold the
  picture, once their sizes are checked. No encoder either: the tests carry small WebP files.
- **Large JPEGs decoded small.** `image`'s reduced sizes differ from other viewers' by up to 107 of
  255 for some blocks. Satchel's own are within 1 of what it showed before.

### The standard library

- **No inflating a bit at a time.** `std.compress` takes all the data and gives all of it back, which for
  a PNG is the whole picture. `src/preview/inflate.blood` does it a row at a time.
- **Links and folders by name.** `std.sys.Fs.list` and `read_link` take text, and a name needn't be
  text. The preview uses `satchel.fs` and `satchel.dirfd`.

### The language

- **A crash can't be caught.** An index out of range or an overflow ends the program, so there's no
  "Couldn't preview it: reading it failed unexpectedly" any more: a decoder with a bug would close
  Satchel. The decoders check every number a file gives before using it, and have been run over
  millions of broken files. (`image`'s WebP decoder too.)
- **Closures called after a lock.** A function that takes a closure and calls it after a block on a
  `Mutex` is refused by the compiler ("reading from an already-moved slot"), so `thumb.wait` leaves
  cancelling to its caller.
- **An unsafe service can't be shared.** Whatever needs `std.Unsafe` can't stand behind a service that
  threads share, so the tests' stand-in for the OS's thumbnailer is asked before it, not put in its place.
- **Calls through an address** (the Windows shell's object) are only allowed in a function that is a
  root of its own, called by its C name (`shell_image`).

### macOS and Windows (tests only)

- **Quick Look's answer** comes through an Objective-C block put together by hand (`thumb/mac.blood`).
- **The Windows shell** is started and ended on the thread for each thumbnail; it was once for the
  preview's thread, which isn't one thread any more.

## Get Info and the logs

Nobody using Satchel notices any of these, unless it says so.

### The Linux package

How it's built and what it needs is in [Building and releasing](#building-and-releasing).

- **No Vulkan driver.** wgpu ends the program (`wgpuInstanceCreateSurface`: Validation Error, then
  abort) where it could say that no window can be drawn. **People notice:** on a machine without a
  Vulkan driver, not even a software one, Satchel doesn't start, and says why only in a terminal.

### The logs

- **No variables outside functions.** The main loop keeps the speed log (`satchel.timing.Timing`), and
  whoever logs is given the drag log (`satchel.draglog.Log`). AppKit's event monitor gets the time it
  started inside the block it's handed.
- **What the renderer did on the way to the first frame.** `ui` reports no marks, totals or notes.
  The main loop has to mark the steps it sees itself (`Timing.mark`); the rest of `launch-marks`, and
  the marks nobody makes on the `first-frame` line (`NaN`), are missing.

### The language

- **A callback used in a closure inside a loop** is given away the first time round, and the second is
  refused ("reading from an uninitialized or already-moved slot"). The walk has a function for each
  folder instead.

## Folders

- **No plain value can be shared for reading.** A listing can't be held by a folder on screen, a second pane
  and a worker at once, as an `Arc` would let it. The folder owns its listing. A reload that keeps the
  selection copies the selected names and identities for its worker: everything selected in a folder of
  100,000 takes 9 to 25 ms, once, when the reload is asked for. A split copies up to 20,000 entries, and
  reads a bigger folder again. Users notice at most a frame or two late with a very big selection, and a
  moment before the second pane of a very big folder fills.
- **Going through a vector of structs costs a few cache misses each.** Filtering 100,000 entries took 7 to
  15 ms and sorting them 90 to 2,000 ms. The reading worker now also builds `src/folder/index.blood`: names,
  sizes and flags side by side, and the order by name. It takes about 25 ms more on the worker for 100,000
  entries, and some 50 bytes an entry with the names. Users notice nothing.
- **Freeing a big listing takes longer than a frame**, a string at a time. It's sent to a worker
  (`Ask.Gone`). Users notice nothing.
- **A function can't give out a view of a struct from an `Option` once that struct is big.** The checker says
  `view_escapes` for the same code that passes with one field less. `Index` keeps its parts in a list of one.
- **What's in an `Option` can't be changed in place.** It's taken out, changed and put back everywhere
  (`std.mem.take`). Users notice nothing.

## Search

Nothing in `pkg/` is touched.

- **Jobs for a thread hold no linear values.** A walk's queue, stop flag and gate are linear, and
  such a value can only be made in its own namespace, so `Work` can't carry one. The desk keeps the walks
  (`Desk.walks`), and a job carries its walk's number (`src/search/walk.blood`). Nothing to notice.
- **No thread priority.** `std` can't lower a thread below another. Satchel asks each system itself
  (`satchel.host.background`). Linux lets nobody but root raise a thread again, so the desk has a second set
  of threads for what runs below the window (`src/desk.blood`). Nothing to notice.
- **No test for a capital letter.** `std.text` gives a letter's lower case and not whether it's a capital.
  Smart case takes a letter whose lower case is another one for a capital, but for the few titlecase
  digraphs. A capital with no lower case of its own (the mathematical alphabets, `𝐀`) doesn't make a word
  case-sensitive.
- **Closures can't be kept.** A walk can't be handed something to call at each item, as a test would to stop
  it in the middle of a folder; the walk's own function takes one for as long as it runs. Nothing to
  notice.

## Volumes, free space and the sidebar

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

## Open With, the folder default and incoming folders

Everything here is worked around in `src/openwith/`, `src/handler/`, `src/incoming/` and
`src/host/listen.blood`; nothing in `pkg/` is touched.

- **No D-Bus client** (anomalyco/blood#170). Satchel has its own, just large enough to serve
  `org.freedesktop.FileManager1` and ask the bus three things (`incoming/dbus.blood`,
  `incoming/linux.blood`). It reaches a bus through a Unix socket only (`unix:path=`,
  `unix:abstract=`), which is what desktops use. On a session bus reached another way (TCP, a program
  to run), "Show in folder" opens a new Satchel instead of a tab in the running one.
- **No threads that wait outside the task pool.** The pool wakes on a timer and has to be joined.
  `host/listen.blood` starts plain threads for the bus, the pipe, a program that hasn't ended yet and
  Windows' Open With dialog. Nothing to notice.
- **Starting programs takes text only**, and waits for them by polling. Satchel calls `posix_spawnp`
  itself, so a file's name reaches the app byte for byte, and a thread that sleeps waits for the end.
  Nothing to notice.
- **Folders are listed by a text path only.** An applications folder whose own path isn't UTF-8 and
  has no `mimeinfo.cache` can't be looked through, so its apps are missing from Open With.
- **A trait can't use system services.** The registry and Launch Services are services with a real
  layer each, and the tests put in made-up ones. Nothing to notice.
- **No address of text to keep in a C struct.** Windows' Open With dialog takes one, so the path is
  copied with `StrDupW`. Nothing to notice.
- **`ui` doesn't pass on "open documents" events.** Satchel installs its own Apple event handler from a
  class it makes as it starts (`incoming/mac.blood`). Nothing to notice.
- **`std.sys.Fs` errors have the words but not the number.** Some messages lack the "(os error 13)"
  at their end.

## Files

Nobody using Satchel notices any of these, unless it says so.

### The standard library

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

### The language

- **Closures that fail.** A closure's type can't say which error it fails with, so `persist.locked`
  takes one that returns a `Result`.
- **System calls in closures.** A call that only some systems have, inside a closure, is compiled for
  every system, whatever check stands around the closure. Each "try again after a signal" loop is
  written out where its call is (`fs.retry`).
- **Two closures, one value.** Two closures given to one call can't both change the same value.
  `noclobber.copy_file` tells everything through one (`Copying`).
- **No values that live as long as the program.** Temporary names are random instead of counted, and
  the list of writers to wait for at exit belongs to the window's side.

### Testing

- `blood test` runs tests that touch nothing outside in an empty environment, where the graphics
  library isn't found on a machine that has it in a folder of its own. `BLOOD_TEST_VM=1` runs them
  without it.

## File operations

Everything here is worked around in `src/ops/` and `src/leftovers.blood`; nothing in `pkg/` is touched.

- **A foreign address can only be called where it was provided.** A Windows shortcut is written by
  objects of the shell, called through a table of addresses, so each call is a function of its own
  with a C name (`ops/lnk.blood`). Nothing to notice.
- **A stored function can't use the system or fail.** The Rust worker was given the trash as a function,
  and tests theirs. An operation is told which one instead (`Bin`), and tests step in through the
  callback that hears how far it is (`Told`). Nothing to notice.
- **What a closure captured can't be moved afterwards**, and `blood check src` doesn't say so: only
  checking that one file, or its tests, does. Those values are copied. Nothing to notice.
- **No stand-in for a disk that stalls.** Copying from a pipe, how the tests made a copy wait halfway, is
  refused now ("not a file or folder"), which it wasn't before: copying a pipe used to wait for ever.

## Archives and the Jump history

Nobody using Satchel notices any of these, unless it says so.

### Compression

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

### Files

- **Shortening an open file.** `satchel.fs.File` has no call for it, and `std.sys.Fs.truncate` takes
  the standard library's handle. `satchel.archive.cut` makes the system's call. It belongs in
  `fs/file.blood`.

### The language

- **Changing a value inside an `Option` or an enum.** A pattern gives a copy, never the value in its
  place. Jump's history takes the aggregate out, changes it and puts it back.
- **Closures can't be kept in a variable**, so a test's small helpers are functions.

## The Trash

### No shared value without a hand-kept count

- **Missing:** a read-only value several others can point at (`Shared` must be released by hand, so it
  can't sit in a plain list that's cloned and dropped).
- **What Satchel does:** each item counted for Empty Trash carries its own copy of what its trash was
  (`satchel.trash.Pin`: the paths and the folders' identities).
- **What users notice:** nothing. A Trash with many thousands of items at its top level takes more
  memory while Empty Trash's dialog is open.

### Calls through a COM object's table only from a root

- **Missing:** `@indirect` calls from an ordinary function, which would let `IFileOperation` be called
  where it's used.
- **What Satchel does:** the whole delete (flags, item, perform) is one C function of its own,
  `satchel_bin_recycle`, called by its C name; its address is named so that it stays in the program.
- **What users notice:** nothing.

### Nothing tells a test build apart

- **Missing:** a way to compile something only for tests, or never for them, so that the user's own
  Trash can't be reached from a test at all.
- **What Satchel does:** whoever counts says which trashes (`satchel.trash.Trashes`, `System` or `Only`),
  with no default, and an operation run with the tests' trash (`satchel.ops.Bin.Beside`) never looks for
  the system's. A test must not say `System`.
- **What users notice:** nothing.

## Compress, Extract and updates

### Updates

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

### Compress and Extract

- **A callback can't be stored in a struct**, so what hears of each item made is handed to every call
  of `satchel.archive.out.Out`. Nothing to notice.
- **How packed data is read and written a piece at a time** is in [Archives and the Jump history](#archives-and-the-jump-history).

### Not tried

- A whole update of an installed Satchel, on any system. Its parts have tests that run on all three.
- A file over 4 GB through Compress and Extract, and how fast either is.

## Rules on names and clicks

- **No full Unicode case mapping in `std.text`.** It maps one character to one, so `ß`, `İ`, `ŉ` and a
  final sigma come out wrong. `src/casing.blood` has the full mapping, tables included (Unicode 17).
  Everything that compares names must use it. Users notice nothing.
- **`pkg/regex` has no limit on how big a pattern compiles, and no way to ask.** `src/rename/regex.blood`
  reads the pattern first, counts its size and gives the messages. About 600 lines that a size limit and
  typed errors in the package would replace.
- **`pkg/regex` takes time with the square of a row of `a*`.** `pike_add_thread` follows a repeat head's
  exit even when it has been there for this character. `(?:(?:a*)+){510}` took 650 ms on a 255-character
  name. Patterns are held to 256 such repeats (about 40 ms). Users notice only that a pattern with more
  is "too big".
- **`pkg/regex` refuses a repeat right after flags (`a(?i)+`) and groups more than 32 deep.** The rename
  dialog shows its message.
- **`ui` counts clicks with a fixed 400 ms, for each target.** The system's double-click time isn't
  offered. `src/click.blood` asks macOS itself, and uses half a second on Windows and Linux. Views should use `Clicks.second_click`, not
  `ui`'s count.
- **An iterator can't borrow what it walks and be stepped by hand.** `Marked` has `next(after)` and
  `each` instead of an iterator.
- **`blood test` clears the environment for tests without effects**, `LD_LIBRARY_PATH` too, so they can't
  find `libwgpu_native.so` once the package links `ui`. Worked round outside the tree with a linker
  wrapper that adds an rpath.

## Building and releasing

Nobody using Satchel notices any of these, unless it says so.

### Building

- **No say in the link.** `ui` names its libraries and the run path `/usr/local/lib`, and `blood build`
  has no option for static ones, other objects, a Windows `.res` file, `/SUBSYSTEM:WINDOWS`, or
  another run path. On Linux `scripts/package.sh` gives Blood a compiler wrapper that adjusts the
  link; on Windows it exports LLVM IR natively with Blood and links via `scripts/windows-exe.sh`
  (adding the package system libs, resource file, windowed subsystem, and Clang's `compiler-rt`
  builtins for pre-2013 CPUs). Blood also clears the environment, so what Clang needs from it is
  written into that compiler.
- **Newer glibc's names.** Blood's runtime, compiled on Ubuntu 24.04, asks for versions of three
  functions that 22.04 doesn't have. `packaging/linux/older-glibc.c` answers to them.
- **Processors.** Blood builds for AVX2, so for PCs from 2013 on. `BLOOD_CPU` asks for any 64-bit
  one (`x86-64` on x86_64, `generic` on arm64).
- **macOS 14.4.** Blood 0.0.25's runtime requires macOS 14.4 (`os_sync_wait_on_address`) and its own
  default is 15. `MACOSX_DEPLOYMENT_TARGET=14.4` pins the deployment floor to 14.4, and CI has Clang
  refuse anything newer in the parts written in C and Objective-C. **Not tried** on a Mac older than CI's.

### What `ui` asks for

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

### Measuring

- **Satchel can't say which renderer drew the first frame**, or list the renderer's own steps: see
  [Get Info and the logs](#get-info-and-the-logs).

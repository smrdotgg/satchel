# What people who use a screen reader lose, and what else the cards and panels met

**No screen reader has been run against this version, on any platform.** What follows was found by reading
`ui`'s adapters (`mac/a11y_mac.m`, `win/uia_win.c`, `linux/a11y_linux.c`) and checking the tree `ui` hands
them in tests on Linux (`src/a11y_*tests.blood`). Nothing here has run on a Mac or on Windows. The version
in Rust had not been tried with a screen reader either, but AccessKit, which it goes through, is made for
VoiceOver, Narrator, NVDA, JAWS and Orca.

In short: **on Linux a blind user can't use this version at all. On Windows they can probably get around,
through workarounds nobody has tried. On a Mac most of it is there, with poorer names for what things are.**

## Linux: everything

`ui` tells Orca nothing. Its adapter is switched off, and by its own comment isn't finished: it registers no
objects on the accessibility bus, so switching it on wouldn't help. No name, no role, no focus, no typed
letter and no announcement is heard, and nothing can be pressed or read by assistive technology (Orca,
Accerciser, switch and voice control that go through AT-SPI). The Rust version had all of it.

There is no workaround inside Satchel short of writing an AT-SPI service of its own. The keyboard works
throughout, which helps those who can see the window and not those who can't.

## Windows: most of the window has no name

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

## macOS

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

## Lost on macOS and Windows alike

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

`gaps/look.md` says nothing can be announced. On macOS and Windows it can (`Window.a11y_announce`), and
`src/view/heard.blood` does. The README's Accessibility section describes the Rust version and isn't true of this one.

## `ui`'s input

- **A left press reaches only the topmost control under the pointer**, whether that control listens or not. So a row
  that's a button hears the press itself, and what it's in hears none. Nothing to notice.
- **The wheel and the other buttons reach only the nearest thing that listens for anything**, and are lost if that has
  no use for them. Rows on cards pass the wheel on by hand, and column titles the right button. Nothing to notice.
- **What's under the pointer is what the last frame drew.** If the wheel turns past everything that was on screen
  (seven or eight rows of a card) before the next frame, the rest of that turn is lost. It takes a very fast wheel.
- **`View.describe`** is about the last thing declared inside, not about what's just been closed. Nothing to notice.

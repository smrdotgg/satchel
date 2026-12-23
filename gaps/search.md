# What search needed that Blood leaves out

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

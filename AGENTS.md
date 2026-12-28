# Agent guidelines for Satchel

**Read [`NORTHSTAR.md`](NORTHSTAR.md) before any change.** It decides every trade-off. If a change
conflicts with it, don't make the change. Raise the conflict with the owner instead.

Before adding anything that caches, animates, polls, or runs in the background, check the hard
rules in `NORTHSTAR.md`. Breaking one needs an entry in its Exceptions log with the owner's
explicit, dated sign-off. Never add an exception yourself.

A change is done only when:

- it meets the speed budgets in `NORTHSTAR.md`
- it works on macOS, Windows and Linux
- nothing destructive happens without undo or an explicit "can't be undone" confirmation

**Use Blood as it is.** Never edit `pkg/` (Blood's `ui` and the other packages, fetched by
`scripts/vendor.sh` at the version in `BLOOD_REV`) or patch the compiler. If a feature has to be built
in a limited way because Blood lacks something, build the best workaround inside Satchel and add an
entry to [`BLOOD-GAPS.md`](BLOOD-GAPS.md).

**On the owner's Mac over ssh:** builds and headless tests only. Never run `osascript`, System
Events or any other GUI automation, and never trigger Accessibility, Automation or Screen
Recording permission prompts. GUI checks go through the project manager's Codex QA sessions.

When the owner is away, don't block on questions: pick the recommended option, carry on, and
record it in [`DECISIONS.md`](DECISIONS.md) so it can be reviewed and undone.

**Every push to `main` is a release**, unless it changes only `website/`. Once CI passes it tags the
commit and publishes it to users (`docs/GUIDE.md`, "Releasing"). Never make a `v*` tag or bump the
version to release; only push to `main` what is ready to ship. A push to `main` also deploys the
website.

**Commit messages:** never add a Claude or Anthropic name, email or attribution line. The
`.githooks/commit-msg` hook rejects them and CI checks every commit; `scripts/vendor.sh` enables
the hook for a fresh clone, or run `scripts/install-hooks.sh` once in an existing clone.

**Satchel has a dossier.** It lives in the `dossier` app under the name `satchel` and holds what
earlier sessions learned — decisions, releases, naming, signing and launch history. Wake it before
you start, and note anything lasting there before you finish.

See [`docs/GUIDE.md`](docs/GUIDE.md) for how everything works, build commands and keys, and
`ARCHITECTURE.md` for the source layout. `README.md` is for people who want to use Satchel: what it
is and how to install it, kept short.

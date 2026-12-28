# Satchel's website

One page: what Satchel is, the command that installs it, and a picture of it. The page is the bag. The care label under its
flap says what it is written in, [Blood](https://blood-lang.org).

```sh
npm ci
npm run dev      # http://localhost:4321
npm run build    # into dist/
```

## Where it goes

[website.yml](../.github/workflows/website.yml) puts it on Cloudflare Workers with [SST](https://sst.dev), on every push:

| Branch | Address |
| --- | --- |
| `main` | [satchel.smr.gg](https://satchel.smr.gg) |
| any other | `<alias>-satchel.smr.gg`, until the branch is deleted |

The alias is the branch's name in lower case, with a hyphen for everything that is not a letter or a digit:
`feature/New_Thing` is on `feature-new-thing-satchel.smr.gg`. [branch.mjs](scripts/branch.mjs) works it out. Two branches with
the same alias share a site. Search engines are asked to stay away from all but the real one.

It serves [install.sh](../install.sh) and [install.ps1](../install.ps1) as they are here, so a branch's site has the branch's own.

The workflow needs two secrets. `npm run secrets` sets them from `CF_ACC_ID` and `CF_KEY` in the `.env` at the root of the
repository, which git ignores.

## What is where

| | |
| --- | --- |
| What it says: the commands, the links | `src/satchel.ts` |
| The page and its styles | `src/pages/index.astro` |
| The install box | `src/components/Install.astro` |
| The head | `src/components/Page.astro` |

## The pictures

**The bag** is one picture for each shape of screen, `src/images/bag-*.avif`, rendered in Blender. The name, the care label
and the chalk are part of it: the page has their words too, for screen readers and search engines, and a link over the label. The page
measures everything in pixels of that picture (`--px`), so what is on the leather stays in its place at any width. A new render
needs the same layout, or new positions in `index.astro`.

**The chalk** says that Satchel is alpha. When it no longer is, wipe it off: take "Alpha. Not finished yet." out of `index.astro`,
and put the clean pictures back. They are at the tag `v1` of the repository the site had to itself before it moved here.

**The app** is a real screenshot of 0.1.0-alpha.19 with made-up files, `app.webp`, and a smaller window for phones,
`app-phone.webp`.

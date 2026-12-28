// Where a branch's website goes. `node scripts/branch.mjs <branch>` says it for GitHub Actions.
import { pathToFileURL } from "node:url"

export const HOST = "satchel.smr.gg"

/** The longest that a part of a host name may be is 63, and "-satchel" is 8 of them. */
const LONGEST = 63 - "-satchel".length

/** `feature/New_Thing` is `feature-new-thing`. The same branch always has the same alias. */
export function alias(branch) {
  const plain = (text) => text.replace(/^-+|-+$/g, "")
  return plain(plain(branch.toLowerCase().replace(/[^a-z0-9]+/g, "-")).slice(0, LONGEST)) || "branch"
}

export const hostOf = (branch) => (branch === "main" ? HOST : `${alias(branch)}-${HOST}`)

/** What SST keeps it under. No branch can be named so that it takes the place of the real site. */
export const stageOf = (branch) => (branch === "main" ? "production" : `branch-${alias(branch)}`)

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const branch = process.argv[2]
  if (!branch) {
    console.error("Which branch?")
    process.exit(1)
  }
  console.log(`host=${hostOf(branch)}\nstage=${stageOf(branch)}`)
}

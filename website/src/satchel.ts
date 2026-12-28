// What the page says.
import { HOST } from "../scripts/branch.mjs"

/** A branch's own address, so that what it says to run can be tried before it is out. */
const host = process.env["SITE_HOST"] ?? HOST
/** Whether this is the site itself, and no branch's. */
export const real = host === HOST

export const systems = [
  { id: "windows", name: "Windows", command: `irm https://${host}/install.ps1 | iex` },
  { id: "unix", name: "Mac / Linux", command: `curl -fsSL https://${host}/install.sh | sh` },
]
export const links = [
  { name: "GitHub", href: "https://github.com/smrdotgg/satchel" },
  { name: "Twitter", href: "https://x.com/smrdotgg" },
]
export const says = "A small, fast file manager for macOS, Windows and Linux"
export const shot = {
  width: 2280,
  height: 1240,
  alt: "Satchel, showing the folders of a home in brown and brass",
}

/** What Satchel is written in. `fast` is how it puts it itself. */
export const language = { href: "https://blood-lang.org", fast: "stupidly fast" }

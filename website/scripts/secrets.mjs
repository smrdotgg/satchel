// Gives GitHub Actions the Cloudflare credentials in the .env at the root of the repository: npm run secrets
// It never prints them, and hands them to `gh` over stdin, where other programs cannot see them.
import { spawnSync } from "node:child_process"
import { readFileSync } from "node:fs"
import { parseEnv } from "node:util"

/** The names SST reads, and what .env calls them. */
const NAMES = { CLOUDFLARE_DEFAULT_ACCOUNT_ID: "CF_ACC_ID", CLOUDFLARE_API_TOKEN: "CF_KEY" }

const fail = (text) => {
  console.error(text)
  process.exit(1)
}

const file = new URL("../../.env", import.meta.url)
let env = {}
try {
  env = parseEnv(readFileSync(file, "utf8"))
} catch {
  fail("There is no .env at the root of the repository.")
}
const missing = Object.values(NAMES).filter((name) => !env[name]?.trim())
if (missing.length > 0) {
  fail(`Missing from .env: ${missing.join(", ")}`)
}
for (const [secret, name] of Object.entries(NAMES)) {
  const { status, error } = spawnSync("gh", ["secret", "set", secret, "--repo", "smrdotgg/satchel"], { input: env[name].trim(), stdio: ["pipe", "inherit", "inherit"] })
  if (status !== 0) {
    fail(`Could not set ${secret}${error ? `: ${error.message}` : "."}`)
  }
}

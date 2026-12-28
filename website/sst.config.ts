/// <reference path="./.sst/platform/config.d.ts" />

export default $config({
  app(input) {
    return {
      name: "satchel",
      removal: input?.stage === "production" ? "retain" : "remove",
      protect: input?.stage === "production",
      home: "cloudflare",
    }
  },
  async run() {
    // scripts/branch.mjs says which, for the workflow. Without one it is at an address of Cloudflare's.
    const host = $app.stage === "production" ? "satchel.smr.gg" : process.env["SITE_HOST"]
    const site = new sst.cloudflare.StaticSiteV2("Website", {
      build: { command: "npm run build", output: "dist" },
      environment: host ? { SITE_HOST: host } : {},
      domain: host,
      notFound: "404",
    })
    return { url: site.url }
  },
})

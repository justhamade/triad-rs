// Browse the dev dashboard from an aggregate type to a stream to an event.
// Nothing is typed: every id is a link.
//
//   PORT=18741 cargo run -p bank-web
//   curl -s -X POST "http://127.0.0.1:18741/api/accounts/acc-e2e/commands" \
//     -H 'content-type: application/json' \
//     -d '{"Open":{"owner":"ada","overdraft_limit_cents":0}}'
//   node crates/triad-http/e2e/explorer.mjs http://127.0.0.1:18741
//
// Screenshots and the video are written to /opt/cursor/artifacts when that
// directory exists, otherwise to ./explorer-artifacts.
import { createRequire } from "node:module";
import { mkdirSync } from "node:fs";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

const base = process.argv[2] ?? "http://127.0.0.1:18741";
const out = process.env.EXPLORER_ARTIFACTS ?? "/opt/cursor/artifacts";
mkdirSync(out, { recursive: true });

const browser = await chromium.launch();
const context = await browser.newContext({
  recordVideo: { dir: out, size: { width: 1280, height: 800 } },
  viewport: { width: 1280, height: 800 },
});
const page = await context.newPage();
const errors = [];
page.on("pageerror", (error) => errors.push(String(error)));

try {
  await page.goto(`${base}/_triad/x/streams`);
  await page.getByRole("link", { name: "Account", exact: true }).click();
  await page.waitForURL("**/_triad/x/streams/Account");
  await page.screenshot({ path: `${out}/explorer-streams.png`, fullPage: true });

  await page.getByRole("link", { name: "acc-e2e", exact: true }).click();
  await page.waitForURL("**/_triad/x/streams/Account/acc-e2e");
  await page.screenshot({ path: `${out}/explorer-stream.png`, fullPage: true });
  await page.getByRole("link", { name: "Opened", exact: true }).click();
  await page.waitForURL("**/_triad/x/event/**");
  await page.locator("summary", { hasText: "payload" }).click();
  await page.locator("pre").first().waitFor({ state: "visible" });
  await page.screenshot({ path: `${out}/explorer-event.png`, fullPage: true });

  await page.getByRole("link", { name: "trace", exact: true }).click();
  await page.waitForURL("**/_triad/x/trace/**");
  await page.getByRole("link", { name: "Opened", exact: true }).waitFor();
  await page.screenshot({ path: `${out}/explorer-trace.png`, fullPage: true });

  if (errors.length) throw new Error(errors.join("\n"));
  console.log("explorer smoke ok: aggregate → stream → event, no typed id");
} finally {
  const video = page.video();
  await context.close();
  await browser.close();
  if (video) console.log("video", await video.path());
}

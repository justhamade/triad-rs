// Browse the dev dashboard from an aggregate type to a stream to an event.
// Nothing is typed: every id is a link. Also checks the query's id select, that an old
// `/_triad#stream/...` link opens the server page (ADR 0006), and the Model tab's Try composer.
// The "waiting at position" line for an open hole is a server-rendered test
// (`explore_view.rs`, `a_stream_page_names_an_open_hole`).
//
//   PORT=18741 cargo run -p bank-web
//   curl -s -X POST "http://127.0.0.1:18741/api/accounts/acc-e2e/commands" \
//     -H 'content-type: application/json' -H 'Datastar-Request: true' \
//     -d '{"Open":{"owner":"ada","overdraft_limit_cents":0}}'
//   curl -s -X POST "http://127.0.0.1:18741/api/accounts/acc-e2e/commands" \
//     -H 'content-type: application/json' -H 'Datastar-Request: true' \
//     -d '{"Deposit":{"amount_cents":500}}'
//   node crates/triad-http/e2e/explorer.mjs http://127.0.0.1:18741
//
// Screenshots and the video are written to /opt/cursor/artifacts when that
// directory exists, otherwise to ./explorer-artifacts.
import { createRequire } from "node:module";
import { copyFileSync, mkdirSync } from "node:fs";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

const base = process.argv[2] ?? "http://127.0.0.1:18741";
const out = process.env.EXPLORER_ARTIFACTS ?? "/opt/cursor/artifacts";
mkdirSync(out, { recursive: true });

const browser = await chromium.launch({ slowMo: 150 });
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
  await page.waitForTimeout(600);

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

  // An old hash link to a data view opens the same stream under /_triad/x.
  await page.goto(`${base}/_triad#stream/Account/acc-e2e`);
  await page.waitForURL("**/_triad/x/streams/Account/acc-e2e");
  await page.getByRole("link", { name: "Opened", exact: true }).first().waitFor();
  await page.goto(`${base}/_triad#trace=1`);
  await page.waitForURL("**/_triad/x/trace/1");

  await page.goto(`${base}/_triad/x/queries`);
  await page.getByRole("link", { name: "Balance", exact: true }).click();
  await page.waitForURL("**/_triad/x/queries/Balance");
  const idPicker = page.getByLabel("id", { exact: true });
  await idPicker.waitFor();
  const options = await idPicker.locator("option").allTextContents();
  if (!options.includes("acc-e2e")) throw new Error(`id picker has no acc-e2e: ${options.join(", ")}`);
  await idPicker.selectOption("acc-e2e");
  let balance = "";
  for (let attempt = 0; attempt < 20; attempt++) {
    await page.getByRole("button", { name: "Run" }).click();
    await page.waitForURL("**/_triad/x/queries/Balance?**");
    balance = await page.locator("body").innerText();
    if (balance.includes("balance_cents") && balance.includes("500")) break;
    await page.waitForTimeout(250);
  }
  if (!balance.includes("balance_cents") || !balance.includes("500")) {
    throw new Error("Balance run did not show 500");
  }
  await page.screenshot({ path: `${out}/explorer-query.png`, fullPage: true });
  await page.waitForTimeout(800);

  // The Model tab: Try opens the composer, and its id list comes from the store.
  await page.goto(`${base}/_triad#try=Account/Deposit/acc-e2e`);
  await page.getByRole("heading", { name: "Send Deposit" }).waitFor();
  const ids = await page.locator("datalist#ids-Account option").evaluateAll((nodes) => nodes.map((n) => n.value));
  if (!ids.includes("acc-e2e")) throw new Error(`Try's id list has no acc-e2e: ${ids.join(", ")}`);
  await page.screenshot({ path: `${out}/explorer-try.png`, fullPage: true });

  await page.goto(`${base}/_triad/x/log`);
  const deposited = page.locator("tr", { hasText: "Deposited" }).first();
  await deposited.getByRole("link", { name: "trace", exact: true }).click();
  await page.waitForURL("**/_triad/x/trace/**");
  await page.getByRole("link", { name: "Deposited", exact: true }).waitFor();
  await page.screenshot({ path: `${out}/explorer-log-trace.png`, fullPage: true });
  await page.waitForTimeout(800);

  if (errors.length) throw new Error(errors.join("\n"));
  console.log("explorer smoke ok: streams, old hash links, query select and run, Try, log to trace");
} finally {
  const video = page.video();
  await context.close();
  await browser.close();
  if (video) {
    const saved = await video.path();
    const dest = `${out}/explorer.webm`;
    copyFileSync(saved, dest);
    console.log("video", dest);
  }
}

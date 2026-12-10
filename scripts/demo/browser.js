// The browser half of the #16 demo (step 3), as recorded in docs/web.md.
//
// Start the web app of a fresh `cargo triad new my-app --with web` project that has the step 2
// rule (titles of at most 80 characters), then run, with Playwright installed:
//
//   node scripts/demo/browser.js <out-dir>
//   python3 scripts/demo/stitch.py <out-dir>/<A>.webm <out-dir>/<B>.webm two-windows.mp4
//
// Each window is its own browser context with its own video. Both start with a magenta sync
// marker that stitch.py lines up on. The caption bar is added by this script, for the recording.
const { chromium } = require('playwright');

const OUT = process.argv[2];
const BASE = 'http://127.0.0.1:3000';
const SIZE = { width: 640, height: 520 };

async function caption(page, label, text) {
  await page.evaluate(([label, text]) => {
    let bar = document.getElementById('demo-caption');
    if (!bar) {
      bar = document.createElement('div');
      bar.id = 'demo-caption';
      bar.style.cssText =
        'position:fixed;left:0;right:0;bottom:0;padding:10px 14px;background:#111;color:#fff;' +
        'font:15px/1.35 system-ui,sans-serif;z-index:99999';
      document.body.appendChild(bar);
    }
    bar.innerHTML = `<b style="color:#7dd3fc">${label}</b> &nbsp; ${text}`;
  }, [label, text]);
}

(async () => {
  const browser = await chromium.launch();
  const ctx = () =>
    browser.newContext({ viewport: SIZE, recordVideo: { dir: OUT, size: SIZE } });
  const [ca, cb] = await Promise.all([ctx(), ctx()]);
  const [a, b] = await Promise.all([ca.newPage(), cb.newPage()]);
  const pause = (ms) => a.waitForTimeout(ms);

  await a.goto(`${BASE}/tasks/new`);
  const url = a.url();
  await b.goto(url);
  // Sync marker: both windows go magenta, then clear at the same moment. The stitcher trims
  // each video at its first frame after the magenta, so the two windows line up.
  const marker = (on) => (p) => p.evaluate((on) => {
    let m = document.getElementById('demo-sync');
    if (on && !m) {
      m = document.createElement('div'); m.id = 'demo-sync';
      m.style.cssText = 'position:fixed;inset:0;background:#ff00ff;z-index:100000';
      document.body.appendChild(m);
    } else if (!on && m) { m.remove(); }
  }, on);
  await Promise.all([a, b].map(marker(true)));
  await pause(1500);
  await Promise.all([a, b].map(marker(false)));
  await caption(a, 'Window A', 'A new task. The form is the Create command.');
  await caption(b, 'Window B', 'The same task, open in a second window.');
  await pause(2500);

  const title = a.locator('input[name="title"]');
  await title.click();
  await title.pressSequentially('This title is far too long for the rule we just wrote in decide: it runs past eighty characters', { delay: 12 });
  await caption(a, 'Window A', 'Over 80 characters: the domain rule answers, not the browser.');
  await pause(800);
  await a.getByRole('button', { name: 'Create task' }).click();
  await pause(3000);

  await title.fill('');
  await title.pressSequentially('Write the first scenario', { delay: 40 });
  await caption(a, 'Window A', 'A valid title. Create.');
  await pause(600);
  await a.getByRole('button', { name: 'Create task' }).click();
  await b.getByText('Mark done').waitFor({ timeout: 10000 });
  await caption(a, 'Window A', 'Created.');
  await caption(b, 'Window B', 'Window B updated by itself: a live view over SSE. No JSON, no JS build.');
  await pause(3500);

  await caption(b, 'Window B', 'Mark it done from window B…');
  await pause(1200);
  await b.getByRole('button', { name: 'Mark done' }).click();
  await a.getByText('Done.').waitFor({ timeout: 10000 });
  await caption(a, 'Window A', '…and window A shows it done.');
  await caption(b, 'Window B', 'Done.');
  await pause(4000);

  const va = a.video(), vb = b.video();
  await ca.close();
  await cb.close();
  console.log('A', await va.path());
  console.log('B', await vb.path());
  console.log('URL', url);
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });

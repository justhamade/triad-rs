// axe on every gallery example in both themes, on the gallery's own pages, and on every page
// of the shop and the back office.
const test = require('node:test');
const assert = require('node:assert');
const { BASE, withBrowser, open, violations } = require('./lib');

const GALLERY = `${BASE}/_triad/components`;

const PAGES = [
  '/', '/c/dog', '/search?q=kibble', '/search?q=zzzz', '/products/SKU-1042', '/products/SKU-3002',
  '/cart', '/checkout', '/orders/ord_1001', '/orders/ord_1010', '/account/orders',
];

test('every gallery example passes axe in light and dark', { timeout: 600_000 }, () => withBrowser(async (b) => {
  const page = await open(b, { axe: true });
  await page.goto(GALLERY);
  const components = await page.$$eval('a[href^="/_triad/components/"]', (links) =>
    [...new Set(links.map((a) => a.getAttribute('href')))].filter((h) => !h.includes('.')),
  );
  assert.ok(components.length > 30, `found ${components.length} components`);
  const problems = [];
  let frames = 0;
  for (const component of components) {
    await page.goto(BASE + component);
    for (const line of await violations(page)) problems.push(`${component}: ${line}`);
    const examples = await page.$$eval('iframe.g-frame[loading=lazy]', (fs) => fs.map((f) => f.getAttribute('src')));
    for (const src of examples) {
      for (const theme of ['light', 'dark']) {
        frames += 1;
        await page.goto(`${BASE}${src}&theme=${theme}`);
        for (const line of await violations(page, { fragment: true })) problems.push(`${src} [${theme}]: ${line}`);
      }
    }
  }
  console.log(`axe: ${components.length} component pages, ${frames} example frames`);
  assert.deepStrictEqual(problems, []);
}));

for (const theme of ['light', 'dark']) {
  test(`every shop page passes axe (${theme})`, { timeout: 600_000 }, () => withBrowser(async (b) => {
    const page = await open(b, { theme, axe: true });
    const problems = [];
    for (const path of PAGES) {
      const response = await page.goto(BASE + path);
      assert.ok(response.status() < 500, `${path}: ${response.status()}`);
      for (const line of await violations(page)) problems.push(`${path}: ${line}`);
    }
    assert.deepStrictEqual(problems, []);
  }));
}

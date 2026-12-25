// The website's page, where the tools are a file of their own. Only Review stands without them. Held here:
//   1. they are fetched by themselves once runs are on the screen, but not where data is to be saved: then a tab asks
//   2. a tab chosen before they are there says so, keeps what was chosen, and then the page stands there by itself
//   3. where they cannot be fetched Review goes on, and the tab says so and offers to try again
//   4. the empty start screen fetches nothing
// The packed file holds everything and shows none of it.
//
//   node apps/web/page/late.mjs target/page/dist/web
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { readFileSync, readdirSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const site = resolve(process.argv[2] ?? 'target/page/dist/web');
const { chromium } = createRequire(join(site, '../../'))('playwright');
const tools = readdirSync(site).find((f) => /^tools-\w+\.wasm$/.test(f)), WAITS = 'Loading analysis tools…', FAILS = 'Could not load the analysis and export tools. Check your connection and try again. Your open files are unchanged.';
const browser = await chromium.launch(), IDLE = 4000;
/** A visitor with a server of their own. `net.tools` says how it answers for the tools: at once, not before `net.release()`, or with an error. */
async function visitor(how, work) {
  let release; const net = { tools: how.tools ?? 'at once', asked: 0, held: new Promise((ok) => { release = ok; }), release: () => release() };
  const server = createServer(async (q, a) => {
    const file = q.url === '/' ? 'index.html' : q.url.slice(1);
    if (file === tools) { net.asked++; if (net.tools === 'late') await net.held; if (net.tools === 'fails') { a.writeHead(503); return a.end(); } }
    if (!readdirSync(site).includes(file)) { a.writeHead(404); return a.end(); }
    a.writeHead(200, { 'content-type': file.endsWith('.wasm') ? 'application/wasm' : file.endsWith('.js') ? 'text/javascript' : 'text/html' }); a.end(readFileSync(join(site, file)));
  });
  await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 } }), errors = [];
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  // Every text that ever stood where the page says that it waits.
  await context.addInitScript(() => { globalThis.waited = []; new MutationObserver(() => { const t = document.querySelector('.main > .bar[role="status"]')?.textContent; if (t && globalThis.waited.at(-1) !== t) globalThis.waited.push(t); }).observe(document, { childList: true, subtree: true, characterData: true }); });
  if (how.saving) await context.addInitScript(() => Object.defineProperty(navigator, 'connection', { value: { saveData: true } }));
  const page = await context.newPage(); page.on('pageerror', (e) => errors.push(e.message)); page.setDefaultTimeout(20000);
  const it = {
    page, net, address: how.packed ? pathToFileURL(join(site, '../isocratic.html')).href : `http://127.0.0.1:${server.address().port}/`,
    press: (name) => page.getByRole('button', { name, exact: true }).first().click(),
    tab: (name) => page.getByRole('navigation').getByRole('button', { name }).click(),
    stands: (name) => page.locator('.main h1', { hasText: name }).waitFor(), waited: () => page.evaluate(() => globalThis.waited),
    demo: async () => { await page.goto(`${it.address}#demo`); await page.waitForSelector('#chart'); },
    until: async (n) => { for (let i = 0; i < 200 && net.asked < n; i++) await page.waitForTimeout(50); assert.equal(net.asked, n, 'how often the tools were asked for'); },
    /** Review works: a run and a peak can be chosen, and the panel beside them says what it is. */
    review: async () => { await it.tab('Review'); await page.locator('.run', { hasText: 'Black tea' }).first().click(); await page.locator('.table tbody tr', { hasText: 'Catechin' }).first().click(); await page.locator('#steady .way').first().waitFor(); },
  };
  try { await work(it); assert.deepEqual(errors, []); } finally { await context.close(); server.closeAllConnections(); server.close(); }
}
const HELD = {
  'the start screen fetches nothing, and then the tools come by themselves': () => visitor({}, async (v) => {
    await v.page.goto(v.address); await v.page.getByRole('button', { name: 'Try the demo' }).waitFor(); await v.page.waitForTimeout(IDLE); assert.equal(v.net.asked, 0, 'the start screen must not ask for the tools');
    await v.press('Try the demo'); await v.page.waitForSelector('#chart'); assert.equal(v.net.asked, 0, 'the first chart comes before the tools');
    const come = v.page.waitForResponse((r) => r.url().endsWith(tools)); await (await come).finished(); await v.page.waitForTimeout(1500);
    await v.tab('Method'); await v.page.getByLabel('Main compound').selectOption('Caffeine'); await v.page.getByLabel('Report above (%)').waitFor();
    await v.review(); await v.press('Show the sums'); await v.page.locator('.sums .body').waitFor(); assert.match(await v.page.locator('.sums .body').innerText(), /SHA-256 [0-9a-f]{64}/); await v.press('Close');
    await v.tab('Checks'); await v.stands('System suitability'); await v.tab('Results'); await v.press('Copy table'); assert.match(await v.page.evaluate(() => navigator.clipboard.readText()), /Black tea/);
    await v.tab('Calibration'); const standard = v.page.getByLabel('Internal standard').first(); await standard.selectOption(await standard.locator('option').nth(1).getAttribute('value'));
    await v.tab('Audit trail'); await v.page.getByText('Change internal standard', { exact: true }).first().waitFor(); assert.equal(await v.page.getByText('Change internal standard', { exact: true }).count(), 1, 'the change is in the trail once');
    assert.equal(v.net.asked, 1); assert.deepEqual(await v.waited(), [], 'nobody waited');
  }),
  'where data is saved the first tab asks': () => visitor({ saving: true }, async (v) => {
    await v.demo(); await v.review(); await v.page.waitForTimeout(IDLE); assert.equal(v.net.asked, 0, 'where data is to be saved nothing is fetched ahead');
    await v.tab('Sequence'); await v.stands('Sequence'); await v.page.getByLabel('Dilution, row 1', { exact: true }).waitFor(); assert.equal(v.net.asked, 1); assert.deepEqual(await v.waited(), [WAITS]);
  }),
  'a slow network': () => visitor({ tools: 'late' }, async (v) => {
    await v.demo(); await v.until(1); await v.tab('Results'); await v.page.getByText(WAITS).waitFor(); await v.review(); await v.tab('Calibration'); await v.page.getByText(WAITS).waitFor(); await v.page.waitForTimeout(300);
    v.net.release(); await v.stands('Calibration'); assert.equal(await v.page.locator('.tabs [aria-current]').innerText(), 'Calibration'); assert.equal(v.net.asked, 1, 'one request, whoever asked'); assert.equal(await v.page.getByText(WAITS).count(), 0);
    await v.review(); await v.tab('Sequence'); await v.stands('Sequence');
  }),
  'a tab chosen before anything was asked for': () => visitor({ tools: 'late' }, async (v) => {
    await v.demo(); await v.tab('Audit trail'); await v.page.getByText(WAITS).waitFor(); await v.page.waitForTimeout(IDLE); assert.equal(v.net.asked, 1); v.net.release(); await v.stands('Audit trail');
  }),
  'a network that fails': () => visitor({ tools: 'fails' }, async (v) => {
    await v.demo(); await v.until(1); await v.page.waitForTimeout(300); assert.equal(await v.page.locator('.toast').count(), 0, 'nobody asked, so nothing is said'); await v.review();
    await v.tab('Checks'); await v.page.getByText(FAILS).waitFor(); assert.equal(v.net.asked, 2, 'the tab tries again itself'); await v.review(); await v.tab('Results'); await v.page.getByText(FAILS).waitFor();
    await v.press('Try again'); await v.until(3); await v.page.getByText(FAILS).waitFor(); v.net.tools = 'at once'; await v.press('Try again'); await v.stands('Results'); assert.equal(v.net.asked, 4); assert.equal(await v.page.getByText(FAILS).count(), 0);
  }),
  'the packed file has everything': () => visitor({ packed: true }, async (v) => {
    const out = []; v.page.on('request', (r) => { if (/^http/.test(r.url())) out.push(r.url()); }); await v.demo();
    for (const [name, head] of [['Sequence'], ['Calibration'], ['Results'], ['Checks', 'System suitability'], ['Method'], ['Audit trail']]) { await v.tab(name); await v.stands(head ?? name); }
    await v.page.waitForTimeout(2500); assert.deepEqual(await v.waited(), []); assert.deepEqual(out, []);
  }),
};
try {
  const said = await Promise.allSettled(Object.values(HELD).map((f) => f())), bad = said.flatMap((s, i) => (s.status === 'rejected' ? [[Object.keys(HELD)[i], s.reason]] : []));
  for (const [name, why] of bad) console.log(`${name}: ${why.stack}`);
  console.log(`The tools arrive as they should: ${said.length - bad.length} of ${said.length} held`); process.exitCode = bad.length ? 1 : 0;
} finally { await browser.close(); }

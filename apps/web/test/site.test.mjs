// The web version, where the engine is a file of its own that may arrive long after the page.
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { readFileSync, readdirSync } from 'node:fs';
import { after, before, test } from 'node:test';
import { chromium } from 'playwright';
import { at } from './page.mjs';

const SITE = at('dist/web/'), ENGINE = readdirSync(SITE).find((f) => /^engine-\w+\.wasm$/.test(f));
let browser;
before(async () => { browser = await chromium.launch(); });
after(() => browser.close());

/** A server that keeps the engine back until `send` is called, or answers for it with `status` or another `type`. */
async function serve({ held = true, status = 200, type = 'application/wasm' } = {}) {
  let send; const free = held ? new Promise((ok) => { send = ok; }) : null, asked = [];
  const server = createServer(async (q, a) => {
    asked.push(q.url);
    if (q.url === '/') { a.writeHead(200, { 'content-type': 'text/html' }); return a.end(readFileSync(`${SITE}index.html`)); }
    if (q.url !== `/${ENGINE}`) { a.writeHead(404); return a.end(); }
    await free; a.writeHead(status, { 'content-type': type, 'cache-control': 'public, max-age=31536000, immutable' }); a.end(status === 200 ? readFileSync(SITE + ENGINE) : '');
  });
  await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
  return { url: `http://127.0.0.1:${server.address().port}/`, send, asked, stop: () => { server.closeAllConnections(); server.close(); } };
}
const site = (name, how, run) => test(name, { timeout: 60000 }, async () => {
  const s = await serve(how), context = await browser.newContext({ viewport: { width: 1440, height: 900 } }), page = await context.newPage(), errors = [];
  page.on('pageerror', (e) => errors.push(e.message)); page.setDefaultTimeout(20000);
  try { await run(page, s, context); assert.deepEqual(errors, []); } finally { s.send?.(); await context.close(); s.stop(); }
});

site('the first page stands before the engine is there, and a click made too early is kept', {}, async (page, s) => {
  await page.goto(s.url, { waitUntil: 'commit' }); await page.locator('.start').waitFor();
  await page.getByRole('button', { name: 'Try the demo', exact: true }).click();
  await page.getByText('The engine is still arriving').waitFor(); assert.equal(await page.locator('#chart').count(), 0);
  s.send(); await page.locator('#chart').waitFor();
  await page.getByText('The engine is still arriving').waitFor({ state: 'detached' });
});
site('a file, the commands and the pairs also wait', {}, async (page, s) => {
  await page.goto(s.url, { waitUntil: 'commit' }); await page.locator('.start').waitFor();
  await page.keyboard.press('ControlOrMeta+k'); await page.locator('#commands li').first().waitFor(); await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Compare two runs', exact: true }).click(); s.send(); await page.getByRole('menuitem').first().waitFor(); await page.keyboard.press('Escape');
  const choose = page.waitForEvent('filechooser'); await page.getByRole('button', { name: 'Open files', exact: true }).click();
  await (await choose).setFiles(at('crates/core/tests/fixtures/agilent_hplc.cdf')); await page.locator('#chart').waitFor();
});
site('the page fetches the engine once and nothing else, also when it comes with another type', { held: false, type: 'application/octet-stream' }, async (page, s) => {
  await page.goto(`${s.url}#demo`); await page.locator('#chart').waitFor(); assert.deepEqual(s.asked.filter((u) => u !== '/favicon.ico'), ['/', `/${ENGINE}`]);
});
site('the version is filled in when the engine arrives, and the opening picture is not started again', {}, async (page, s) => {
  await page.goto(s.url, { waitUntil: 'commit' }); await page.locator('.start').waitFor(); await page.evaluate(() => { document.querySelector('#art').mine = true; });
  s.send(); await page.getByText(/^Isocratic \d+\.\d+\.\d+$/).waitFor(); assert.ok(await page.evaluate(() => document.querySelector('#art').mine));
});
site('a second visit does not fetch the engine again', { held: false }, async (page, s, context) => {
  await page.goto(`${s.url}#demo`); await page.locator('#chart').waitFor();
  const again = await context.newPage(); await again.goto(`${s.url}#demo`); await again.locator('#chart').waitFor(); assert.equal(s.asked.filter((u) => u.includes('engine')).length, 1);
});
site('an engine that cannot be fetched is said in words', { held: false, status: 503 }, async (page, s) => {
  await page.goto(s.url); await page.getByText('Isocratic could not start. The engine could not be fetched').waitFor();
});
site('a copy saved without its engine says where the one for offline use is', { held: false }, async (page) => {
  await page.goto(`file://${SITE}index.html`); await page.getByText('This copy was saved without its engine').waitFor();
});

// The web version, where the engine is a file of its own that may arrive long after the page.
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { readFileSync, readdirSync } from 'node:fs';
import { after, before, test } from 'node:test';
import { chromium } from 'playwright';
import { at } from './page.mjs';

const SITE = at('dist/web/'), ENGINE = readdirSync(SITE).find((f) => /^engine-\w+\.wasm$/.test(f)), DANCE = readdirSync(SITE).find((f) => /^dance-\w+\.js$/.test(f));
let browser;
before(async () => { browser = await chromium.launch(); });
after(() => browser.close());

/** A server that keeps the engine back until `send` is called, or answers for it with `status` or another `type`. */
async function serve({ held = true, status = 200, type = 'application/wasm' } = {}) {
  let send; const free = held ? new Promise((ok) => { send = ok; }) : null, asked = [];
  const server = createServer(async (q, a) => {
    asked.push(q.url);
    if (q.url === '/') { a.writeHead(200, { 'content-type': 'text/html' }); return a.end(readFileSync(`${SITE}index.html`)); }
    if (q.url === `/${DANCE}`) { a.writeHead(200, { 'content-type': 'text/javascript' }); return a.end(readFileSync(SITE + DANCE)); }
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

/** Holds the right arrow key down, as a person does, until `until` is true. Gives back what lets it go. */
async function hold(page, until) {
  const wire = await page.context().newCDPSession(page), key = (type, autoRepeat) => wire.send('Input.dispatchKeyEvent', { type, autoRepeat, key: 'ArrowRight', code: 'ArrowRight', windowsVirtualKeyCode: 39 });
  await key('rawKeyDown', false); await page.waitForTimeout(400);
  for (let i = 0; i < 200 && !(await until()); i++) { await key('rawKeyDown', true); await page.waitForTimeout(50); }
  return () => key('keyUp', false);
}
const dancing = (page) => page.evaluate(() => document.documentElement.dataset.disco ?? null);
site('holding the right arrow on the empty first page plays the picture, and letting go leaves the page as it was', { held: false }, async (page, s) => {
  await page.goto(s.url); await page.waitForFunction(() => !document.documentElement.classList.contains('opening') && document.querySelector('.foot .version')?.textContent.trim());
  await page.keyboard.press('Shift'); await page.waitForTimeout(500); const look = () => page.evaluate(() => [document.querySelector('.start').outerHTML, document.querySelector('#art').toDataURL()]), before = await look();
  assert.ok(!s.asked.includes(`/${DANCE}`), 'nobody fetches it unasked');
  const let_go = await hold(page, async () => (await dancing(page)) === 'drop'); assert.equal(await dancing(page), 'drop');
  await let_go(); await page.waitForFunction(() => !document.querySelector('.disco')); assert.equal(await dancing(page), null); await page.waitForTimeout(400); assert.deepEqual(await look(), before);
});
site('with a run open the key steps through the peaks and nothing dances', { held: false }, async (page, s) => {
  await page.goto(`${s.url}#demo`); await page.locator('#chart').waitFor();
  let n = 0; const let_go = await hold(page, async () => ++n > 20); await let_go(); assert.equal(await dancing(page), null); assert.ok(!s.asked.includes(`/${DANCE}`));
});
test('the single file for offline use holds no surprise', () => { const page = readFileSync(at('dist/isocratic.html'), 'utf8'); assert.ok(!page.includes('<meta name="dance"') && !page.includes('bpm')); });

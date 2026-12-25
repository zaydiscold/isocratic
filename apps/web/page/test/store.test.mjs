// Whatever is opened, dropped or saved, and however the network does, the open sequence is never lost or half changed.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { join } from 'node:path';
import { after, before, test } from 'node:test';
import { chromium } from 'playwright';
import { at, check, cli, open, out, press, save, tab, trace, type } from './page.mjs';

const runs = (page) => page.locator('.run').allInnerTexts();
/** What must still stand afterwards: the runs with their results, and every line of the trail. */
const stands = async (page) => { await tab(page, 'Audit trail'); const trail = await page.locator('.page tbody tr').allInnerTexts(); await tab(page, 'Review'); return { runs: await runs(page), trail, name: await named(page) }; };
const named = (page) => page.locator('.foot').innerText();
const file = (name, body) => { const path = join(out, name); writeFileSync(path, body); return path; };
const two = () => [trace('Std 5.csv', [[2, 50], [4, 20]]), trace('Tea.csv', [[2, 80], [4, 30]])];
const said = (page) => page.locator('.toast, .veil').first();
const away = async (page) => { const close = page.locator('.veil button').last(); if (await close.count()) await close.click(); };

// The website's page with a server that answers for the tools as it is told: with an error, or when it is let go.
const site = at('dist/web'), tools = readdirSync(site).find((f) => /^tools-\w+\.wasm$/.test(f));
let browser; before(async () => { browser = await chromium.launch(); }); after(() => browser.close());
const online = (name, work) => test(name, async () => {
  const net = { fails: true, held: null };
  const server = createServer(async (q, a) => {
    const f = q.url === '/' ? 'index.html' : q.url.slice(1);
    if (f === tools) { if (net.held) await net.held; if (net.fails) { a.writeHead(503); return a.end(); } }
    if (!readdirSync(site).includes(f)) { a.writeHead(404); return a.end(); }
    a.writeHead(200, { 'content-type': f.endsWith('.wasm') ? 'application/wasm' : f.endsWith('.js') ? 'text/javascript' : 'text/html' }); a.end(readFileSync(join(site, f)));
  });
  await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, acceptDownloads: true }), page = await context.newPage(), errors = [];
  // Nothing is fetched ahead, so that the test says when the tools are asked for.
  await context.addInitScript(() => Object.defineProperty(navigator, 'connection', { value: { saveData: true } }));
  page.setDefaultTimeout(8000); page.on('pageerror', (e) => errors.push(e.message));
  try { await page.goto(`http://127.0.0.1:${server.address().port}/`); await page.waitForSelector('.start'); await work(page, net); assert.deepEqual(errors, []); } finally { await context.close(); server.closeAllConnections(); server.close(); }
});

online('without the tools a sequence is saved, and a project that cannot be opened loses nothing', async (page, net) => {
  await open(page, two()); await page.waitForSelector('#chart');
  const saved = await save(page, 'offline.isocratic'); assert.match(cli('verify', saved), /entries/);
  assert.equal(JSON.parse(readFileSync(saved, 'utf8')).runs.length, 2);
  const was = await runs(page), name = await named(page);
  await open(page, [saved]); await said(page).waitFor();
  assert.match(await said(page).innerText(), /Could not load the analysis and export tools.*open files are unchanged/s);
  assert.deepEqual([await runs(page), await named(page)], [was, name]);
  await away(page); net.fails = false; await open(page, [saved]);
  await page.locator('.foot', { hasText: 'offline' }).waitFor(); assert.equal((await runs(page)).length, 2);
});

online('what is changed while a project waits for the tools is asked about', async (page, net) => {
  await open(page, two()); await page.waitForSelector('#chart'); const saved = await save(page, 'waits.isocratic');
  let go; net.held = new Promise((ok) => { go = ok; }); net.fails = false;
  await open(page, [saved]); await page.waitForTimeout(200);
  await page.locator('.run').first().click(); await page.locator('.table tbody tr').first().click(); await page.keyboard.press('Delete'); await page.waitForTimeout(200);
  const was = await runs(page); go();
  await page.locator('.veil', { hasText: 'Save' }).waitFor(); await press(page, 'Keep working');
  assert.deepEqual(await runs(page), was);
});

check('damaged, foreign, empty and huge files leave the open sequence as it was', '', async (page) => {
  await open(page, two()); await page.waitForSelector('#chart'); const saved = await save(page, 'good.isocratic'), text = readFileSync(saved, 'utf8'), was = await stands(page);
  const broken = (change) => { const p = JSON.parse(text); change(p); return JSON.stringify(p); };
  const huge = Buffer.alloc(12e6, 'no numbers here, line after line\n');
  const BAD = {
    'cut.isocratic': text.slice(0, text.length / 2), 'empty.isocratic': '', 'null.isocratic': 'null', 'list.isocratic': '[1,2]', 'other.isocratic': '{"format":"something"}',
    'no runs.isocratic': broken((p) => { delete p.runs; }), 'unread.isocratic': broken((p) => { p.runs[1].data = Buffer.from('not a run').toString('base64'); }), 'not base64.isocratic': broken((p) => { p.runs[1].data = '*'; }),
    'no data.isocratic': broken((p) => { delete p.runs[1].data; }), 'wrong method.isocratic': broken((p) => { p.method = { compounds: 3 }; }),
    'trail is a number.isocratic': broken((p) => { p.trail = 7; }), 'trail with a hole.isocratic': broken((p) => { p.trail[0] = null; }), 'seal is a list.isocratic': broken((p) => { p.trail[0].hash = [[1]]; }),
    'empty.csv': '', 'foreign.csv': '\u0000\u0001\u0002', 'photo.jpg': 'JFIF', 'huge.csv': huge, 'huge.isocratic': huge,
  };
  for (const [name, body] of Object.entries(BAD)) {
    await open(page, [file(name, body)]); await said(page).waitFor({ timeout: 60000 }).catch(() => { throw new Error(`nothing is said about ${name}`); }); const words = await said(page).innerText(); assert.ok(words.trim(), `${name} is refused in words`);
    await away(page); assert.doesNotMatch(words, /Cannot read properties of null/, name); await page.evaluate(() => document.querySelector('.toast')?.remove());
    assert.deepEqual(await stands(page), was, name);
  }
});

check('files dropped while others open all arrive once', '', async (page) => {
  const drop = (names) => page.evaluate((names) => {
    // A file made in the page has no entry of a folder, so it is given one.
    DataTransferItem.prototype.webkitGetAsEntry = function () { const f = this.getAsFile(); return { isFile: true, name: f.name, file: (ok) => ok(f) }; };
    const all = new DataTransfer(); for (const [name, at] of names) { let t = 'Time (min),mAU\n'; for (let i = 0; i < 40000; i++) t += `${i / 6000},${50 * Math.exp(-0.5 * ((i / 6000 - at) / 0.05) ** 2)}\n`; all.items.add(new File([t], name)); }
    document.body.dispatchEvent(new DragEvent('drop', { dataTransfer: all, bubbles: true, cancelable: true }));
  }, names);
  await Promise.all([drop([['A.csv', 1], ['B.csv', 2], ['C.csv', 3]]), drop([['D.csv', 1.5], ['E.csv', 2.5]])]);
  await page.waitForFunction(() => document.querySelectorAll('.run').length === 5);
  const saved = await save(page, 'dropped.isocratic'), p = JSON.parse(readFileSync(saved, 'utf8'));
  assert.deepEqual(p.runs.map((r) => r.file).sort(), ['A.csv', 'B.csv', 'C.csv', 'D.csv', 'E.csv']); assert.match(cli('verify', saved), /entries/);
});

check('two saves at once write one whole file', '', async (page) => {
  await open(page, two()); await page.waitForSelector('#chart'); const files = []; page.on('download', (d) => files.push(d));
  await page.evaluate(() => { const b = [...document.querySelectorAll('button')].find((x) => x.textContent.trim() === 'Save'); b.click(); b.click(); });
  await page.waitForTimeout(800); assert.equal(files.length, 1); const saved = join(out, 'twice.isocratic'); await files[0].saveAs(saved);
  assert.match(cli('verify', saved), /entries/); assert.equal(JSON.parse(readFileSync(saved, 'utf8')).trail.filter((t) => t.entry.action === 'Save project').length, 1);
});

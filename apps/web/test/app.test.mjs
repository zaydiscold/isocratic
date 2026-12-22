// Drives the finished single-file app in a real browser, the way a person would.
// Uses only the built-in demo and the public files under crates/core/tests/fixtures.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';

const at = (path) => fileURLToPath(new URL(`../../../${path}`, import.meta.url));
const cli = (...args) => execFileSync(at('target/release/isocratic'), args, { maxBuffer: 1e9 }).toString();
const out = mkdtempSync(join(tmpdir(), 'isocratic-'));
let browser;
before(async () => { browser = await chromium.launch(); });
after(() => browser.close());

/** Runs one check on a fresh page and fails it if the page reported any error. */
function check(name, hash, run, viewport = { width: 1440, height: 900 }) {
  test(name, async () => {
    const page = await browser.newPage({ viewport, acceptDownloads: true }), errors = [];
    page.setDefaultTimeout(8000);
    page.on('pageerror', (e) => errors.push(e.message));
    page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
    await page.goto(`file://${at('dist/isocratic.html')}${hash}`);
    if (hash) await page.waitForSelector('#chart');
    await run(page);
    assert.deepEqual(errors, []);
    await page.close();
  });
}
const press = (page, name) => page.getByRole('button', { name, exact: true }).first().click();
const tab = (page, name) => page.getByRole('tab', { name }).click();
const big = (page) => page.locator('.big').innerText();
const rows = (page) => page.locator('.table tbody tr').allInnerTexts();
async function open(page, files) { const [picker] = await Promise.all([page.waitForEvent('filechooser'), press(page, (await page.locator('.start').count()) ? 'Open files' : 'Open')]); await picker.setFiles(files); }
async function download(page, act, name) { const [d] = await Promise.all([page.waitForEvent('download'), act()]); const file = join(out, name); await d.saveAs(file); return file; }

/** Where a time falls on the chart, in page pixels. The demo runs for just under 12 minutes. */
async function ruler(page) {
  const box = await page.locator('#chart').boundingBox(), left = 54, right = 14;
  return { box, x: (t) => box.x + left + (t / 11.996) * (box.width - left - right) };
}

check('dragging a baseline handle changes the amount, and undo restores it exactly', '#demo', async (page) => {
  const { box, x } = await ruler(page), first = await big(page);
  const [start] = (await page.locator('.facts').first().innerText()).match(/([\d.]+) to ([\d.]+)/).slice(1).map(Number);
  let held = false;
  for (let y = box.y + box.height - 36; y > box.y + box.height - 75 && !held; y -= 4) {
    await page.mouse.move(x(start), y);
    held = (await page.locator('#chart').evaluate((c) => c.style.cursor)) === 'ew-resize';
    if (held) { await page.mouse.down(); await page.mouse.move(x(8.35), y, { steps: 6 }); await page.mouse.up(); }
  }
  assert.ok(held, 'the handle can be grabbed');
  assert.notEqual(await big(page), first);
  await page.keyboard.press('ControlOrMeta+z');
  assert.equal(await big(page), first);
});

check('splitting, drawing and naming a peak', '#demo', async (page) => {
  const { box, x } = await ruler(page);
  await page.keyboard.press('s'); await page.mouse.click(x(8.453), box.y + box.height / 2);
  assert.equal(await page.getByText('by hand').count(), 2);
  await page.keyboard.press('ControlOrMeta+z');
  await page.keyboard.press('i'); await page.mouse.move(x(9.3), box.y + 100); await page.mouse.down(); await page.mouse.move(x(9.95), box.y + 100, { steps: 5 }); await page.mouse.up();
  assert.equal(await page.getByText('MM, by hand').count(), 1);
  await press(page, 'Name this peak'); await page.keyboard.type('Trigonelline'); await page.keyboard.press('Enter');
  assert.equal(await page.locator('.table').getByText('Trigonelline').count(), 1);
});

check('screen, spreadsheet export and command line give the same number', '#demo', async (page) => {
  const project = await download(page, () => press(page, 'Save'), 'demo.isocratic');
  await tab(page, 'Results');
  const csv = readFileSync(await download(page, () => press(page, 'Export CSV'), 'demo.csv'), 'utf8').split('\n').slice(1).map((l) => l.split(','));
  const run = JSON.parse(cli('process', project, '--json')).runs[8], caffeine = csv.find((r) => r[1].includes('Filter') && r[3] === 'Caffeine');
  assert.equal(+caffeine[8], run.amounts[3].amount);
  assert.match(cli('verify', project), /intact|unbroken|sound/i);
});

check('a saved project reopens the same, and a changed audit trail is reported', '#demo', async (page) => {
  await page.keyboard.press('Delete');
  const project = await download(page, () => press(page, 'Save'), 'saved.isocratic'), list = await rows(page);
  const other = await browser.newPage(); await other.goto(page.url().split('#')[0]);
  await open(other, project); await other.locator('.run').nth(8).click();
  assert.deepEqual(await rows(other), list);
  assert.match(await other.locator('.foot').innerText(), /saved/);
  const data = JSON.parse(readFileSync(project)); data.trail[0].entry.who = 'Someone else';
  const bad = join(out, 'bad.isocratic'); writeFileSync(bad, JSON.stringify(data));
  await open(other, bad);
  assert.match(await other.locator('.toast').innerText(), /altered at entry 1/);
  const quiet = JSON.parse(readFileSync(project)); quiet.runs.find((r) => r.role === 'standard').amount = 999;
  const sly = join(out, 'sly.isocratic'); writeFileSync(sly, JSON.stringify(quiet));
  await open(other, sly);
  await other.getByText(/changed outside Isocratic/).first().waitFor();
  assert.throws(() => cli('verify', sly), /changed outside Isocratic/);
  // Saving it again must not make it look clean.
  const again = await download(other, () => press(other, 'Save'), 'again.isocratic');
  assert.match(JSON.parse(cli('verify', again, '--json')).earlier_problems[0], /changed outside Isocratic/);
  await other.close();
});

check('unsaved work is never thrown away without asking', '#demo', async (page) => {
  await page.keyboard.press('Delete');
  const list = await rows(page), again = async () => { await page.keyboard.press('ControlOrMeta+k'); await page.keyboard.type('open the demo'); await page.keyboard.press('Enter'); await page.getByRole('alertdialog').waitFor(); };
  await again(); await page.keyboard.press('Escape');
  assert.deepEqual(await rows(page), list);
  await again(); await press(page, 'Keep working');
  assert.deepEqual(await rows(page), list);
  await again(); await download(page, () => press(page.getByRole('alertdialog'), 'Save'), 'kept.isocratic');
  await page.waitForFunction((n) => document.querySelectorAll('.table tbody tr').length > n, list.length);
  await page.keyboard.press('Delete'); await again(); await press(page, 'Don’t save');
  await page.waitForFunction((n) => document.querySelectorAll('.table tbody tr').length > n, list.length);
});

check('fitted curves replace the cut, one hand edit stays quick', '#demo', async (page) => {
  await tab(page, 'Method'); await press(page, 'Fit'); await tab(page, 'Review');
  assert.equal(await page.locator('.table tbody').getByText('Fit', { exact: true }).count(), 3);
  const time = await page.evaluate(() => { const t = performance.now(); [...document.querySelectorAll('.bar button')].find((b) => b.textContent === 'Remove').click(); return performance.now() - t; });
  assert.ok(time < 150, `${time} ms`);
});

check('a real instrument export opens with the instrument’s own numbers beside ours', '', async (page) => {
  await open(page, at('crates/core/tests/fixtures/agilent_hplc.cdf')); await page.waitForSelector('#chart');
  await page.locator('.table tbody tr').first().click();
  assert.match(await page.locator('.info').innerText(), /Instrument software/);
});

check('the figure and the report are drawn', '#demo', async (page) => {
  await page.evaluate(() => { window.print = () => {}; });
  const svg = readFileSync(await download(page, () => press(page, 'Save figure'), 'figure.svg'), 'utf8');
  assert.match(svg, /^<svg[\s\S]*Caffeine[\s\S]*<\/svg>\s*$/);
  await press(page, 'Report');
  assert.equal(await page.locator('#report .leaf').count(), 1 + (await page.locator('.run').count()));
});

check('every page opens, in light and dark', '#demo', async (page) => {
  for (const scheme of ['light', 'dark']) {
    await page.evaluate((s) => { document.documentElement.dataset.theme = s; }, scheme);
    for (const name of ['Calibration', 'Results', 'Checks', 'Method', 'Audit trail', 'Review']) { await tab(page, name); assert.ok((await page.locator('.main').innerText()).length > 20, name); }
  }
});

check('nothing scrolls sideways on a phone', '#demo', async (page) => {
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
}, { width: 390, height: 844 });

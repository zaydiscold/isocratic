// Drives the finished single-file app in a real browser, the way a person would.
// Uses only the built-in demo, files written here, and the public ones under crates/core/tests/fixtures.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, before, describe, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';

const at = (path) => fileURLToPath(new URL(`../../../${path}`, import.meta.url));
const cli = (...args) => execFileSync(at('target/release/isocratic'), args, { maxBuffer: 1e9 }).toString();
const out = mkdtempSync(join(tmpdir(), 'isocratic-'));
const REAL = at('crates/core/tests/fixtures/agilent_hplc.cdf');
let browser;
before(async () => { browser = await chromium.launch(); });
after(() => browser.close());

/** Runs one check on a fresh page and fails it if the page reported any error. */
function check(name, hash, run, viewport = { width: 1440, height: 900 }) {
  test(name, async () => {
    const context = await browser.newContext({ viewport, acceptDownloads: true }), page = await context.newPage(), errors = [];
    page.setDefaultTimeout(8000);
    page.on('pageerror', (e) => errors.push(e.message));
    page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
    await page.goto(`file://${at('dist/isocratic.html')}${hash}`);
    await page.waitForSelector(hash ? '#chart' : '.start');
    await run(page);
    assert.deepEqual(errors, []);
    await context.close();
  });
}
const press = (page, name) => page.getByRole('button', { name, exact: true }).first().click();
const tab = (page, name) => page.getByRole('navigation').getByRole('button', { name }).click();
const pick = async (page, label, choice) => { await press(page, label); await page.getByRole('menuitem', { name: choice }).click(); };
const command = async (page, text) => { await page.keyboard.press('ControlOrMeta+k'); await page.keyboard.type(text); await page.keyboard.press('Enter'); };
const undo = (page) => page.keyboard.press('ControlOrMeta+z');
const big = (page) => page.locator('.big').innerText();
const rows = (page) => page.locator('.table tbody tr').allInnerTexts();
const toast = (page) => page.locator('.toast').innerText();
const cell = (page, column, row) => page.getByLabel(`${column}, row ${row}`, { exact: true });
const type = async (box, text) => { await box.fill(text); await box.press('Tab'); };
async function open(page, files) { const [picker] = await Promise.all([page.waitForEvent('filechooser'), press(page, (await page.locator('.start').count()) ? 'Open files' : 'Open')]); await picker.setFiles(files); }
async function download(page, act, name) { const [d] = await Promise.all([page.waitForEvent('download'), act()]); const file = join(out, name); await d.saveAs(file); return file; }
const save = (page, name) => download(page, () => press(page, 'Save'), name);
/** A result as the Results page shows it: one row of the table, by sample. */
const amounts = async (page, sample) => { await tab(page, 'Results'); return page.locator('.page tbody tr', { hasText: sample }).first().locator('td').allInnerTexts(); };
const table = (file) => { const [head, ...body] = readFileSync(file, 'utf8').replace(/^\ufeff/, '').split('\r\n').map((l) => l.split(',')); return body.map((r) => Object.fromEntries(head.map((h, i) => [h, r[i]]))); };

/** Where a time falls on the chart, in page pixels. The demo runs for just under 12 minutes. */
async function ruler(page) {
  const box = await page.locator('#chart').boundingBox(), left = 58, right = 14;
  return { box, x: (t) => box.x + left + (t / 11.996) * (box.width - left - right) };
}
/** Writes a run as text: bells of [time, height] in a little noise, five points a second. */
function trace(name, peaks, head = 'Time (min),mAU', scale = 1) {
  let r = 7, text = `${head}\n`;
  for (let i = 0; i < 3000; i++) { const t = i / 300; r = (r * 48271) % 2147483647; text += `${(t * scale).toFixed(5)},${(peaks.reduce((v, [c, h]) => v + h * Math.exp(-0.5 * ((t - c) / 0.05) ** 2), 0) + (r / 2147483647 - 0.5) * 0.02).toFixed(5)}\n`; }
  const file = join(out, name); writeFileSync(file, text); return file;
}

describe('the app', { concurrency: 5 }, () => {

// Peaks -----------------------------------------------------------------

check('dragging a baseline handle changes the amount, and undo restores it exactly', '#demo', async (page) => {
  const { box, x } = await ruler(page), first = await big(page);
  const [start] = (await page.locator('.info').innerText()).match(/([\d.]+) to ([\d.]+)/).slice(1).map(Number);
  let held = false;
  for (let y = box.y + box.height - 30; y > box.y + box.height - 80 && !held; y -= 4) {
    await page.mouse.move(x(start), y);
    held = (await page.locator('#chart').evaluate((c) => c.style.cursor)) === 'ew-resize';
    if (held) { await page.mouse.down(); await page.mouse.move(x(8.35), y, { steps: 6 }); await page.mouse.up(); }
  }
  assert.ok(held, 'the handle can be grabbed');
  assert.notEqual(await big(page), first);
  assert.match(await page.locator('.run[aria-current="true"]').innerText(), /1 hand edit/);
  await undo(page);
  assert.equal(await big(page), first);
});

check('splitting, drawing and naming a peak', '#demo', async (page) => {
  const { box, x } = await ruler(page);
  await page.keyboard.press('s'); await page.mouse.click(x(8.453), box.y + box.height / 2);
  assert.equal(await page.locator('.table').getByText('by hand').count(), 2);
  await undo(page);
  await page.keyboard.press('i'); await page.mouse.move(x(9.3), box.y + 100); await page.mouse.down(); await page.mouse.move(x(9.95), box.y + 100, { steps: 5 }); await page.mouse.up();
  assert.equal(await page.locator('.table').getByText('By hand').count(), 1);
  await press(page, 'Name this peak'); await page.keyboard.type('Trigonelline'); await page.keyboard.press('Enter');
  assert.equal(await page.locator('.table').getByText('Trigonelline').count(), 1);
  // Every other run now looks for it too.
  assert.equal((await amounts(page, 'Green tea')).length, 7);
});

check('a removed peak stays away when the settings change', '#demo', async (page) => {
  const before = (await rows(page)).length;
  await page.keyboard.press('Delete');
  assert.equal((await rows(page)).length, before - 1);
  await tab(page, 'Method'); await type(page.getByLabel('Narrowest peak, width at half height (min)'), '0.1');
  assert.equal((await amounts(page, 'Filter coffee'))[5], 'none');
});

check('merged peaks can be cut or fitted, and one hand edit stays quick', '#demo', async (page) => {
  const fits = () => page.locator('.table tbody').getByText('Fit', { exact: true }).count();
  await tab(page, 'Method'); await press(page, 'Drop line'); await tab(page, 'Review');
  assert.equal(await fits(), 0);
  await tab(page, 'Method'); await press(page, 'Curve fit'); await tab(page, 'Review');
  assert.ok(await fits() >= 2);
  const time = await page.evaluate(() => { const t = performance.now(); [...document.querySelectorAll('.bar button')].find((b) => b.textContent === 'Remove').click(); return performance.now() - t; });
  assert.ok(time < 300, `${time} ms`);
});

check('the keyboard alone walks through peaks and runs', '#demo', async (page) => {
  const row = () => page.locator('.table tr[aria-selected="true"]').innerText();
  await page.locator('.table tr[aria-selected="true"]').focus();
  const first = await row();
  await page.keyboard.press('ArrowUp');
  assert.notEqual(await row(), first);
  assert.equal(await page.evaluate(() => document.activeElement.getAttribute('aria-selected')), 'true', 'focus moves along');
  await page.keyboard.press('ArrowDown'); assert.equal(await row(), first);
  await page.evaluate(() => document.activeElement.blur());
  await page.keyboard.press('ArrowDown');
  assert.match(await page.locator('.run[aria-current="true"]').innerText(), /Decaf/);
  assert.match(await page.locator('#said').innerText(), /Caffeine, [\d.]+ mg\/L/, 'and a screen reader hears where it is');
});

// Sequence --------------------------------------------------------------

check('amounts are typed like in a spreadsheet, and a slip is refused', '#demo', async (page) => {
  await tab(page, 'Sequence');
  const box = cell(page, 'Amount (mg/L)', 2);
  await box.fill('1,5'); await box.press('Enter');
  assert.equal(await box.inputValue(), '1.5');
  assert.equal(await page.evaluate(() => document.activeElement.getAttribute('aria-label')), 'Amount (mg/L), row 3', 'Enter goes down');
  await type(box, 'lots');
  assert.match(await toast(page), /Amount needs a number, not “lots”/);
  assert.equal(await box.inputValue(), '1.5');
  await type(cell(page, 'Dilution', 9), '0');
  assert.match(await toast(page), /above 0/);
  const plain = (await amounts(page, 'Filter coffee'))[5];
  await tab(page, 'Sequence'); await type(cell(page, 'Dilution', 9), '10');
  assert.ok(Math.abs((await amounts(page, 'Filter coffee'))[5].replace(',', '') / plain - 10) < 0.01);
});

check('cells pasted from a spreadsheet fill to the right and down', '#demo', async (page) => {
  await tab(page, 'Sequence');
  await cell(page, 'Sample', 9).evaluate((box) => { const d = new DataTransfer(); d.setData('text/plain', 'House blend\tQC\t42\r\n"Decaf, spring"\tsample\t\r\nTea\tnonsense\t7\r\n'); box.dispatchEvent(new ClipboardEvent('paste', { clipboardData: d, bubbles: true, cancelable: true })); });
  assert.equal(await cell(page, 'Sample', 9).inputValue(), 'House blend');
  assert.equal(await cell(page, 'Type', 9).inputValue(), 'check');
  assert.equal(await cell(page, 'Amount (mg/L)', 9).inputValue(), '42');
  assert.equal(await cell(page, 'Sample', 10).inputValue(), 'Decaf, spring');
  assert.match(await toast(page), /8 cells filled.*Row 11: “nonsense” is no sample type/);
  await page.evaluate(() => document.activeElement.blur()); await undo(page);
  assert.equal(await cell(page, 'Sample', 9).inputValue(), 'Filter coffee', 'one undo takes back the whole paste');
});

check('several runs change together, and removed runs come back', '#demo', async (page) => {
  await tab(page, 'Sequence');
  await page.getByLabel('Select row 9').click(); await page.getByLabel('Select row 11').click({ modifiers: ['Shift'] });
  await page.getByText('3 selected').waitFor();
  await page.getByLabel('Set type of selected runs').selectOption('blank');
  for (const n of [9, 10, 11]) assert.equal(await cell(page, 'Type', n).inputValue(), 'blank');
  await press(page, 'Remove');
  assert.equal(await page.locator('.grid tbody tr').count(), 11);
  await page.locator('.toast').getByRole('button', { name: 'Undo' }).click();
  assert.equal(await page.locator('.grid tbody tr').count(), 14);
  await page.getByLabel('Select every run').click(); if (await page.getByText('14 selected').count() === 0) await page.getByLabel('Select every run').click();
  await press(page, 'Remove'); await page.waitForSelector('.start');
  await page.locator('.toast').getByRole('button', { name: 'Undo' }).click();
  assert.equal(await page.locator('.grid tbody tr').count(), 14, 'even the last one');
});

check('amounts come from file names, more files join, and undo takes them out', '', async (page) => {
  const files = [1, 5, 10].map((a) => trace(`std_${a}ugmL.csv`, [[3, a * 10], [6, a * 4]]));
  await open(page, files); await page.waitForSelector('#chart');
  assert.match(await toast(page), /amounts of 3 standards and checks came from the names/);
  await page.locator('.table tbody tr').first().click(); await press(page, 'Name this peak'); await page.keyboard.type('Rutin'); await page.keyboard.press('Enter');
  await open(page, [trace('tablet 200 mg.csv', [[3, 70], [6, 1]])]); await page.locator('.run').nth(3).waitFor();
  const [, kind, found] = await amounts(page, 'tablet');
  assert.equal(kind, 'Sample'); assert.ok(Math.abs(found - 7) < 0.02, found);
  await open(page, [files[0]]); await page.getByText(/already open/).waitFor();
  assert.equal(await page.locator('.run').count(), 4);
  await undo(page); assert.equal(await page.locator('.run').count(), 3);
  await page.keyboard.press('ControlOrMeta+Shift+z'); assert.equal(await page.locator('.run').count(), 4);
});

check('a trace of unknown time unit is read as asked, and stays so in the project', '', async (page) => {
  await open(page, trace('plain.csv', [[3, 40], [6, 20]], 'time,signal')); await page.waitForSelector('#chart');
  assert.match(await page.locator('.info').innerText(), /Times are in/);
  const first = () => page.locator('.table tbody tr').first().locator('td').nth(1).innerText();
  assert.equal(await first(), '3.000');
  await page.locator('.table tbody tr').nth(1).click(); await page.keyboard.press('Delete');
  await press(page, 'Seconds');
  assert.equal(await first(), '0.050');
  assert.equal((await rows(page)).length, 1, 'the hand edit moved along with the clock');
  const project = await save(page, 'seconds.isocratic');
  assert.ok(Math.abs(JSON.parse(cli('process', project, '--json')).runs[0].peaks[0].retention_min - 0.05) < 1e-4);
  await undo(page); assert.equal(await first(), '3.000');
});

check('compounds are found in a run that came late, unless the windows are told to stay', '', async (page) => {
  await open(page, [trace('tea 1.csv', [[3, 40], [6, 20]]), trace('tea 2.csv', [[3.3, 40], [6.3, 20]])]); await page.waitForSelector('#chart');
  for (const [k, name] of ['Rutin', 'Quercetin'].entries()) { await page.locator('.table tbody tr').nth(k).click(); await press(page, 'Name this peak'); await page.keyboard.type(name); await page.keyboard.press('Enter'); }
  await page.locator('.run').nth(1).click();
  assert.equal(await page.locator('.table').getByText('Rutin').count(), 1);
  assert.match(await page.locator('.info').innerText(), /Peaks come 0\.30 min later than the method says/);
  await tab(page, 'Method'); await press(page, 'Windows stay');
  assert.deepEqual((await amounts(page, 'tea 2')).slice(2), ['none', 'none']);
});

// Calibration and results -------------------------------------------------

check('a standard that was left out stays out when its compound gets a new name', '#demo', async (page) => {
  await tab(page, 'Calibration');
  const box = page.getByLabel('Use Standard 50 mg per L for Caffeine'); await box.uncheck();
  assert.equal(await box.isChecked(), false);
  await tab(page, 'Method'); await type(page.getByLabel('Name of Caffeine'), 'Koffein');
  await tab(page, 'Calibration');
  assert.equal(await page.getByLabel('Use Standard 50 mg per L for Koffein').isChecked(), false);
  assert.equal(await page.getByLabel('Use Standard 50 mg per L for Catechin').isChecked(), true);
});

check('an internal standard divides every response', '#demo', async (page) => {
  await tab(page, 'Calibration'); await page.getByLabel('Internal standard').selectOption('Catechin');
  assert.match(await page.locator('.cards').innerText(), /divided by its area in the same run/);
  assert.equal((await amounts(page, 'Standard 10 mg'))[4], 'int. std.');
});

check('screen, spreadsheet and command line give the same number', '#demo', async (page) => {
  const project = await save(page, 'demo.isocratic');
  await tab(page, 'Results');
  const file = await download(page, () => pick(page, 'Export', 'Every peak as CSV'), 'demo.csv'), caffeine = table(file).find((r) => r.Sample === 'Filter coffee' && r.Compound === 'Caffeine');
  const run = JSON.parse(cli('process', project, '--json')).runs[8];
  assert.equal(+caffeine['Amount (mg/L)'], run.amounts[3].amount);
  assert.equal(+caffeine.Area, run.peaks[run.amounts[3].peak].area);
  assert.equal((await amounts(page, 'Filter coffee'))[5], run.amounts[3].amount.toFixed(2));
  assert.match(cli('verify', project), /intact|unbroken|sound/i);
});

check('a name that looks like a formula leaves as text', '#demo', async (page) => {
  await tab(page, 'Sequence'); await type(cell(page, 'Sample', 9), '=HYPERLINK("x")');
  await tab(page, 'Results');
  assert.match(readFileSync(await download(page, () => pick(page, 'Export', 'Amounts as CSV'), 'formula.csv'), 'utf8'), /\r\n"'=HYPERLINK\(""x""\)",Sample/);
});

check('chosen runs are drawn over each other and told apart', '#demo', async (page) => {
  await page.locator('.run').nth(10).click({ modifiers: ['ControlOrMeta'] }); await page.locator('.run').nth(11).click({ modifiers: ['ControlOrMeta'] });
  assert.match(await page.locator('.bar h1').innerText(), /3 runs/);
  assert.equal(new Set(await page.locator('.run .chip').evaluateAll((c) => c.map((x) => x.style.background))).size, 3);
  await page.getByText('3 chosen, clear').click();
  assert.match(await page.locator('.bar h1').innerText(), /All runs/);
});

check('a real instrument file agrees with the instrument on its own baseline', '', async (page) => {
  await open(page, REAL); await page.waitForSelector('#chart');
  await page.locator('.table tbody tr').first().click();
  assert.match(await page.locator('.info').innerText(), /Instrument software/);
  await press(page, 'Compare every peak');
  assert.match(await page.locator('.tiles').innerText(), /On their baseline\s+under 0\.001%/);
});

// Files -----------------------------------------------------------------

check('a saved project reopens the same, and a changed one is reported', '#demo', async (page) => {
  await page.keyboard.press('Delete');
  const project = await save(page, 'saved.isocratic'), list = await rows(page);
  const other = await page.context().newPage(); await other.goto(page.url().split('#')[0]); await other.waitForSelector('.start');
  await open(other, project); await other.locator('.run').nth(8).click();
  assert.deepEqual(await rows(other), list);
  assert.doesNotMatch(await other.locator('.foot').innerText(), /not saved/);
  const data = JSON.parse(readFileSync(project)); data.trail[0].entry.who = 'Someone else';
  const bad = join(out, 'bad.isocratic'); writeFileSync(bad, JSON.stringify(data));
  await open(other, bad);
  await other.locator('.toast', { hasText: /altered at entry 1/ }).waitFor();
  const quiet = JSON.parse(readFileSync(project)); quiet.runs.find((r) => r.role === 'standard').amount = 999;
  const sly = join(out, 'sly.isocratic'); writeFileSync(sly, JSON.stringify(quiet));
  await open(other, sly); if (await other.getByRole('alertdialog').count()) await press(other, 'Don’t save');
  await other.getByText(/changed outside Isocratic/).first().waitFor();
  assert.throws(() => cli('verify', sly), /changed outside Isocratic/);
  // Saving it again must not make it look clean.
  const again = await save(other, 'again.isocratic');
  assert.match(JSON.parse(cli('verify', again, '--json')).earlier_problems[0], /changed outside Isocratic/);
});

check('a project that cannot be read leaves the open one alone', '#demo', async (page) => {
  const list = await rows(page), data = JSON.parse(readFileSync(await save(page, 'whole.isocratic')));
  const broken = async (name, change) => { const d = structuredClone(data); change(d); const f = join(out, name); writeFileSync(f, JSON.stringify(d)); await open(page, f); await page.locator('.toast', { hasText: name }).waitFor(); assert.deepEqual(await rows(page), list); };
  await broken('letters.isocratic', (d) => { d.method.integration.slope = 'steep'; });
  await broken('empty.isocratic', (d) => { delete d.runs[0].demo; });
  await broken('other.isocratic', (d) => { d.format = 'something'; });
  await undo(page);
});

check('a method moves to another sequence', '#demo', async (page) => {
  await tab(page, 'Method'); await type(page.getByLabel('Resolution at least'), '3');
  const file = await download(page, () => press(page, 'Save method'), 'coffee.isomethod');
  const kept = JSON.parse(readFileSync(file)); assert.equal(kept.method.limits.min_resolution, 3); assert.equal(kept.runs, undefined);
  writeFileSync(file, readFileSync(file, 'utf8').replace('"method": {', '"method": { "__proto__": { "polluted": 1 },'));
  await undo(page); await page.keyboard.press('Escape');
  const [picker] = await Promise.all([page.waitForEvent('filechooser'), press(page, 'Load method')]); await picker.setFiles(file);
  await page.getByText('Method coffee is in use').waitFor();
  assert.equal(await page.getByLabel('Resolution at least').inputValue(), '3');
  assert.equal(await page.evaluate(() => ({}).polluted), undefined);
});

check('unsaved work is never thrown away without asking', '#demo', async (page) => {
  await page.keyboard.press('Delete');
  const list = await rows(page), again = async () => { await command(page, 'open the demo'); await page.getByRole('alertdialog').waitFor(); };
  await again(); await page.keyboard.press('Escape');
  assert.deepEqual(await rows(page), list);
  await again(); await press(page, 'Keep working');
  assert.deepEqual(await rows(page), list);
  await again(); await download(page, () => press(page.getByRole('alertdialog'), 'Save'), 'kept.isocratic');
  await page.waitForFunction((n) => document.querySelectorAll('.table tbody tr').length > n, list.length);
  await page.keyboard.press('Delete'); await again(); await press(page, 'Don’t save');
  await page.waitForFunction((n) => document.querySelectorAll('.table tbody tr').length > n, list.length);
});

check('the figure and the report are drawn', '#demo', async (page) => {
  await page.evaluate(() => { window.print = () => { window.printed = true; }; });
  const svg = readFileSync(await download(page, () => pick(page, 'Figure', 'Save as SVG'), 'figure.svg'), 'utf8');
  assert.match(svg, /^<svg[\s\S]*Caffeine[\s\S]*<\/svg>\s*$/);
  const png = readFileSync(await download(page, () => pick(page, 'Figure', 'Save as PNG'), 'figure.png'));
  assert.deepEqual([png.toString('latin1', 1, 4), png.readUInt32BE(16), png.readUInt32BE(20)], ['PNG', 2880, 1380]);
  await press(page, 'Report'); await page.getByLabel('Every peak of every run').check(); await press(page, 'Continue');
  assert.ok(await page.evaluate(() => window.printed));
  const text = await page.locator('#report').textContent();
  for (const part of ['163 checks passed, 1 failed', 'Checks that failed', 'below lowest standard', 'Straight line, weighted 1/x', 'Chromatograms', 'Method']) assert.ok(text.includes(part), part);
  assert.equal(await page.locator('#report svg').count(), 4 + 14);
});

// Looks -----------------------------------------------------------------

const PAGES = ['Sequence', 'Calibration', 'Results', 'Checks', 'Method', 'Audit trail', 'Review'];
for (const [width, height] of [[1440, 900], [1280, 800], [1024, 768]]) check(`nothing is cut off at ${width} by ${height}, in light and dark`, '#demo', async (page) => {
  for (const scheme of ['light', 'dark']) {
    await page.evaluate((s) => { document.documentElement.dataset.theme = s; }, scheme);
    for (const name of PAGES) {
      await tab(page, name);
      assert.ok((await page.locator('.main').innerText()).length > 20, name);
      const cut = await page.evaluate(() => [...document.querySelectorAll('.top, .bar, .page, .table, .info, .side')].filter((x) => x.scrollWidth > x.clientWidth + 1).map((x) => `${x.className} ${x.scrollWidth} in ${x.clientWidth}`));
      assert.deepEqual(cut, [], name);
    }
  }
}, { width, height });

check('a phone shows every page without scrolling the page sideways', '#demo', async (page) => {
  for (const name of PAGES) { await tab(page, name); assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), name); }
}, { width: 390, height: 844 });
});

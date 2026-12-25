// Drives the finished single-file app in a real browser, the way a person would.
// Uses only the built-in demo, files written here, and the public ones under tests/fixtures.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe } from 'node:test';
import { areas, at, cli, out, REAL, check, press, tab, pick, command, undo, big, rows, toast, cell, type, open, download, save, amounts, table, ruler, trace } from './page.mjs';

describe('the app', { concurrency: 5 }, () => {

// Peaks -----------------------------------------------------------------

check('dragging a baseline handle changes the amount, and undo restores it exactly', '#demo', async (page) => {
  const { box, x } = await ruler(page), first = await big(page);
  const [start] = (await page.locator('.info').innerText()).match(/Baseline\s+([\d.]+) to ([\d.]+)/).slice(1).map(Number);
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

check('runs of different length are each shown whole, and a stretch that was zoomed to stays', '', async (page) => {
  const run = (name, end) => { const f = join(out, name); let text = 'Time (min),mAU\n'; for (let i = 0; i <= end * 100; i++) { const t = i / 100; text += `${t.toFixed(2)},${(80 * Math.exp(-0.5 * ((t - 3) / 0.06) ** 2) + 50 * Math.exp(-0.5 * ((t - end + 2) / 0.06) ** 2) + Math.sin(i * 1.7) * 0.01).toFixed(4)}\n`; } writeFileSync(f, text); return f; };
  await open(page, [run('a-long.csv', 40), run('b-short.csv', 8)]);
  const all = page.getByRole('button', { name: 'Show all', exact: true }), stretch = () => page.locator('.zoom').first().innerText(), go = (n) => page.locator('.run').nth(n).click();
  assert.ok(await all.isDisabled(), 'the long run is shown whole');
  await go(1); assert.ok(await all.isDisabled(), 'and so is the short one');
  await page.locator('.table tbody tr').first().click(); await page.keyboard.press('z');
  const near = await stretch(); await go(0); assert.equal(await stretch(), near);
  // The last peak of the long run lies far beyond the end of the short one.
  await page.locator('.table tbody tr').last().click(); await page.keyboard.press('z'); assert.match(await stretch(), /^3\d/);
  await go(1); assert.ok(await all.isDisabled(), 'not an empty chart');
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
  const fits = () => page.locator('.table tbody').getByText('fitted curve', { exact: true }).count();
  await tab(page, 'Method'); await press(page, 'Drop line'); await tab(page, 'Review');
  assert.equal(await fits(), 0);
  await tab(page, 'Method'); await press(page, 'Curve fit'); await tab(page, 'Review');
  assert.ok(await fits() >= 2);
  // The best of five, because other tests share the processor. The machines that test each push are about half as fast as a laptop.
  const times = [];
  for (let i = 0; i < 5; i++) { times.push(await page.evaluate(() => { const t = performance.now(); [...document.querySelectorAll('.bar button')].find((b) => b.textContent === 'Remove').click(); return performance.now() - t; })); await undo(page); }
  assert.ok(Math.min(...times) < (process.env.CI ? 400 : 200), `${times.map(Math.round)} ms`);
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
  assert.match(kind, /^Sample/); assert.ok(Math.abs(found - 7) < 0.02, found);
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
  assert.equal(+caffeine['Area (mAU × s)'], run.peaks[run.amounts[3].peak - 1].area);
  assert.deepEqual((await amounts(page, 'Filter coffee'))[5].split('\n'), [run.amounts[3].amount.toFixed(2)]);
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
  assert.equal(await page.locator('.run.picked').count(), 3);
  // One run is in ink and the others in grey. The one that is pointed at, in the list or in the chart, turns blue and is named.
  const blue = () => page.locator('#chart').evaluate((c) => { const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 0; i < d.length; i += 4) if (d[i + 3] > 200 && d[i] < 60 && d[i + 1] < 110 && d[i + 2] > 190) n++; return n; });
  await page.mouse.move(5, 5); await page.waitForTimeout(60); assert.equal(await blue(), 0);
  await page.locator('.run').nth(10).hover(); await page.waitForTimeout(60); assert.ok(await blue() > 300, 'its trace is blue');
  await page.mouse.move(5, 5); const b = await page.locator('#chart').boundingBox(); let named = new Set();
  for (let y = 0.1; y < 0.95; y += 0.05) { await page.mouse.move(b.x + b.width * 0.7, b.y + b.height * y); named.add((await page.locator('#read').innerText()).split(/mAU\s+/)[1]); }
  assert.ok(named.has('Black tea') && named.has('Filter coffee'), [...named].join());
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

check('one absurd point is named, and neither hides the peaks nor flattens the picture', '', async (page) => {
  const file = areas('stray.csv', [[4, 900], [6, 300]]), lines = readFileSync(file, 'utf8').split('\n');
  lines[1501] = lines[1501].replace(/,.*/, ',1e300'); writeFileSync(file, lines.join('\n'));
  await open(page, file); await page.waitForSelector('#chart');
  assert.equal((await rows(page)).length, 2);
  assert.match(await page.locator('.info').innerText(), /One reading at 7\.500 min is 1e300.*line between its neighbours/s);
  // The taller peak fills the chart: far up in its column there is ink.
  const ink = () => page.locator('#chart').evaluate((c) => { const d = c.getContext('2d').getImageData(Math.round(c.width * 0.3), Math.round(c.height * 0.2), Math.round(c.width * 0.25), 3).data; let n = 0; for (let i = 3; i < d.length; i += 4) if (d[i] > 60 && d[i - 1] < 200) n++; return n; });
  assert.ok(await ink() > 0, 'the peak reaches up');
});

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

check('everything at once survives saving, and the command line agrees on every amount', '#demo', async (page) => {
  // A new wavelength, weights, brackets, a reference run, a hand edit and a standard left out.
  await page.keyboard.press('Delete');
  await tab(page, 'Spectra'); await page.locator('#wave-box').fill('276'); await page.keyboard.press('Tab'); await press(page, 'Measure at 276 nm');
  // An edit belongs to the wavelength it was made at, so there are two now.
  await tab(page, 'Review'); await page.locator('.table tbody tr').first().click(); await page.keyboard.press('Delete');
  await tab(page, 'Together'); await page.getByLabel('One of the reference runs').click();
  await tab(page, 'Sequence'); await cell(page, 'Type', 14).selectOption('standard');
  await tab(page, 'Calibration'); await page.getByLabel('Bracketing').selectOption('overall'); await page.getByRole('checkbox').first().click();
  await tab(page, 'Sequence'); await press(page, 'Weights and volumes');
  await type(cell(page, 'Weight', 9), '500'); await type(cell(page, 'Volume', 9), '100');
  const first = await save(page, 'all.isocratic'), a = JSON.parse(readFileSync(first));
  assert.match(cli('verify', first), /intact: yes/);
  await tab(page, 'Results');
  const ours = table(await download(page, () => pick(page, 'Export', 'Every peak as CSV'), 'all.csv')).filter((r) => r['Amount (mg/L)']);
  await page.reload(); await page.waitForSelector('#chart'); await open(page, first); await page.waitForSelector('text=all');
  const b = JSON.parse(readFileSync(await save(page, 'all again.isocratic')));
  assert.deepEqual(b.runs, a.runs); assert.deepEqual(b.method, a.method);
  for (const [k, seen] of [['bands', 14], ['edits', 1], ['prep', 1], ['skip', 1]]) assert.equal(a.runs.filter((r) => (Array.isArray(r[k]) ? r[k].length : r[k])).length, seen, k);
  assert.equal(a.runs.filter((r) => Object.values(r.kept).some((k) => JSON.stringify(k).length > 4)).length, 1, 'the edit at the first wavelength');
  assert.ok(a.runs.some((r) => r.reference === true || r.reference === false), 'the reference run');
  const told = JSON.parse(cli('process', first, '--json')).runs.flatMap((r) => r.amounts.filter((x) => x.amount != null).map((x) => x.amount));
  assert.equal(ours.length, told.length); assert.ok(ours.length > 30);
  assert.deepEqual(ours.map((r) => +r['Amount (mg/L)']).sort((x, y) => x - y), told.sort((x, y) => x - y));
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
  assert.equal(await page.locator('#report svg').count(), 4 + 1 + 14); // Curves, all runs together, every run by itself.
});

// Looks -----------------------------------------------------------------

const PAGES = ['Sequence', 'Calibration', 'Results', 'Checks', 'Method', 'Audit trail', 'Review'];
// Letters are wider on many Linux computers, so every size is looked at with a wide font too.
const WIDE = ':root{--font:Verdana,"DejaVu Sans",sans-serif!important}';
const cutOff = (page) => page.evaluate(() => [...document.querySelectorAll('.top, .bar, .page, .table, .info, .side')].filter((x) => x.scrollWidth > x.clientWidth + 1).map((x) => `${x.className} ${x.scrollWidth} in ${x.clientWidth}`));
for (const [width, height] of [[1440, 900], [1280, 800], [1024, 768]]) check(`nothing is cut off at ${width} by ${height}, in light and dark, in narrow and wide letters`, '#demo', async (page) => {
  for (const scheme of ['light', 'dark']) {
    await page.evaluate((s) => { document.documentElement.dataset.theme = s; }, scheme);
    if (scheme === 'dark') await page.addStyleTag({ content: WIDE });
    for (const name of PAGES) {
      await tab(page, name);
      assert.ok((await page.locator('.main').innerText()).length > 20, name);
      assert.deepEqual(await cutOff(page), [], `${name}, ${scheme}`);
    }
  }
}, { width, height });

for (const width of [1440, 1280, 1024]) check(`every tab is in sight at ${width}, in narrow and wide letters`, '#demo', async (page) => {
  const hidden = () => page.locator('.tabs').evaluate((t) => t.scrollWidth - t.clientWidth);
  assert.equal(await hidden(), 0); await page.addStyleTag({ content: WIDE }); await tab(page, 'Results'); assert.equal(await hidden(), 0);
}, { width, height: 768 });

check('on a small screen the whole chart and the peak table can be seen', '#demo', async (page) => {
  const low = (sel) => page.locator(sel).evaluate((e) => Math.round(e.getBoundingClientRect().bottom)), end = () => low('.main');
  assert.ok(await low('.chart') <= await end() && await low('.table') <= await end(), `the table ends at ${await low('.table')}, the page part at ${await end()}`);
  // In a very small window it takes a scroll, and the tabs that do not fit scroll as well.
  await page.setViewportSize({ width: 740, height: 540 }); await page.addStyleTag({ content: WIDE });
  await page.locator('.main').evaluate((m) => { m.scrollTop = m.scrollHeight; }); assert.ok(await low('.table') <= await end() + 1);
  await tab(page, 'Audit trail');
  assert.ok(await page.locator('.tabs [aria-current]').evaluate((t) => { const a = t.getBoundingClientRect(), b = t.parentElement.getBoundingClientRect(); return a.left >= b.left - 1 && a.right <= b.right + 1; }), 'the chosen tab is in sight');
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
}, { width: 1024, height: 768 });

check('a phone shows every page without scrolling the page sideways', '#demo', async (page) => {
  for (const name of PAGES) { await tab(page, name); assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), name); }
}, { width: 390, height: 844 });
});

// Two detector channels, one with a different response in the sample so the chosen channel changes the amount.
let folded = 0;
const twoSignals = (name, uv280) => {
  const file = join(out, name); let text = 'Time (min),UV 254 nm (mAU),UV 280 nm (mAU)\n';
  for (let i = 0; i <= 1200; i++) { const t = i / 200, peak = (h) => h * Math.exp(-0.5 * ((t - 3) / 0.05) ** 2); text += `${t.toFixed(3)},${peak(100).toFixed(6)},${peak(uv280).toFixed(6)}\n`; }
  writeFileSync(file, text); return file;
};
const signalProject = (signal) => {
  const name = `channels ${++folded}`, std = twoSignals(`${name} std.csv`, 100), unknown = twoSignals(`${name} unknown.csv`, 400);
  const plan = join(out, `${name}.json`), packed = join(out, `${name}.isocratic`);
  writeFileSync(plan, JSON.stringify({ format: 'isocratic-project', version: 1, name, method: { compounds: [{ name: 'A', retention_min: 3 }], calibration: { curve: 'one_point', unit: 'mg/L' } }, runs: [
    { file: std, sample: 'std', role: 'standard', amount: 10, signal },
    { file: unknown, sample: 'unknown', signal },
  ] }));
  cli('save', plan, packed);
  return packed;
};

check('a project signal written as text opens the channel the engine means, and saving keeps it', '', async (page) => {
  const project = signalProject('1');
  await open(page, project); await page.waitForSelector('#chart');
  await page.locator('.run').nth(1).click();
  assert.match(await page.locator('.info').innerText(), /Detector\s+UV 280 nm/);
  assert.match((await amounts(page, 'unknown')).join(' '), /40(\.0+)?/);
  const saved = await save(page, 'signal text.isocratic'), data = JSON.parse(readFileSync(saved, 'utf8'));
  assert.deepEqual(data.runs.map((r) => r.signal), [1, 1]);
  const out = JSON.parse(cli('process', saved, '--json'));
  assert.ok(Math.abs(out.runs[1].amounts[0].amount - 40) < 0.5, String(out.runs[1].amounts[0].amount));
});

check('a project naming a channel it does not have is refused with the channels it has', '', async (page) => {
  const good = signalProject('1'), bad = join(out, 'missing channel.isocratic'), data = JSON.parse(readFileSync(good, 'utf8'));
  for (const r of data.runs) r.signal = '9';
  writeFileSync(bad, JSON.stringify(data));
  await open(page, good); await page.waitForSelector('#chart');
  const before = await rows(page);
  await open(page, bad);
  await page.locator('.toast', { hasText: /has no signal/ }).waitFor();
  const message = await toast(page);
  assert.match(message, /has no signal “9”/);
  assert.match(message, /0 \(UV 254 nm\), 1 \(UV 280 nm\)/);
  assert.deepEqual(await rows(page), before);
});

// A run may name the run that is taken off it as its blank. The page keeps that through opening, sorting, taking out,
// undoing, reading times anew and saving, and works out the amounts the command line gives.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { areas, check, open, out, press, save, tab, toast, undo } from './page.mjs';

// The command line built here: that of 1.0 knows no blank of a run. It is built where nobody did yet.
const ROOT = join(import.meta.dirname, '../../../../..'), CLI = join(ROOT, 'target/bin/isocratic');
const program = (...args) => {
  if (!existsSync(CLI)) execFileSync('blood', ['build', 'iso.cli.main', '-o', 'target/bin/isocratic'], { cwd: ROOT, stdio: 'ignore' });
  try { return JSON.parse(execFileSync(CLI, args, { maxBuffer: 1e9 })); } catch (e) { if (e.status !== 3) throw e; return JSON.parse(e.stdout); }
};
const amountsOf = (file) => Object.fromEntries(program('process', file, '--json').runs.map((r) => [r.file, r.amounts[0].amount]));
const FILES = [['Std.csv', [[2, 100]], { role: 'standard', amount: 10 }], ['Tea.csv', [[2, 60]], { blank: 4 }], ['Coffee.csv', [[2, 60]], { blank: 0 }], ['Solvent.csv', [[2, 20]], { role: 'blank' }], ['Milk.csv', [[2, 60]], {}]];
const project = (name, change = () => {}, head) => {
  const p = { format: 'isocratic-project', version: 1, name, method: { compounds: [{ name: 'A', retention_min: 2 }], calibration: { curve: 'one_point' } }, trail: [], runs: FILES.map(([file, peaks, more]) => { let text = readFileSync(areas(file, peaks), 'utf8'); if (head) text = text.replace('Time (min)', head); return { file, data: Buffer.from(text).toString('base64'), ...more }; }) };
  change(p); const path = join(out, `${name}.isocratic`); writeFileSync(path, JSON.stringify(p)); return path;
};
/** Each run by its file, with the file of its own blank, 0 for none, and nothing where it names none. */
const blanks = (file) => { const { runs } = JSON.parse(readFileSync(file, 'utf8')); return Object.fromEntries(runs.map((r) => [r.file, r.blank ? runs[r.blank - 1].file : r.blank])); };
const NAMED = { 'Std.csv': undefined, 'Tea.csv': 'Solvent.csv', 'Coffee.csv': 0, 'Solvent.csv': undefined, 'Milk.csv': undefined };
const shown = async (page) => { await tab(page, 'Results'); const all = await page.locator('.page tbody tr').allInnerTexts(); await tab(page, 'Review'); return Object.fromEntries(all.map((t) => t.split(/\s*\t\s*|\n/)).map((c) => [c[0].trim(), c.slice(1).find((x) => /^\d/.test(x.trim()))?.trim()])); };
const opened = async (page, file) => { await open(page, [file]); await page.waitForSelector('#chart'); };

check('a run keeps its own blank, and its amounts are those of the command line', '', async (page) => {
  const file = project('own'), was = amountsOf(file);
  assert.ok(Math.abs(was['Tea.csv'] - 4) < 0.05 && Math.abs(was['Coffee.csv'] - 6) < 0.05 && Math.abs(was['Milk.csv'] - 6) < 0.05, JSON.stringify(was));
  await opened(page, file); const first = await shown(page);
  for (const name of ['Tea', 'Coffee', 'Milk']) assert.ok(Math.abs(Number(first[name]) - was[`${name}.csv`]) < 0.005, `${name}: ${first[name]} here, ${was[`${name}.csv`]} there`);
  const saved = await save(page, 'own again.isocratic'); assert.deepEqual(blanks(saved), NAMED); assert.deepEqual(amountsOf(saved), was);
});

check('a run keeps its own blank when the runs are sorted, and says so when the blank is taken out', '', async (page) => {
  const file = project('moved'), was = amountsOf(file); await opened(page, file); const first = await shown(page);
  await tab(page, 'Sequence'); await page.getByLabel('Sort runs').selectOption('name');
  const sorted = await save(page, 'sorted.isocratic'); assert.notDeepEqual(JSON.parse(readFileSync(sorted, 'utf8')).runs.map((r) => r.file), FILES.map((f) => f[0]));
  assert.deepEqual(blanks(sorted), NAMED); assert.deepEqual(amountsOf(sorted), was);
  await page.getByLabel('Select row 3').check(); await press(page, 'Remove');
  assert.match(await toast(page), /Solvent removed\. No blank of its own any more: Tea\.csv/);
  assert.equal((await shown(page)).Tea, first.Milk); await undo(page); assert.equal((await shown(page)).Tea, first.Tea);
  const back = await save(page, 'back.isocratic'); assert.deepEqual(blanks(back), NAMED); assert.deepEqual(amountsOf(back), was);
});

check('a run keeps its own blank when times are read anew', '', async (page) => {
  await opened(page, project('times', undefined, 'Time')); const first = await shown(page);
  await press(page, 'Seconds'); await page.waitForTimeout(200); const saved = await save(page, 'seconds.isocratic'); assert.deepEqual(blanks(saved), NAMED);
  await undo(page); assert.deepEqual(await shown(page), first); assert.deepEqual(blanks(await save(page, 'minutes.isocratic')), NAMED);
});

check('a blank that is no run of the project is refused, and what is open stays', '', async (page) => {
  await opened(page, project('stays')); const was = await page.locator('.run').allInnerTexts(); assert.equal(was.length, 5);
  await open(page, [project('far', (p) => { p.runs[1].blank = 9; })]);
  await page.getByText('run 2 names run 9 as its blank, and the project has 5 runs').waitFor(); assert.deepEqual(await page.locator('.run').allInnerTexts(), was);
});

check('a blank is given in the table by name, by row and for many, and what it cannot be is said', '', async (page) => {
  const file = project('typed', (p) => { for (const r of p.runs) delete r.blank; }); await opened(page, file); const first = await shown(page);
  await tab(page, 'Sequence'); assert.equal(await page.getByLabel(/^Own blank/).count(), 0);
  await page.getByLabel('Select row 2').check(); await page.getByLabel('Set more of selected runs').selectOption('blank');
  await page.locator('dialog input, .veil input').first().fill('solvent'); await page.keyboard.press('Enter');
  const cell = (n) => page.getByLabel(`Own blank, row ${n}`, { exact: true });
  await cell(2).waitFor(); assert.equal(await cell(2).inputValue(), 'Solvent'); assert.equal(await cell(3).inputValue(), '');
  await cell(5).fill('4'); await cell(5).press('Tab'); assert.equal(await cell(5).inputValue(), 'Solvent');
  await cell(3).fill('none'); await cell(3).press('Tab');
  await cell(1).fill('1'); await cell(1).press('Tab'); assert.match(await toast(page), /cannot be its own blank/); assert.equal(await cell(1).inputValue(), '');
  await cell(1).fill('Water'); await cell(1).press('Tab'); assert.match(await toast(page), /No run is called “Water”/);
  const saved = await save(page, 'typed again.isocratic'); assert.deepEqual(blanks(saved), { ...NAMED, 'Milk.csv': 'Solvent.csv' });
  const all = await shown(page), was = amountsOf(saved); assert.notEqual(all.Milk, first.Milk);
  for (const name of ['Tea', 'Coffee', 'Milk']) assert.ok(Math.abs(Number(all[name]) - was[`${name}.csv`]) < 0.005, name);
  await tab(page, 'Sequence'); await cell(5).fill(''); await cell(5).press('Tab'); assert.equal((await shown(page)).Milk, first.Milk);
});

// Files opened together: a saved project never stands in for the runs beside it without a word, a method
// goes on the runs it lies beside, and runs of one name are told apart by their folders.
import assert from 'node:assert/strict';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { check, open, out, press, save, tab, trace } from './page.mjs';

const folder = async (page, dir) => { const [picker] = await Promise.all([page.waitForEvent('filechooser'), press(page, 'Open folder')]); await picker.setFiles(dir); };
const files = (page) => page.locator('.run').evaluateAll((l) => l.map((b) => b.title.split('\n')[0]));

check('a project beside newer runs is asked about, and a method goes on the runs', '', async (page) => {
  const dir = join(out, 'today'); mkdirSync(dir);
  const old = trace('Lot 1.csv', [[3, 40]]);
  await open(page, [old]); await page.waitForSelector('#chart');
  const project = await save(page, 'yesterday.isocratic');
  writeFileSync(join(dir, 'yesterday.isocratic'), readFileSync(project));
  for (const [n, h] of [['Lot 1.csv', 80], ['Lot 2.csv', 60]]) writeFileSync(join(dir, n), readFileSync(trace(n, [[3, h]])));
  const again = async () => { await page.goto(page.url().split('#')[0]); await page.waitForSelector('.start'); await folder(page, dir); };
  await again(); await press(page, 'The 2 files beside it'); await page.waitForSelector('#chart');
  assert.deepEqual(await files(page), ['Lot 1.csv', 'Lot 2.csv']);
  const area = async () => +(await page.locator('.table tbody tr').first().locator('td').nth(3).innerText()).replace(/[^\d.]/g, '');
  const today = await area();
  await again(); await press(page, 'Project yesterday'); await page.waitForSelector('#chart');
  assert.deepEqual(await files(page), ['Lot 1.csv']); assert.ok(today > 1.8 * (await area()), 'the project holds the old numbers');
  await again(); await press(page, 'Cancel'); assert.equal(await page.locator('.start').count(), 1);
  // A method alone beside the runs is used on them.
  const other = join(out, 'with method'); mkdirSync(other);
  for (const n of ['Lot 1.csv', 'Lot 2.csv']) writeFileSync(join(other, n), readFileSync(join(dir, n)));
  writeFileSync(join(other, 'Release.isomethod'), JSON.stringify({ format: 'isocratic-method', version: 1, name: 'Release', method: { compounds: [{ name: 'API', retention_min: 3, window_min: 0.2 }] } }));
  await page.goto(page.url().split('#')[0]); await page.waitForSelector('.start'); await folder(page, other); await page.waitForSelector('#chart');
  assert.equal((await files(page)).length, 2); assert.match(await page.locator('.table tbody').innerText(), /API/);
});

check('runs of one name keep the name of their folder', '', async (page) => {
  const dir = join(out, 'class'); mkdirSync(dir);
  for (const [i, who] of ['Ada', 'Ben', 'Cleo'].entries()) { mkdirSync(join(dir, who)); writeFileSync(join(dir, who, 'Injection 1.csv'), readFileSync(trace(`Injection 1.csv`, [[3, 40 + 10 * i]]))); }
  await folder(page, dir); await page.waitForSelector('#chart');
  assert.deepEqual(await files(page), ['Ada/Injection 1.csv', 'Ben/Injection 1.csv', 'Cleo/Injection 1.csv']);
  await tab(page, 'Compare');
});

check('the card at the pointer says what the peak comes to, and goes when the pointer leaves', '#demo', async (page) => {
  const box = await page.locator('#chart').boundingBox(), t = +(await page.locator('.table tbody tr').first().locator('td').nth(1).innerText());
  await page.mouse.move(box.x + 58 + (t / 11.996) * (box.width - 72), box.y + box.height / 2);
  const tip = page.locator('#tip'); assert.ok(await tip.isVisible()); assert.match(await tip.innerText(), /Retention[\s\S]*min[\s\S]*Area[\s\S]*%/);
  await page.mouse.move(2, 2); assert.ok(!(await tip.isVisible()));
});

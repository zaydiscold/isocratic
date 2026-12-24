// Weighed standards, bracketing, impurities and content uniformity on the screen, against numbers
// worked out with NumPy (docs/sums.md).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { areas, cell, check, open, press, save, tab, toast, type, undo } from './page.mjs';
import { REFERENCE, assay, drift, impurities, tablets } from './sums.projects.mjs';

const main = (page) => page.locator('.main').innerText();
const line = async (page, sample) => (await page.locator('.page tbody tr', { hasText: sample }).first().locator('td').allInnerTexts()).map((t) => t.replace(/\s+/g, ' ').trim());

check('a weighed standard gives the assay of a tablet, typed cell by cell', '', async (page) => {
  await open(page, [...[3000, 3006, 2991, 3003, 3000].map((a, i) => areas(`std ${i + 1}.csv`, [[4, a]])), areas('tab 1.csv', [[4, 2948]]), areas('tab 2.csv', [[4, 2952]])]);
  await page.locator('.table tbody tr').first().click(); await press(page, 'Name this peak'); await page.keyboard.type('Drug'); await page.keyboard.press('Enter');
  await tab(page, 'Calibration'); await press(page, 'One point');
  await tab(page, 'Sequence'); assert.equal(await page.getByRole('columnheader', { name: 'Purity %' }).count(), 0, 'nobody asked for it yet');
  await press(page, 'Weights and volumes');
  const paste = (column, row, text) => cell(page, column, row).evaluate((box, t) => { box.focus(); const d = new DataTransfer(); d.setData('text/plain', t); box.dispatchEvent(new ClipboardEvent('paste', { clipboardData: d, bubbles: true, cancelable: true })); }, text);
  await paste('Weight', 1, `${'25.12\t99.5\t50\t5/50\n'.repeat(5)}${'612.4\t\t250\t5/50\t305.8\t62.5\n'.repeat(2)}`);
  assert.match(await main(page), /98\.12% of label, 61\.32 in one unit/); assert.equal(await page.getByTitle('25.12 × 99.5% / 50 × 5/50 = 0.0499888').count(), 5);
  assert.equal(await cell(page, 'Amount', 1).getAttribute('placeholder'), '0.04999', 'worked out, and shown where it would be typed');
  await type(cell(page, 'Amount', 1), '3'); assert.match(await toast(page), /comes from the weight/);
  await type(cell(page, 'Diluted', 1), '50/5'); assert.match(await toast(page), /5 taken, made up to 50/);
  await tab(page, 'Results');
  assert.match((await line(page, 'tab 1')).join(' '), /Nothing against it .*98\.12% of label, 61\.32 in one unit/);
  assert.match((await line(page, 'tab 2')).join(' '), /98\.25% of label/);
  const file = JSON.parse(readFileSync(await save(page, 'typed.isocratic'), 'utf8'));
  assert.deepEqual(file.runs[5].prep, { weight: 612.4, unit_weight: 305.8, label_claim: 62.5, volumes: [250, [5, 50]] });
  await tab(page, 'Sequence'); await type(cell(page, 'Unit weighs', 6), ''); await undo(page);
  assert.equal(await cell(page, 'Unit weighs', 6).inputValue(), '305.8');
});

check('standards on both sides take out drift, and without that the samples say so', '', async (page) => {
  await open(page, drift()); await tab(page, 'Results');
  assert.deepEqual((await line(page, 'Sample 1')).slice(1, 3), ['Sample', '102.1']);
  // Every sample has the same trouble, so it stands once, in the heading of the column.
  assert.match(await page.locator('.page thead').first().innerText(), /drift/);
  assert.match(await main(page), /drift by -6\.0% and nothing takes it out/);
  await tab(page, 'Calibration'); await page.getByLabel('Bracketing').selectOption('each');
  assert.match(await main(page), /from first to last set: −6\.00%/); assert.match(await main(page), /Standard 1, Standard 2/);
  await tab(page, 'Results');
  for (const n of [1, 2, 3]) assert.deepEqual((await line(page, `Sample ${n}`)).slice(1, 3), ['Sample Nothing against it', '100.0']);
  await tab(page, 'Method'); await type(page.getByLabel('Drift between standards at most (%)'), '5');
  await tab(page, 'Results'); assert.deepEqual((await line(page, 'Sample 1')).slice(1, 3), ['Sample', '100.0 not usable']);
  await tab(page, 'Checks'); assert.match(await main(page), /drift by −6\.00%, above the limit of 5%/);
});

check('impurities beside a diluted standard, set up by hand', '', async (page) => {
  await open(page, impurities()); await tab(page, 'Method');
  await page.getByLabel('Main compound').selectOption('Drug'); await press(page, 'A dilution');
  assert.equal(await page.getByLabel('Which solution').inputValue(), '0.1% solution'); assert.equal(await page.getByLabel('It stands for (%)').inputValue(), '0.1');
  await type(page.getByLabel('Total at most (%)'), '0.2');
  await tab(page, 'Results'); await press(page, 'Impurities');
  assert.deepEqual(await line(page, 'Batch 1'), ['Batch 1', '4', '0.12', '0.31', '0.2']);
  await page.locator('.page tbody tr', { hasText: 'Batch 1' }).first().click();
  assert.deepEqual((await line(page, '2.000')).slice(0, 7), ['A', '0.12', '', '2.000', '0.50', '0.5', '60.00']);
  assert.match((await line(page, '3.000')).join(' '), /at or below the threshold/);
  assert.match((await line(page, '5.240')).join(' '), /Peak 5 0\.05 +5\.240 1\.31 1 54\.00/);
  await tab(page, 'Checks'); assert.match(await main(page), /All impurities together are above the limit in both samples\.\s+0\.21 to 0\.31%\. The limit is 0\.2%/);
});

check('ten tablets give their acceptance value', '', async (page) => {
  await open(page, tablets()); await tab(page, 'Results'); await press(page, 'Uniformity');
  const text = await main(page); assert.match(text, /13\.97/); assert.match(text, /Passes/); assert.match(text, /93\.23/);
  await tab(page, 'Method'); await page.getByLabel('Compound to judge').selectOption(''); await tab(page, 'Results');
  assert.equal(await page.getByRole('button', { name: 'Uniformity', exact: true }).count(), 0);
});

check('a new name reaches the impurities, and a removed compound leaves nothing behind', '', async (page) => {
  await open(page, impurities(REFERENCE)); await tab(page, 'Method');
  await type(page.getByLabel('Name of Drug'), 'Active'); assert.equal(await page.getByLabel('Main compound').inputValue(), 'Active');
  await press(page, 'Remove Active'); assert.equal(await page.getByLabel('Main compound').inputValue(), '');
});

check('nothing new shows where nothing new is used', '#demo', async (page) => {
  await tab(page, 'Results'); for (const name of ['Impurities', 'Uniformity']) assert.equal(await page.getByRole('button', { name, exact: true }).count(), 0);
  await tab(page, 'Method'); assert.equal(await page.getByText('Content uniformity').count(), 0); assert.equal(await page.getByLabel('Report above (%)').count(), 0);
  await tab(page, 'Calibration'); assert.equal(await page.getByLabel('Bracketing').count(), 0);
  const p = JSON.parse(readFileSync(await save(page, 'plain.isocratic'), 'utf8'));
  assert.ok(!('related' in p.method) && !('uniformity' in p.method) && p.runs.every((r) => !('prep' in r)), 'an old kind of project stays one');
});

check('the report holds the sums, the impurities and the verdicts', '', async (page) => {
  await page.evaluate(() => { window.print = () => {}; });
  let first = true;
  for (const [file, ...words] of [[assay(), /25\.12 × 99\.5%/, /98\.12% of label/, /One point and zero/], [impurities({ ...REFERENCE, limit_percent: 0.1 }), /Impurities in Batch 1/, /0\.31/, /not usable|stands for 0\.1%/], [tablets(), /Acceptance value/, /13\.97/], [drift('each'), /nearest standards on both sides/]]) {
    await open(page, file); if (!first) await press(page, 'Don’t save'); first = false; // printing goes into the trail
    await press(page, 'Report'); await press(page, 'Continue');
    const text = await page.locator('#report').evaluate((n) => n.textContent); for (const w of words) assert.match(text, w);
  }
});

for (const [width, height] of [[1440, 900], [1024, 768], [390, 844]]) check(`the new parts fit at ${width} by ${height}`, '', async (page) => {
  for (const [file, places] of [[assay(), ['Sequence', 'Results', 'Method']], [drift('each'), ['Calibration', 'Results']], [impurities(REFERENCE), ['Method', 'Results/Impurities']], [tablets(), ['Results/Uniformity']]]) {
    await open(page, file);
    for (const place of places) { const [name, part] = place.split('/'); await tab(page, name); if (part) await press(page, part); assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), `${file} ${place}`); }
  }
}, { width, height });

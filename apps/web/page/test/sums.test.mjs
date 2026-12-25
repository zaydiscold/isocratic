// Weighed standards, bracketing, impurities and content uniformity on the screen, against numbers
// worked out with NumPy (docs/sums.md).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { areas, cell, check, cli, open, press, save, tab, toast, type, undo } from './page.mjs';
import { REFERENCE, assay, drift, impurities, local, nine, openBracket, percents, restart, tablets, twoOfALot } from './sums.projects.mjs';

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
  assert.match((await line(page, 'tab 1')).join(' '), /No failed checks .*98\.12% of label, 61\.32 in one unit/);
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
  for (const n of [1, 2, 3]) assert.deepEqual((await line(page, `Sample ${n}`)).slice(1, 3), ['Sample No failed checks', '100.0']);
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

// Engine fields the page can do without, since older engines do not send them. The page is shown a reply without them,
// and so is Blood, which would otherwise take the reply that its own engine has kept.
const withoutBrackets = () => {
  const decode = TextDecoder.prototype.decode, encode = TextEncoder.prototype.encode; let shown;
  TextEncoder.prototype.encode = function (text) { return encode.call(this, shown && text.startsWith('["see",') ? JSON.stringify([...JSON.parse(text).slice(0, 2), shown]) : text); };
  TextDecoder.prototype.decode = function (input, options) {
    const text = decode.call(this, input, options);
    if (!text.startsWith('{"ok":')) return text;
    try {
      const reply = JSON.parse(text), ok = reply.ok;
      if (ok?.curves && ok.runs) {
        for (const c of ok.curves) if (Array.isArray(c.brackets)) for (const b of c.brackets) { delete b.pass; delete b.runs; }
        shown = ok;
        return JSON.stringify(reply);
      }
    } catch {}
    return text;
  };
};
const reportText = async (page) => { await page.evaluate(() => { window.print = () => {}; }); await press(page, 'Report'); await press(page, 'Continue'); return page.locator('#report').textContent(); };

check('switching impurities away from a reference clears it, and switching back restores it', '', async (page) => {
  await open(page, impurities()); await tab(page, 'Method');
  await page.getByLabel('Main compound').selectOption('Drug'); await press(page, 'A dilution');
  assert.equal(await page.getByLabel('Which solution').inputValue(), '0.1% solution');
  await type(page.getByLabel('It stands for (%)'), '0.25');
  await press(page, 'Main peak');
  let file = JSON.parse(readFileSync(await save(page, 'main comparison.isocratic'), 'utf8'));
  assert.equal(file.method.related.against, 'main');
  assert.ok(!('reference' in file.method.related), JSON.stringify(file.method.related));
  await press(page, 'A dilution');
  assert.equal(await page.getByLabel('Which solution').inputValue(), '0.1% solution');
  assert.equal(await page.getByLabel('It stands for (%)').inputValue(), '0.25');
  await press(page, 'All peaks');
  file = JSON.parse(readFileSync(await save(page, 'total comparison.isocratic'), 'utf8'));
  assert.equal(file.method.related.against, 'total');
  assert.ok(!('reference' in file.method.related), JSON.stringify(file.method.related));
});

check('an ordinary sample is never chosen automatically as the reference solution', '', async (page) => {
  await open(page, impurities()); await tab(page, 'Sequence'); await type(cell(page, 'Sample', 1), 'Batch 0');
  await tab(page, 'Method'); await page.getByLabel('Main compound').selectOption('Drug'); await press(page, 'A dilution');
  assert.equal(await page.getByLabel('Which solution').inputValue(), '');
  const file = JSON.parse(readFileSync(await save(page, 'no reference.isocratic'), 'utf8'));
  assert.equal(file.method.related.against, 'reference');
  assert.ok(!('reference' in file.method.related), JSON.stringify(file.method.related));
});

check('a failed bracket shows its own R2 and the runs it serves, in Checks and the report', '', async (page) => {
  const file = local(), out = JSON.parse(cli('process', file, '--json')), c = out.curves[0];
  const bad = c.brackets.find((b) => b.fit.r2 < 0.995), own = bad.fit.r2.toFixed(5), pooled = c.fit.r2.toFixed(5);
  assert.ok(bad && pooled !== own);
  await open(page, file); await tab(page, 'Checks');
  const checks = (await page.locator('.main').innerText()).replace(/\s+/g, ' ');
  assert.match(checks, new RegExp(`R² is ${own} for the bracket serving Between 1, below the limit of 0\\.995`));
  assert.ok(!checks.includes(`R² is ${pooled}`), checks);
  const text = await reportText(page);
  assert.ok(text.includes(`R² is ${own} for the bracket serving Between 1`), text);
  assert.ok(!text.includes(`R² ${c.fit.r2.toFixed(4)}`), text);
});

check('without per-bracket fields the pooled R2 still shows as before', '', async (page) => {
  const file = local(), out = JSON.parse(cli('process', file, '--json')), pooled = out.curves[0].fit.r2.toFixed(5);
  await open(page, file); await tab(page, 'Checks');
  assert.match((await page.locator('.main').innerText()).replace(/\s+/g, ' '), new RegExp(`R² is ${pooled}, below the limit of 0\\.995`));
  const text = await reportText(page);
  assert.ok(text.includes(`R² ${out.curves[0].fit.r2.toFixed(4)}`), text);
}, undefined, withoutBrackets);

check('a related table with places shows exactly that many decimals, on the page and the report', '', async (page) => {
  await open(page, percents(0.005, 0.312, 0.144)); await tab(page, 'Results'); await press(page, 'Impurities');
  const table = (await page.locator('.page').innerText()).replace(/\s+/g, ' ');
  assert.match(table, /0\.312/); assert.match(table, /0\.456/);
  const text = await reportText(page);
  assert.ok(text.includes('0.312') && text.includes('0.456'), text);
});

check('without places a threshold typed as 0.10 still shows at least two decimals below 1%', '', async (page) => {
  await open(page, percents(0.1, 0.3)); await tab(page, 'Results'); await press(page, 'Impurities');
  const table = (await page.locator('.page').innerText()).replace(/\s+/g, ' ');
  assert.match(table, /0\.30/);
  assert.ok(!/0\.3(?!\d)/.test(table), table);
  const text = await reportText(page);
  assert.ok(text.includes('0.30'), text);
});

check('a uniformity test that could not be judged prints its problem', '', async (page) => {
  const file = nine(), problem = JSON.parse(cli('process', file, '--json')).uniformity.problem;
  assert.ok(problem);
  await open(page, file);
  const text = await reportText(page);
  assert.match(text, /Content uniformity of Drug/);
  assert.ok(text.includes(problem), text);
});

check('a sample that is not usable prints its own state and reasons in the report', '', async (page) => {
  const file = openBracket(), out = JSON.parse(cli('process', file, '--json')), sample = out.runs.find((r) => r.role === 'unknown');
  assert.equal(sample.verdict.state, 'not usable');
  assert.ok(sample.verdict.reasons.length > 0);
  await open(page, file);
  const text = await reportText(page);
  assert.match(text, /Samples and their state/);
  assert.ok(text.includes('Sample 1') && text.includes('not usable'), text);
  for (const why of sample.verdict.reasons) assert.ok(text.includes(why), `${why}\n${text}`);
});

check('runs joined by a name alone say so, and a repeat group for each takes them apart', '', async (page) => {
  const guess = 'These runs are taken as repeats because they share the name Lot. If they are different samples, give each a repeat_group of its own';
  const repeats = async () => { await tab(page, 'Results'); await press(page, 'Repeats'); return (await page.locator('.page').innerText()).replace(/\s+/g, ' '); };
  await open(page, twoOfALot());
  const joined = await repeats();
  assert.ok(joined.includes(guess) && /Lot Drug .*32\.4/.test(joined), joined);
  // The column is there because the name did the joining and the spread failed. Two tablets of one lot are told apart.
  await tab(page, 'Sequence');
  await type(cell(page, 'Repeat group', 5), 'tablet 1'); await type(cell(page, 'Repeat group', 6), 'tablet 2');
  await tab(page, 'Results');
  const apart = (await page.locator('.page').innerText()).replace(/\s+/g, ' ');
  assert.ok(!apart.includes(guess) && !apart.includes('32.4'), apart);
  // One group for both joins them again, and now it is the project that says so.
  await tab(page, 'Sequence');
  await type(cell(page, 'Repeat group', 6), 'tablet 1');
  const said = await repeats();
  assert.ok(/32\.4/.test(said) && !said.includes(guess), said);
});

const reviewed = async (page, sample) => { await tab(page, 'Review'); await page.locator('.run', { hasText: sample }).first().click(); return (await page.locator('#verdict').innerText()).replace(/\s+/g, ' '); };
const WAITS = 'The block "after the restart" has no check after this sample, so nothing shows yet that the instrument held until then. The result waits for that check';

check('a failed check before a restart holds both samples until the project says where the new block starts', '', async (page) => {
  const hint = 'ccv3 stands between that check and this sample, and passed. If a new block starts with ccv3, give it a block of its own';
  await open(page, restart());
  // Nothing declared: both are held, and only the one behind the restart reads what could be declared.
  assert.match(await reviewed(page, 'Lot A'), /^Not usable ccv2 read Drug 33\.3% too low\. The limit is 10%\./);
  const after = await reviewed(page, 'Lot B');
  assert.ok(after.startsWith('Not usable ccv2 read Drug 33.3% too low. The limit is 10%. ') && after.includes(`${hint}.`), after);
  assert.ok(!(await reviewed(page, 'Lot A')).includes('block'), 'the sample before the failed check has no restart between them');
  // The Sequence page has the column because a reason asks for it. A word on the check that opens the new block lets the sample behind it go.
  await tab(page, 'Sequence');
  await type(cell(page, 'Block', 8), 'after the restart');
  assert.match(await reviewed(page, 'Lot B'), /^No failed checks/);
  assert.match(await reviewed(page, 'Lot A'), /^Not usable ccv2 read Drug 33\.3% too low/);
  // A later check that starts another block leaves this one open, and its sample waits.
  await tab(page, 'Sequence');
  await type(cell(page, 'Block', 10), 'next day');
  assert.ok((await reviewed(page, 'Lot B')).startsWith(`Look ${WAITS}.`));
  // With the words taken away again the hold is back, and the report says the same as Review.
  await tab(page, 'Sequence');
  await type(cell(page, 'Block', 10), ''); await type(cell(page, 'Block', 8), '');
  assert.ok((await reviewed(page, 'Lot B')).startsWith('Not usable'));
  const text = await reportText(page);
  assert.ok(text.includes(`Check ccv2: Drug, too far from the stated amount, in run 7 before this sample. ${hint}`) && text.includes('Check ccv2: Drug, too far from the stated amount, in run 7 after this sample'), text);
});

check('a block comes back from a saved project, and the report says that its sample waits', '', async (page) => {
  await open(page, restart({ 8: { block: 'after the restart' }, 10: { block: 'next day' } }));
  await tab(page, 'Sequence');
  assert.equal(await cell(page, 'Block', 8).inputValue(), 'after the restart');
  assert.ok((await reviewed(page, 'Lot B')).startsWith(`Look ${WAITS}.`));
  const text = await reportText(page);
  assert.ok(text.includes(WAITS) && text.includes('Check ccv2: Drug, too far from the stated amount, in run 7 after this sample'), text);
});

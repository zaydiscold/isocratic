// Many runs side by side, as a person uses the page. What was planted in the thirty runs is known.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { check, command, download, open, press, save, tab, table, trace, undo } from './page.mjs';

const thirty = async (page) => { await press(page, 'See thirty runs together'); await page.waitForSelector('#together'); await page.waitForTimeout(80); };
const verdict = (page) => page.locator('.tg-says h2').innerText();
const head = (page) => page.locator('#tg-side .small').first().innerText();
const list = (page) => page.locator('.tg-list button').allInnerTexts();
/** The colours painted inside one part of the picture: how many points are strongly orange or blue. */
const tinted = (page, x0, y0, w, h) => page.evaluate(([x0, y0, w, h]) => {
  const c = document.querySelector('#together'), k = devicePixelRatio, d = c.getContext('2d').getImageData(x0 * k, y0 * k, w * k, h * k).data; let more = 0, less = 0;
  for (let i = 0; i < d.length; i += 4) { if (d[i + 3] < 60) continue; if (d[i] - d[i + 2] > 60) more++; if (d[i + 2] - d[i] > 60) less++; }
  return { more, less };
}, [x0, y0, w, h]);

check('Thirty example runs: four faults, each named, and nobody else', '', async (page) => {
  await thirty(page);
  assert.equal(await verdict(page), '26 of 30 runs agree.');
  const text = (await list(page)).map((t) => t.replace(/\s+/g, ' ')).sort();
  assert.equal(text.length, 4);
  assert.match(text[0], /^09 Tablet lot 709 0\.2\d min late throughout/);
  assert.match(text[1], /^13 Tablet lot 713 Baseline raised from [67]\.\d to (9|10)\.\d min/);
  // The injection was short, and the disturbance of the solvent at 1.02 min does not shrink with it.
  assert.match(text[2], /^17 Tablet lot 717 Most peaks at (5[6-9]|60)%\. Peak at 1\.02 min: at (9\d|10\d)% of the usual height, not (5[6-9]|60)%$/);
  assert.match(text[3], /^24 Tablet lot 724 .*New peak at 6\.09/);
  assert.match(await page.locator('.tg-says').innerText(), /because no reference was chosen/);
  assert.match(await page.locator('#tg-side').innerText(), /earlier with every run/);
});

check('Colour appears only where a run departs', '', async (page) => {
  await thirty(page);
  const width = (await page.locator('#together').boundingBox()).width, right = width - 260;
  // Runs 1 to 12 stand above the chosen run, and none of them departs in its signal.
  const calm = await tinted(page, 140, 36, right - 140, 12.4 * 11);
  assert.deepEqual(calm, { more: 0, less: 0 });
  await page.getByRole('button', { name: /^01 Tablet|13 Tablet lot 713/ }).first().click();
  await page.locator('#together').press('Home');
  const all = await tinted(page, 140, 36, right - 140, 700);
  assert.ok(all.more > 200 && all.less > 20, JSON.stringify(all));
});

check('Arrow keys walk through the runs, and Enter goes to the place in Review', '', async (page) => {
  await thirty(page);
  await page.locator('#together').focus();
  assert.match(await head(page), /run 24 of 30/);
  await page.keyboard.press('ArrowDown');
  assert.match(await head(page), /run 25 of 30/);
  assert.match(await page.locator('.tg-head').innerText(), /As usual/);
  await page.keyboard.press('ArrowLeft');
  assert.match(await head(page), /run 24 of 30/);
  await page.keyboard.press('ArrowLeft');
  assert.match(await head(page), /run 17 of 30/);
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('Enter');
  await page.waitForSelector('#chart');
  assert.equal(await page.locator('.bar h1').innerText(), '24 Tablet lot 724');
  assert.match(await page.locator('.zoom').innerText(), /to .* min/);
  const [from, to] = (await page.locator('.zoom').innerText()).match(/[\d.]+/g).map(Number);
  assert.ok((from < 12.21 && to > 12.21) || (from < 6.05 && to > 6.05), `${from} to ${to}`);
});

check('A click opens a run, a click on a difference opens Review there', '', async (page) => {
  await thirty(page);
  const box = await page.locator('#together').boundingBox(), right = box.width - 236 - 22, x = (t) => box.x + 138 + (t / 18) * (right - 138);
  await page.mouse.click(x(3), box.y + 40);
  assert.match(await head(page), /run 1 of 30/);
  await page.locator('.tg-list button', { hasText: '724' }).click();
  await page.waitForTimeout(80);
  // In the lens, on the new peak.
  const top = await page.locator('#together').boundingBox(), rows = (top.height - 34 - 34 - 208) / 29;
  await page.mouse.click(x(6.1), top.y + 34 + rows * 23 + 110);
  await page.waitForSelector('#chart');
  const [from, to] = (await page.locator('.zoom').innerText()).match(/[\d.]+/g).map(Number);
  assert.ok(from < 6.05 && to > 6.05 && to - from < 2, `${from} to ${to}`);
  assert.match(await page.locator('.info').innerText(), /6\.0\d/);
});

check('Reference runs are a choice: logged, undone, and kept in the project', '', async (page) => {
  await thirty(page);
  await press(page, 'Reference runs'); await page.getByRole('menuitem', { name: 'Choose runs…' }).click();
  await press(page, 'None');
  assert.equal(await page.getByRole('button', { name: 'Use 0 runs' }).isDisabled(), true);
  for (const n of ['01', '02', '03', '04', '05', '06']) await page.locator('.box label', { hasText: `${n} Tablet` }).click();
  await press(page, 'Use 6 runs');
  assert.match(await page.locator('.tg-says').innerText(), /Compared with 6 reference runs you chose/);
  const file = await save(page, 'chosen.isocratic'), kept = JSON.parse(readFileSync(file, 'utf8'));
  assert.equal(kept.runs.filter((r) => r.reference === true).length, 6);
  assert.ok(kept.trail.some((t) => t.entry.action === 'Choose reference runs' && /01 Tablet/.test(t.entry.detail)));
  await undo(page);
  assert.match(await page.locator('.tg-says').innerText(), /because no reference was chosen/);
  assert.equal(await verdict(page), '26 of 30 runs agree.');
  await page.reload(); await page.waitForSelector('.start');
  await open(page, file); await page.waitForSelector('#chart'); await tab(page, 'Together');
  assert.match(await page.locator('.tg-says').innerText(), /Compared with 6 reference runs you chose/);
});

check('The peak table saves every peak of every run', '', async (page) => {
  await thirty(page);
  await press(page, 'Peak table');
  assert.equal(await page.locator('.tg-scroll tbody tr').count(), 30);
  const rows = table(await download(page, () => press(page, 'Save as CSV'), 'peaks.csv'));
  assert.equal(rows.length, 30);
  const heads = Object.keys(rows[0]).filter((h) => / min$/.test(h)), near = (t) => heads.find((h) => Math.abs(parseFloat(h) - t) < 0.06);
  assert.ok(rows[23][near(6.1)] > 0 && rows[22][near(6.1)] === '');
  const ratio = rows[23][near(12.3)] / rows[22][near(12.3)];
  assert.ok(ratio > 0.18 && ratio < 0.27, String(ratio));
  await press(page, 'Rare peaks too');
  assert.equal(await page.locator('.tg-scroll thead th').count(), heads.length + 1);
});

check('The built-in demo opens on its standards and marks only the weakest', '#demo', async (page) => {
  await tab(page, 'Together');
  assert.equal(await verdict(page), 'Six standards of four compounds, at six amounts');
  assert.deepEqual(await page.locator('.tg-list button b').allInnerTexts(), ['Standard 1 mg per L']);
  assert.doesNotMatch(await page.locator('.tg-says').innerText(), /too few|too unlike|to look at|do(es)? not line up/);
  await page.getByLabel('Group runs').selectOption('type');
  await press(page, 'As recorded'); await press(page, 'Odd ones first');
});

check('Three runs, names that try to be code, and one that is empty', '', async (page) => {
  const files = [trace('a.csv', [[3, 80], [5, 40], [7, 60]]), trace('b.csv', [[3.05, 82], [5.05, 41], [7.05, 60]]), trace('=1+1 <img src=x onerror=alert(1)>.csv'.replace(/[/]/g, ''), [[3, 80], [5, 40], [7, 60], [8, 50]]), trace('nothing.csv', [])];
  await open(page, files); await page.waitForSelector('#chart'); await tab(page, 'Together');
  assert.match(await verdict(page), /too few/);
  assert.equal(await page.locator('.page img').count(), 0);
  assert.ok((await list(page)).some((t) => /nothing\s+Holds no peak/.test(t)));
  await press(page, 'Peak table');
  assert.match(await page.locator('.tg-scroll').innerText(), /onerror/);
});

check('On a phone nothing sticks out sideways', '', async (page) => {
  await thirty(page);
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
  await page.locator('.tg-list button', { hasText: '713' }).click();
  assert.match(await head(page), /run 13 of 30/);
}, { width: 390, height: 844 });

check('Drag to look closer, Show all to come back', '', async (page) => {
  await thirty(page);
  const box = await page.locator('#together').boundingBox();
  await page.mouse.move(box.x + 300, box.y + 60); await page.mouse.down(); await page.mouse.move(box.x + 500, box.y + 70, { steps: 4 }); await page.mouse.up();
  assert.equal(await page.getByRole('button', { name: 'Show all' }).isEnabled(), true);
  await press(page, 'Show all');
  assert.equal(await page.getByRole('button', { name: 'Show all' }).isDisabled(), true);
  await command(page, 'Go to Audit');
  assert.match(await page.locator('.page').innerText(), /thirty injections with four planted faults/);
});

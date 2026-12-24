// How steady a result is, the sums behind it, and figures for a journal, as a person meets them.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { big, check, cli, command, download, open, out, pick, press, save, tab, table, trace } from './page.mjs';

const ready = (page) => page.waitForSelector('#steady .strip');
const word = (page) => page.locator('#steady .word').innerText();
const run = async (page, name, peak) => { await page.locator('.run', { hasText: name }).first().click(); if (peak) await page.locator('.table tbody tr', { hasText: peak }).first().click(); await ready(page); };
const journal = (page) => pick(page, 'Figure', /journal/);
const number = async (page, name, v) => { const box = page.getByLabel(name, { exact: true }); await box.fill(v); await box.press('Tab'); };

check('a strong peak is steady and a weak one hangs on choices, with the reason beside it', '#demo', async (page) => {
  await ready(page);
  assert.match(await word(page), /Steady/);
  assert.match(await page.locator('#steady').innerText(), /amount runs from [\d.]+ to [\d.]+/);
  await run(page, 'Black tea', 'Theophylline');
  assert.match(await word(page), /Depends on choices made/);
  // The largest comes first, and the whole number still reads as it did.
  const list = (await page.locator('#steady .way span:last-child').allInnerTexts()).map((t) => Math.abs(parseFloat(t.replace('−', '-'))));
  assert.deepEqual(list, [...list].sort((a, b) => b - a));
  assert.equal((await big(page)).replace(/\s*mg\/L/, ''), '0.3204');
  assert.equal(await page.locator('#amount .loose').innerText(), '204');
});

check('the page says the same as the command line', '#demo', async (page) => {
  await ready(page);
  const file = await save(page, 'steady.isocratic');
  await run(page, 'Black tea', 'Catechin'); await press(page, 'Show the sums');
  const said = JSON.parse(cli('explain', file, '--run', 'Black tea', '--compound', 'Catechin', '--json')), body = await page.locator('.sums .body').innerText();
  for (const s of said.steps) assert.ok(!s.sum || body.includes(s.sum), s.sum);
  assert.ok(body.includes(said.sha256));
});

check('the sums can be copied, and add up by hand', '#demo', async (page) => {
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
  await ready(page); await press(page, 'Show the sums'); await press(page, 'Copy');
  const text = await page.evaluate(() => navigator.clipboard.readText());
  assert.match(text, /^Caffeine in Filter coffee\n41\.15/);
  await press(page, 'Copy the points');
  const rows = (await page.evaluate(() => navigator.clipboard.readText())).split('\n').slice(1).map((l) => l.split('\t').map(Number));
  let area = 0; for (let i = 1; i < rows.length; i++) area += ((rows[i][1] - rows[i][2] + rows[i - 1][1] - rows[i - 1][2]) / 2) * (rows[i][0] - rows[i - 1][0]) * 60;
  const stated = Number(text.match(/area = .* = ([\d.]+) mAU/)[1]);
  assert.ok(Math.abs(area / stated - 1) < 1e-6, `${area} ${stated}`);
  await page.keyboard.press('Escape'); assert.equal(await page.locator('.veil').count(), 0);
});

check('pointing at another way draws it, and leaving puts the chart back', '#demo', async (page) => {
  await ready(page); await page.keyboard.press('z'); await page.getByRole('button', { name: /All \d+ choices/ }).click();
  // How much of the chart is in the blue that marks the other way. The handles have a little of it too.
  const seen = () => page.locator('#chart').evaluate((c) => { let n = 0; const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; for (let i = 0; i < d.length; i += 4) if (Math.abs(d[i] - 29) < 12 && Math.abs(d[i + 1] - 78) < 12 && Math.abs(d[i + 2] - 216) < 12) n++; return n; });
  const until = async (good) => { for (let i = 0; i < 40; i++) { if (good(await seen())) return true; await page.waitForTimeout(50); } return false; };
  await page.mouse.move(700, 20); await page.waitForTimeout(300); const before = await seen();
  await page.locator('button.way').first().hover(); assert.ok(await until((v) => v > before + 200), 'nothing was drawn');
  await page.mouse.move(700, 20); assert.ok(await until((v) => Math.abs(v - before) < 20), 'the chart did not come back');
});

check('a standard that holds less than its label says is named, and stays in', '', async (page) => {
  const files = [[5, 5], [10, 10], [25, 25], [50, 39], [100, 100]].map(([says, holds]) => trace(`Standard ${says} mg per L.csv`, [[4, holds * 4]], 'Time (min),UV (mAU)'));
  await open(page, [...files, trace('Tea.csv', [[4, 80]], 'Time (min),UV (mAU)')]);
  await page.locator('.run', { hasText: 'Tea' }).click(); await page.locator('.table tbody tr').first().click();
  await press(page, 'Name this peak'); await page.keyboard.type('Caffeine'); await page.keyboard.press('Enter'); await ready(page);
  const note = await page.locator('#steady .note').innerText();
  assert.match(note, /Standard 50 mg per L may not hold what the label says/); assert.match(note, /read it as 39\.0/); assert.match(note, /Nothing has been changed/);
  await tab(page, 'Calibration'); assert.equal(await page.locator('.card input[type=checkbox]:checked').count(), 5);
});

check('ordinary clicks do not wait for it', '#demo', async (page) => {
  await ready(page);
  // Read in the same moment as the click, so that a busy or a quick computer makes no difference.
  const said = await page.locator('.table tbody tr', { hasText: 'Catechin' }).evaluate((row) => { row.click(); return [document.querySelector('.info h2').innerText, document.querySelector('#steady').innerText]; });
  assert.match(said[0], /Catechin/); assert.match(said[1], /Measuring it in other ways/);
  // Walking through the peaks quickly asks only about the last one.
  for (let i = 0; i < 6; i++) await page.keyboard.press('ArrowRight');
  await ready(page); assert.equal(await page.locator('#steady .wait').count(), 0);
});

check('results carry a quiet mark, and the saved tables the word', '#demo', async (page) => {
  await tab(page, 'Results'); await page.waitForSelector('.ring.on');
  const marked = await page.locator('tbody tr', { has: page.locator('.ring.on') }).locator('td:first-child').allInnerTexts();
  assert.ok(marked.includes('Black tea') && !marked.includes('Filter coffee'), String(marked));
  assert.match(await page.locator('#ringkey').innerText(), /Depends on choices made/);
  const amounts = table(await download(page, () => pick(page, 'Export', /Amounts as CSV/), 'steady-amounts.csv')), tea = amounts.find((r) => r.Sample === 'Black tea');
  assert.equal(tea['Theophylline steadiness'], 'Depends on choices made'); assert.equal(tea['Caffeine steadiness'], 'Steady');
  assert.equal(amounts.find((r) => r.Sample === 'Blank')['Caffeine steadiness'], '');
  // Warnings may hold commas, so the lines are read whole.
  const [head, ...peaks] = readFileSync(await download(page, () => pick(page, 'Export', /Every peak as CSV/), 'steady-peaks.csv'), 'utf8').split('\r\n');
  assert.match(head, /,Baseline,Steadiness,Spread with other peak widths \(%\),SHA-256$/);
  assert.ok(peaks.length > 60 && peaks.every((l) => /,(Steady|Moves a little|Depends on choices made),[\d.e-]*,[0-9a-f]{64}$/.test(l)), peaks.find((l) => !/,(Steady|Moves a little|Depends on choices made),/.test(l)));
});

check('the report counts the words', '#demo', async (page) => {
  await page.evaluate(() => { window.print = () => {}; }); await press(page, 'Report'); await press(page, 'Continue');
  const text = await page.locator('#report').evaluate((n) => n.textContent);
  assert.match(text, /Steady: \d+\. Moves a little: \d+\. Depends on choices made: 2\. This is not an error bar/);
});

check('a figure has its true size and real letters', '#demo', async (page) => {
  await journal(page);
  const svg = readFileSync(await download(page, () => press(page, 'Save SVG'), 'one.svg'), 'utf8');
  // 85 mm are 240.945 points.
  assert.match(svg, /^<svg [^>]*width="85mm" height="58mm" viewBox="0 0 240\.945 164\.409"/);
  assert.match(svg, /font-size="8"[^>]*>Caffeine<\/text>/); assert.match(svg, />Time \(min\)<\/text>/); assert.match(svg, />Absorbance \(mAU\)<\/text>/);
  assert.doesNotMatch(svg, /clip|NaN|undefined|Infinity|dominant-baseline/);
  const inks = [...svg.matchAll(/(?:fill|stroke)="(#[0-9A-Fa-f]{3,6})"/g)].map((m) => m[1].slice(1)); assert.ok(inks.length && inks.every((c) => c.length === 3 || Math.max(...[0, 2, 4].map((i) => parseInt(c.slice(i, i + 2), 16))) - Math.min(...[0, 2, 4].map((i) => parseInt(c.slice(i, i + 2), 16))) < 8), 'black and white safe');
});

check('a picture knows how large it is on paper', '#demo', async (page) => {
  await journal(page);
  for (const [dpi, wide, per] of [['600', 2008, 23622], ['300', 1004, 11811]]) {
    await page.getByLabel('Dots per inch').selectOption(dpi);
    const png = readFileSync(await download(page, () => press(page, 'Save PNG'), `${dpi}.png`));
    assert.equal(png.readUInt32BE(16), wide); assert.equal(png.toString('latin1', 37, 41), 'pHYs'); assert.equal(png.readUInt32BE(41), per);
  }
});

check('what a figure shows can be chosen', '#demo', async (page) => {
  await journal(page);
  await page.getByRole('checkbox', { name: 'Black tea' }).check(); await page.getByRole('checkbox', { name: 'Green tea' }).check();
  const svg = () => page.locator('.sheet').innerHTML();
  assert.match(await svg(), />20 mAU<\/text>/); assert.doesNotMatch(await svg(), /Absorbance/);
  await press(page, 'Overlaid'); assert.match(await svg(), /Absorbance/); assert.match(await svg(), /stroke-dasharray/);
  await page.getByLabel('Label with').selectOption('number');
  assert.match(await page.locator('.view').innerText(), /For the caption: 1, Theobromine; 2, Catechin; 3, Caffeine\./);
  await number(page, 'From, in minutes', '5'); await number(page, 'To, in minutes', '7');
  assert.match(await page.locator('.view').innerText(), /1, Catechin\./);
  await number(page, 'Width in millimetres', '3'); assert.equal(await page.getByLabel('Width in millimetres').inputValue(), '85');
  await number(page, 'To, in minutes', '2'); assert.equal(await page.getByLabel('To, in minutes').inputValue(), '7');
  await number(page, 'Letters in points', '10'); assert.match(await svg(), /font-size="10"/);
  await press(page, 'Close'); await command(page, 'figure for a journal'); assert.equal(await page.getByLabel('Letters in points').inputValue(), '10');
});

check('odd runs still make a figure, and names from files stay text', '', async (page) => {
  const file = join(out, 'flat.csv'); writeFileSync(file, `Time (min),<b>x</b>\n${Array.from({ length: 300 }, (_, i) => `${i / 50},3`).join('\n')}`);
  await open(page, [file, trace('<img src=x onerror=boom()>.csv', [[3, 50]])]);
  for (const r of await page.locator('.run').all()) { await r.click(); await journal(page); const s = await page.locator('.sheet').innerHTML(); assert.doesNotMatch(s, /NaN|Infinity|undefined|<img/); await press(page, 'Close'); }
  assert.equal(await page.locator('.sheet img').count(), 0);
});

check('it all works on a phone', '#demo', async (page) => {
  await ready(page); const fits = () => page.evaluate(() => document.documentElement.scrollWidth <= innerWidth);
  assert.ok(await fits());
  await press(page, 'Show the sums'); const box = await page.locator('.sums').boundingBox(); assert.ok(box.x >= 0 && box.x + box.width <= 390 && box.y + box.height <= 844); await press(page, 'Close');
  await journal(page); const f = await page.locator('.figure').boundingBox(); assert.ok(f.x >= 0 && f.x + f.width <= 390 && f.y + f.height <= 844); assert.ok(await fits());
}, { width: 390, height: 844 });

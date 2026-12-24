// The Spectra page, driven the way a person would. Uses the demo and the example file of spectra
// whose right answers come from scripts/evenness.py.
import assert from 'node:assert/strict';
import { copyFileSync, mkdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe } from 'node:test';
import { at, chFile, check, cli, download, open, out, press, save, tab, toast, trace, undo } from './page.mjs';

const PAIR = at('crates/core/tests/fixtures/spectra.uv');
const words = (page) => page.locator('.peaks button span').allInnerTexts();
const wave = (page) => page.locator('#wave').getAttribute('aria-valuenow').then(Number);
/** The colour under a point of the map, given as time and wavelength in the demo. */
const pixels = (page) => page.locator('#spectra').evaluate((c) => { const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let sum = 0; for (let i = 0; i < d.length; i += 4) sum = (sum * 31 + d[i] + 7 * d[i + 1] + 13 * d[i + 2]) >>> 0; return sum; });
const settled = (page) => page.waitForTimeout(60);

describe('spectra', { concurrency: 3 }, () => {

check('the page catches the pair hidden in the demo, and says what it cannot see', '#demo', async (page) => {
  await tab(page, 'Spectra'); await page.locator('.run', { hasText: 'Green tea' }).click();
  await page.locator('.peaks button', { hasText: 'Catechin' }).click();
  const side = await page.locator('.info').innerText();
  assert.match(side, /More than one substance in this peak/);
  assert.match(side, /Mixed/); assert.match(side, /differs most at 6\.1\d+ min, around 35\d nm/);
  assert.match(side, /same spectrum/); assert.match(side, /example spectra/);
  assert.deepEqual((await words(page)).filter((w) => w === 'Mixed' || w === 'Uneven'), ['Mixed']);
  assert.doesNotMatch(await page.locator('body').innerText(), /\bpur(e|ity)\b/i);
  // Every other run is clean.
  await page.locator('.run', { hasText: 'Cocoa' }).click();
  assert.deepEqual((await words(page)).filter((w) => w === 'Mixed' || w === 'Uneven'), []);
});

check('the wavelength line moves with the keyboard and the mouse', '#demo', async (page) => {
  await tab(page, 'Spectra');
  const first = await wave(page), before = await pixels(page);
  await page.locator('#wave').focus(); await page.keyboard.press('ArrowUp'); await settled(page);
  assert.equal(await wave(page), first + 2);
  assert.notEqual(await pixels(page), before);
  const g = await page.locator('#wave').boundingBox();
  await page.mouse.move(g.x + 20, g.y + 10); await page.mouse.down(); await page.mouse.move(g.x + 20, g.y - 90, { steps: 8 }); await page.mouse.up();
  assert.ok(await wave(page) > first + 20, String(await wave(page)));
  assert.equal(await page.locator('#wave-box').inputValue(), String(await wave(page)));
  await page.locator('#wave-box').fill('900'); await page.keyboard.press('Enter');
  assert.match(await toast(page), /210 to 450 nm/);
});

check('the pointer and the arrow keys move the crosshair', '#demo', async (page) => {
  await tab(page, 'Spectra'); await settled(page);
  const still = await pixels(page), box = await page.locator('#spectra').boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height * 0.7); await settled(page);
  assert.notEqual(await pixels(page), still);
  await page.mouse.move(box.x + box.width / 2, box.y - 60); await settled(page);
  assert.equal(await pixels(page), still, 'leaving brings the picture back');
  await page.locator('#spectra').focus(); await page.keyboard.press('ArrowRight'); await page.keyboard.press('ArrowUp');
  assert.match(await page.locator('#said').textContent(), /^\d+\.\d{3} minutes, \d+ nanometres, -?[\d.]+ mAU$/);
});

check('dragging zooms in, and Show all brings the run back', '#demo', async (page) => {
  await tab(page, 'Spectra'); await settled(page);
  const still = await pixels(page), box = await page.locator('#spectra').boundingBox();
  await page.mouse.move(box.x + 300, box.y + 150); await page.mouse.down(); await page.mouse.move(box.x + 420, box.y + 150, { steps: 6 }); await page.mouse.up();
  assert.match(await page.locator('.zoom').innerText(), /[\d.]+ to [\d.]+ min/);
  await press(page, 'Show all'); await page.mouse.move(5, 5); await settled(page);
  assert.equal(await page.locator('.zoom').count(), 0);
  assert.equal(await pixels(page), still);
});

check('a chosen wavelength is measured everywhere, can be undone, and survives saving', '#demo', async (page) => {
  await tab(page, 'Spectra'); await page.locator('.run', { hasText: 'Green tea' }).click();
  await page.locator('#wave-box').fill('352'); await page.keyboard.press('Tab'); await press(page, 'Measure at 352 nm');
  assert.match(await toast(page), /352 nm, 4 nm wide/);
  const signal = () => page.getByLabel('Detector signal').inputValue(), top = async () => (await page.locator('.table tbody tr').allInnerTexts()).join('\n');
  await tab(page, 'Review');
  assert.equal(await signal(), '352 nm, 4 nm wide');
  const seen = await top(); assert.match(seen, /6\.1\d\d/);
  await undo(page); assert.equal(await page.getByLabel('Detector signal').count(), 0);
  await page.keyboard.press('ControlOrMeta+Shift+z'); assert.equal(await signal(), '352 nm, 4 nm wide'); assert.equal(await top(), seen);
  const file = await save(page, 'waves.isocratic'), kept = JSON.parse(readFileSync(file));
  assert.deepEqual(kept.runs[0].bands, [{ nm: 352, width: 4 }]);
  assert.ok(kept.trail.some((t) => t.entry.action === 'Measure at wavelength' && t.entry.detail === '352 nm, 4 nm wide'));
  assert.match(cli('verify', file), /intact: yes/);
  await page.reload(); await page.waitForSelector('#chart'); await open(page, file); await page.waitForSelector('text=waves');
  await tab(page, 'Review'); await page.locator('.run', { hasText: 'Green tea' }).click();
  assert.equal(await signal(), '352 nm, 4 nm wide'); assert.equal(await top(), seen);
  await tab(page, 'Spectra'); await press(page, 'Remove it'); await tab(page, 'Review');
  assert.equal(await page.getByLabel('Detector signal').count(), 0);
});

check('a file of spectra opens, is judged like the second route says, and comes back from a project', '', async (page) => {
  await open(page, [PAIR]); await page.waitForSelector('#chart');
  assert.match(await page.locator('.info').innerText(), /holds only spectra/);
  await tab(page, 'Spectra');
  assert.deepEqual(await words(page), ['Even', 'Mixed', 'Uneven']);
  assert.match(await page.locator('.info').innerText(), /No blank run was taken away/);
  const file = await save(page, 'pair.isocratic');
  await page.reload(); await page.waitForSelector('.start'); await open(page, file); await page.waitForSelector('#chart');
  await tab(page, 'Spectra'); assert.deepEqual(await words(page), ['Even', 'Mixed', 'Uneven']);
});

check('diodes at uneven steps keep their own wavelengths', '', async (page) => {
  await open(page, [at('crates/core/tests/fixtures/diodes.lcd')]); await page.waitForSelector('#chart');
  assert.match(await page.locator('.info').innerText(), /holds only spectra/);
  await tab(page, 'Spectra');
  const box = page.locator('#wave-box'), go = async (nm) => { await box.fill(String(nm)); await page.keyboard.press('Enter'); await settled(page); return wave(page); };
  // 200.27 is a diode of this file. Counting even steps from the first one would call it 200.48.
  assert.equal(await go(200), 200.27);
  await page.locator('#wave').focus();
  await page.keyboard.press('ArrowUp'); await settled(page); assert.equal(await wave(page), 201.5);
  await page.keyboard.press('ArrowDown'); await settled(page); assert.equal(await wave(page), 200.27);
  // The nearest one to 800 is not the last one.
  assert.equal(await go(800), 799.45); assert.equal(await go(800.5), 800.67);
  await go(200); await press(page, 'Measure at 200.27 nm');
  await tab(page, 'Review'); assert.match(await page.getByLabel('Detector signal').inputValue(), /^200\.27 nm/);
});

check('a folder with a trace and its spectra is one run', '', async (page) => {
  const folder = join(out, 'pair.d'); mkdirSync(folder, { recursive: true });
  chFile(join(folder, 'DAD1A.ch'), [[2, 50]]); copyFileSync(PAIR, join(folder, 'DAD1.UV'));
  // A printed report beside them is no run of its own.
  copyFileSync(trace('printed.csv', [[5, 50]]), join(folder, 'REPORT01.CSV'));
  const [picker] = await Promise.all([page.waitForEvent('filechooser'), press(page, 'Open folder')]); await picker.setFiles(folder);
  await page.waitForSelector('#chart');
  assert.equal(await page.locator('.run').count(), 1);
  // The recorded trace stays the one that is measured. No stand-in is made beside it.
  assert.equal(await page.getByLabel('Detector signal').count(), 0);
  assert.doesNotMatch(await page.locator('.info').innerText(), /only spectra/);
  await tab(page, 'Spectra');
  // Its own peak is at 2 min. Three more show in the spectra alone.
  assert.equal((await words(page)).length, 4);
  await page.locator('.peaks button', { hasText: '3.200' }).click();
  assert.match(await page.locator('.info').innerText(), /shows no peak here. Only the spectra do/);
});

check('a run less itself leaves nothing to judge', '', async (page) => {
  const twin = join(out, 'Blank.uv'); copyFileSync(PAIR, twin);
  await open(page, [PAIR, twin]); await page.waitForSelector('#chart'); await tab(page, 'Spectra');
  assert.equal(await words(page).then((w) => w.filter((x) => x !== 'Too small').length), 3);
  await page.getByLabel('Subtract').selectOption({ index: 1 });
  assert.equal(await words(page).then((w) => w.filter((x) => x !== 'Too small').length), 0);
});

check('the figure saves as a picture and as a vector file', '#demo', async (page) => {
  await tab(page, 'Spectra');
  const get = (name, as) => download(page, async () => { await press(page, 'Figure'); await page.getByRole('menuitem', { name }).click(); }, as);
  const svg = readFileSync(await get('Save as SVG', 'map.svg'), 'utf8'), png = readFileSync(await get('Save as PNG', 'map.png'));
  assert.match(svg, /^<svg /); assert.match(svg, /<image [^>]*href="data:image\/png;base64,/); assert.match(svg, /<linearGradient/); assert.doesNotMatch(svg.replace(/base64,[^"]*/, ''), /NaN|undefined/);
  assert.equal(png.readUInt32BE(16), 2880); assert.equal(png.readUInt32BE(20), 1800);
});

check('the page fits a phone', '#demo', async (page) => {
  await tab(page, 'Spectra'); await page.locator('.peaks button', { hasText: 'Caffeine' }).click();
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), 'nothing sticks out');
  const g = await page.locator('#wave').boundingBox(); assert.ok(g.x + g.width <= 390);
  assert.match(await page.locator('.info').innerText(), /One spectrum from front to tail/);
}, { width: 390, height: 844 });

});

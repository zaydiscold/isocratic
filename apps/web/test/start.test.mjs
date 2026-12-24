// The first page: its picture plays once, is never in the way, and ends as the same picture for everybody.
import assert from 'node:assert/strict';
import { chromium } from 'playwright';
import { after, before, test } from 'node:test';
import { REAL, at, check, command, press } from './page.mjs';

const opening = (page) => page.evaluate(() => document.documentElement.classList.contains('opening'));
const begun = (page) => page.waitForFunction(() => document.documentElement.classList.contains('opening'));
const picture = (page) => page.evaluate(() => document.querySelector('#art').toDataURL());
const finished = async (page) => { await begun(page); await page.waitForFunction(() => !document.documentElement.classList.contains('opening')); };
/** Two frames later everything that was asked for has been drawn. */
const drawn = (page) => page.evaluate(() => new Promise((ok) => requestAnimationFrame(() => requestAnimationFrame(ok))));

check('the opening moves, ends by itself in about two seconds, and moves nothing else', '', async (page) => {
  const place = () => page.locator('.start h1').boundingBox(), first = await place();
  await begun(page); const early = await picture(page);
  const took = await page.evaluate(() => new Promise((ok) => { const t = performance.now(), look = () => (document.documentElement.classList.contains('opening') ? requestAnimationFrame(look) : ok(performance.now() - t)); look(); }));
  assert.ok(took < 2500, `${took} ms`); await drawn(page);
  assert.notEqual(await picture(page), early); assert.deepEqual(await place(), first);
});

for (const [name, act] of [['click', (page) => page.mouse.click(5, 400)], ['key', (page) => page.keyboard.press('Shift')], ['turn of the wheel', (page) => page.mouse.wheel(0, 10)]]) check(`a ${name} ends the opening at once`, '', async (page) => {
  await begun(page); await act(page); await page.waitForFunction(() => !document.documentElement.classList.contains('opening'), null, { timeout: 300 });
});

check('a click during the opening does what it was meant to, and coming back does not play it again', '', async (page) => {
  await begun(page); const [picker] = await Promise.all([page.waitForEvent('filechooser'), press(page, 'Open files')]);
  assert.equal(await opening(page), false); await picker.setFiles(REAL); await page.waitForSelector('#chart');
  await command(page, 'Remove this run'); await page.waitForSelector('.start'); assert.equal(await opening(page), false);
  const back = await picture(page); await page.waitForTimeout(200); assert.equal(await picture(page), back, 'it stands still');
});

check('pointing at a peak lights it, and a file held over the page lights every way', '', async (page) => {
  await finished(page); await drawn(page); const calm = await picture(page), box = await page.locator('#art').boundingBox();
  await page.mouse.move(box.x + box.width * 0.35, box.y + box.height * 0.7); await page.waitForTimeout(700); const lit = await picture(page); assert.notEqual(lit, calm);
  await page.mouse.move(5, 500); await page.waitForTimeout(900); assert.equal(await picture(page), calm, 'and it goes out again');
  await page.evaluate(() => document.body.dispatchEvent(new DragEvent('dragover', { bubbles: true, cancelable: true }))); await page.waitForTimeout(900); assert.notEqual(await picture(page), calm);
  await page.evaluate(() => document.body.dispatchEvent(new DragEvent('dragleave', { bubbles: true }))); await page.waitForTimeout(900); assert.equal(await picture(page), calm);
});

let browser;
before(async () => { browser = await chromium.launch(); });
after(() => browser.close());
test('with less motion asked for, the finished picture is there at once', async () => {
  const see = async (reducedMotion) => { const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, reducedMotion }), page = await context.newPage(); await page.goto(`file://${process.env.ISOCRATIC_PAGE ?? at('dist/isocratic.html')}`); await page.waitForSelector('.start'); return { page, context }; };
  const a = await see('reduce'), b = await see('no-preference'); assert.equal(await opening(a.page), false); const still = await picture(a.page);
  await a.page.waitForTimeout(200); assert.equal(await picture(a.page), still);
  await finished(b.page); await drawn(b.page); assert.equal(await picture(b.page), still); await a.context.close(); await b.context.close();
});

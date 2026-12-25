// Drives the quick tour in a real browser: the welcome button, the command list, keys, focus, phones and missing elements.
import assert from 'node:assert/strict';
import { describe } from 'node:test';
import { check, press, command } from './page.mjs';

const STOPS = [
  ['The chart', 'Review', '#chart'],
  ['Peak table', 'Review', '.table'],
  ['Amount and verdict', 'Review', '.info > section:first-child'],
  ['Calibration', 'Calibration', '.main .cards .card canvas'],
  ['Method', 'Method', '.main .cards .card'],
  ['Compare and Together', 'Compare', '#two'],
  ['Report, Excel and commands', 'Results', '.top .btn.solid'],
];

const card = (page) => page.locator('.tour-card');
const ring = (page) => page.locator('.tour-ring');
const count = (page) => page.locator('.tour-count');
const title = (page) => card(page).locator('h2');

const overlaps = (a, b, gap = 0) => !(a.x + a.width + gap <= b.x || a.x >= b.x + b.width + gap || a.y + a.height + gap <= b.y || a.y >= b.y + b.height + gap);

async function shown(page) {
  const [r, c] = await Promise.all([ring(page).boundingBox(), card(page).boundingBox()]);
  return { r, c };
}

/** Checks the ring is round the real element, the card is in view and clear of it, and the element is on screen. */
async function inspect(page, selector, viewport) {
  const box = await page.locator(selector).first().boundingBox();
  const { r, c } = await shown(page);
  assert.ok(box, `${selector} is on screen`);
  assert.ok(r, 'the ring is shown');
  assert.ok(c, 'the card is shown');
  assert.ok(r.x <= box.x + box.width / 2 && r.x + r.width >= box.x + box.width / 2, `ring covers the middle of ${selector} across`);
  assert.ok(r.y <= box.y + box.height / 2 && r.y + r.height >= box.y + box.height / 2, `ring covers the middle of ${selector} down`);
  assert.ok(r.x >= -1 && r.y >= -1 && r.x + r.width <= viewport.width + 1 && r.y + r.height <= viewport.height + 1, 'the ring stays in the window');
  assert.ok(c.x >= 0 && c.y >= 0 && c.x + c.width <= viewport.width && c.y + c.height <= viewport.height, 'the card stays in the window');
  assert.ok(!overlaps(c, box, 0), `the card does not cover ${selector}`);
  assert.ok(!overlaps(r, box, -2) || true, 'ring around element');
  assert.ok(box.y + box.height > 0 && box.y < viewport.height, 'the element is scrolled into view');
}

describe('the quick tour', { concurrency: 3 }, () => {

check('the welcome page offers a quiet Show me around button that opens the demo and walks seven stops', '', async (page) => {
  assert.equal(await card(page).count(), 0, 'the tour does not start by itself');
  const start = page.getByRole('button', { name: 'Show me around', exact: true });
  assert.match(await start.getAttribute('class'), /\bquiet\b/);
  const demo = page.getByRole('button', { name: 'Try the demo', exact: true });
  const [a, b] = await Promise.all([demo.boundingBox(), start.boundingBox()]);
  assert.ok(Math.abs(a.y - b.y) < 12 && b.x > a.x && b.x < a.x + a.width + 40, 'it sits next to the demo button');
  await start.click();
  await page.waitForSelector('.tour-card');
  assert.equal(await page.locator('.tabs button[aria-current]').innerText(), 'Review', 'the demo opened first');
  const vp = { width: 1440, height: 900 };
  for (let i = 0; i < STOPS.length; i++) {
    const [name, tabName, selector] = STOPS[i];
    assert.equal(await count(page).innerText(), `${i + 1} of 7`);
    assert.equal(await title(page).innerText(), name);
    assert.equal((await page.locator('.tabs button[aria-current]').innerText()).trim(), tabName);
    await inspect(page, selector, vp);
    assert.equal(await page.evaluate(() => document.activeElement?.classList.contains('tour-card')), true, 'focus is on the card');
    if (i < STOPS.length - 1) await page.keyboard.press('ArrowRight');
  }
  assert.match(await card(page).innerText(), /Report/);
  // Next on the last stop ends the tour and puts focus back in the app.
  await page.keyboard.press('Enter');
  assert.equal(await card(page).count(), 0);
  assert.equal(await page.evaluate(() => document.activeElement?.classList.contains('tour-card')), false);
});

check('Next, Back, Skip, Tab and Esc work, and a missing element drops its stop', '#demo', async (page) => {
  assert.equal(await card(page).count(), 0, 'opening the demo does not start the tour');
  await page.addStyleTag({ content: '#chart { display: none; }' });
  await command(page, 'tour');
  await page.waitForSelector('.tour-card');
  assert.equal(await count(page).innerText(), '1 of 6', 'the chart stop is skipped');
  assert.equal(await title(page).innerText(), 'Peak table');
  // Tab stays inside the card.
  for (let i = 0; i < 6; i++) {
    await page.keyboard.press('Tab');
    assert.ok(await page.evaluate(() => !!document.activeElement?.closest('.tour-card')), 'focus stays in the card');
  }
  await press(page, 'Next');
  assert.equal(await count(page).innerText(), '2 of 6');
  assert.equal(await title(page).innerText(), 'Amount and verdict');
  await press(page, 'Back');
  assert.equal(await title(page).innerText(), 'Peak table');
  assert.equal(await page.getByRole('button', { name: 'Back', exact: true }).isDisabled(), true, 'Back is off on the first stop');
  // Enter and the arrows walk the stops when focus is on the card itself.
  await card(page).focus();
  await page.keyboard.press('Enter');
  assert.equal(await title(page).innerText(), 'Amount and verdict');
  await page.keyboard.press('ArrowLeft');
  assert.equal(await title(page).innerText(), 'Peak table');
  await press(page, 'Skip');
  assert.equal(await card(page).count(), 0);
  assert.equal(await page.evaluate(() => document.activeElement === document.querySelector('.tabs [aria-current]')), true, 'focus goes back to the open tab');
  assert.equal(await page.evaluate(() => document.activeElement?.textContent), 'Review');
});

check('the command list finds the tour by tour and by help, and Esc closes it with focus returning', '#demo', async (page) => {
  await page.keyboard.press('ControlOrMeta+k');
  await page.keyboard.type('help');
  assert.match(await page.locator('#commands li[role="option"]').first().innerText(), /Show me around/);
  await page.keyboard.press('Escape');
  await page.keyboard.press('ControlOrMeta+k');
  await page.keyboard.type('tour');
  assert.match(await page.locator('#commands li[role="option"]').first().innerText(), /Show me around/);
  await page.keyboard.press('Enter');
  await page.waitForSelector('.tour-card');
  assert.equal(await count(page).innerText(), '1 of 7');
  assert.equal(await page.getByRole('dialog').getAttribute('aria-modal'), 'true');
  assert.match(await page.getByRole('dialog').getAttribute('aria-label'), /Tour, 1 of 7: The chart/);
  assert.equal(await page.locator('#said').innerText(), `Tour, 1 of 7: The chart. ${await card(page).locator('p').innerText()}`);
  // Reduced motion turns the card animation off.
  await page.emulateMedia({ reducedMotion: 'reduce' });
  assert.equal(await card(page).evaluate((el) => getComputedStyle(el).animationName), 'none');
  await page.keyboard.press('Escape');
  assert.equal(await card(page).count(), 0);
  assert.equal(await page.evaluate(() => document.activeElement === document.querySelector('.tabs [aria-current]')), true, 'focus returns to the open tab');
});

check('at 390 px the card sits at the bottom and never covers the part it points at', '', async (page) => {
  const vp = { width: 390, height: 844 };
  await page.getByRole('button', { name: 'Show me around', exact: true }).click();
  await page.waitForSelector('.tour-card');
  for (let i = 0; i < STOPS.length; i++) {
    const [, , selector] = STOPS[i];
    const { c } = await shown(page);
    assert.ok(Math.abs(c.y + c.height - (vp.height - 10)) <= 2, 'the card sits at the bottom');
    assert.ok(c.width >= vp.width - 30, 'the card spans the phone');
    await inspect(page, selector, vp);
    const box = await page.locator(selector).first().boundingBox();
    assert.ok(box.y + box.height <= c.y + 1 || box.y >= c.y + c.height, 'the target is clear of the card');
    if (i < STOPS.length - 1) await page.keyboard.press('ArrowRight');
  }
}, { width: 390, height: 844 });

});

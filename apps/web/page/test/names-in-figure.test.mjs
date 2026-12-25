// A name that is too long for its place in a figure is cut between its signs, never through one.
import assert from 'node:assert/strict';
import { check, open, press, trace } from './page.mjs';

check('a long name with emoji is cut whole in a figure', '', async (page) => {
  await open(page, [trace(`Kaffee ${'😀'.repeat(60)}.csv`, [[2, 100], [4, 60]]), trace('Tee.csv', [[2, 80]])]);
  await press(page, 'Stacked');
  await page.getByRole('button', { name: 'Figure', exact: true }).click();
  await page.getByRole('menuitem', { name: 'Figure for a journal' }).click();
  const text = await page.locator('.sheet svg').evaluate((s) => s.outerHTML);
  assert.match(text, /Kaffee (😀)+…/u, text.slice(0, 600));
  assert.ok(!text.includes('\ufffd') && !/[\ud800-\udbff](?![\udc00-\udfff])/.test(text), 'half a sign is left');
});

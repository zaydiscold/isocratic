// The map of spectra names the peaks. A new name in the method must reach it at once.
import assert from 'node:assert/strict';
import { check, tab, undo } from './page.mjs';

const look = (page) => page.locator('#spectra').evaluate((c) => c.toDataURL());
check('a compound renamed in the method has its new name on the map, and the old one after undo', '#demo', async (page) => {
  await tab(page, 'Spectra'); await page.locator('#spectra').waitFor(); await page.waitForTimeout(200);
  const before = await look(page);
  await tab(page, 'Method');
  const name = page.locator('.page table.grid tbody input').first(), was = await name.inputValue();
  await name.fill(`${was} XYZ`); await name.press('Tab');
  await tab(page, 'Spectra'); await page.locator('#spectra').waitFor(); await page.waitForTimeout(200);
  assert.notEqual(await look(page), before, 'the map still shows the old name');
  await undo(page); await page.waitForTimeout(200);
  assert.equal(await look(page), before, 'undo brings the old name back');
});

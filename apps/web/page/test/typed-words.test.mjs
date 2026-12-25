// A word typed where a number belongs is refused, and nothing that stood there is lost.
import assert from 'node:assert/strict';
import { check, open, press, tab, toast, trace, type } from './page.mjs';

const answer = async (page, text) => { await page.locator('.ask input').fill(text); await page.keyboard.press('Enter'); await page.locator('.ask').waitFor({ state: 'detached' }); };

check('a word leaves the amounts of marked runs alone, an empty box empties them', '', async (page) => {
  await open(page, [trace('Std 5.csv', [[2, 50]]), trace('Std 10.csv', [[2, 100]])]);
  await page.waitForSelector('#chart'); await tab(page, 'Sequence');
  const amount = (row) => page.locator('[aria-label^="Amount"][aria-label$=", row ' + row + '"]');
  await type(amount(1), '5'); await type(amount(2), '10');
  await page.getByLabel('Select every run').check();
  await press(page, 'Set amount'); await answer(page, 'abc');
  assert.equal(await toast(page), 'Amount needs a number');
  assert.deepEqual([await amount(1).inputValue(), await amount(2).inputValue()], ['5', '10']);
  await press(page, 'Set amount'); await answer(page, '7,5');
  assert.deepEqual([await amount(1).inputValue(), await amount(2).inputValue()], ['7.5', '7.5']);
  await press(page, 'Set amount'); await answer(page, '');
  assert.deepEqual([await amount(1).inputValue(), await amount(2).inputValue()], ['', '']);
});

check('a word leaves a limit alone', '', async (page) => {
  await page.getByRole('button', { name: 'Try the demo', exact: true }).click(); await page.waitForSelector('#chart');
  await tab(page, 'Checks'); const says = page.locator('.fault p').first(), before = await says.innerText();
  await press(page, 'Change the limit'); await answer(page, 'abc');
  assert.match(await toast(page), /needs a number, not “abc”/); assert.equal(await says.innerText(), before);
});

check('without a limit for the error no standard is red', '', async (page) => {
  await page.getByRole('button', { name: 'Try the demo', exact: true }).click(); await page.waitForSelector('#chart');
  await tab(page, 'Method'); await type(page.getByLabel('Error at most (%)'), '0.0001');
  await tab(page, 'Calibration'); assert.ok(await page.locator('.page td.no').count() > 3, 'a tiny limit reddens them');
  await tab(page, 'Method'); await type(page.getByLabel('Error at most (%)'), '');
  await tab(page, 'Calibration'); assert.equal(await page.locator('.page table td.no').count(), 0);
});

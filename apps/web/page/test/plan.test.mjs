// Planning the next gradient, as a person does it. The mixture is an example, so what another gradient
// really does is known: the engine can write that run too.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { check, cli, command, open, out, press, save, tab, trace, type, undo } from './page.mjs';

const says = (page) => page.locator('.pl-says h2').innerText();
const words = (page) => page.locator('#plan-words').innerText();
const gradient = (page) => page.locator('#plan-try').inputValue();
const demo = async (page) => { await press(page, 'Plan a gradient'); await page.waitForSelector('#plan-map'); await page.waitForTimeout(80); };

check('Three example runs give a plan, and its peaks are matched although two change places', '', async (page) => {
  await demo(page);
  assert.equal(await says(page), '35% to 95% in 3.3 min should separate everything');
  assert.match(await words(page), /^Every pair separated Lowest resolution 2\.5/);
  assert.equal(await gradient(page), '0 35, 3.3 95');
  const row = (n) => page.getByLabel(new RegExp(`^Peak ${n} in `)).evaluateAll((l) => l.map((s) => s.selectedOptions[0].textContent.split(',')[0]));
  assert.deepEqual([await row(6), await row(7)], [['5.17 min', '9.71 min', '6.49 min'], ['5.47 min', '9.59 min', '6.41 min']]);
});

check('The map, the buttons, the field and the handles all choose a gradient, and Undo goes back', '', async (page) => {
  await demo(page);
  await press(page, 'Most room');
  const roomy = await gradient(page);
  assert.notEqual(roomy, '0 35, 3.3 95');
  // The grey middle of the map, where two peaks change places.
  const b = await page.locator('#plan-map').boundingBox();
  await page.mouse.click(b.x + 54 + (b.width - 56) * 0.6, b.y + 120);
  assert.match(await words(page), /^Not separated/);
  await undo(page);
  assert.equal(await gradient(page), roomy);
  await type(page.locator('#plan-try'), '0 10, 2 10, 9 95');
  assert.match(await words(page), /Lowest resolution/);
  const c = await page.locator('#plan-chart').boundingBox(), y = (v) => c.y + c.height - 36 - (v / 100) * (c.height - 52);
  await page.mouse.move(c.x + 12, y(10)); await page.mouse.down(); await page.mouse.move(c.x + 12, y(20)); await page.mouse.move(c.x + 12, y(30)); await page.mouse.up();
  assert.match(await gradient(page), /^0 (29|30|31), 2 10, 9 95$/);
  await undo(page);
  assert.equal(await gradient(page), '0 10, 2 10, 9 95');
  await type(page.locator('#plan-try'), 'fast');
  assert.match(await page.locator('.toast').innerText(), /minutes and percent/);
  assert.equal(await gradient(page), '0 10, 2 10, 9 95');
});

check('The arrow keys walk over the map', '', async (page) => {
  await demo(page);
  await page.locator('#plan-map').focus();
  await page.keyboard.press('ArrowRight'); await page.keyboard.press('ArrowDown');
  assert.equal(await gradient(page), '0 33, 3.6 95');
  assert.match(await page.locator('#said').textContent(), /33% to 95% in 3\.6 min\. Safe/);
  await tab(page, 'Audit trail');
  assert.match(await page.locator('.page').innerText(), /Look at 33% to 95% in 3\.6 min/);
});

check('A wrong match is noticed, nothing stays safe, and choosing the right peak swaps them back', '', async (page) => {
  await demo(page);
  const pick = page.getByLabel(/^Peak 2 in Scouting 2/), right = await pick.inputValue();
  await pick.selectOption({ index: 5 });
  assert.equal(await says(page), 'Some peaks are probably matched wrongly');
  assert.match(await page.locator('.pl-part').last().innerText(), /belongs to another compound/);
  assert.equal(await page.getByRole('button', { name: 'Fastest' }).count(), 0);
  await pick.selectOption(right);
  assert.equal(await says(page), '35% to 95% in 3.3 min should separate everything');
});

check('From one’s own files: every step says what is missing, and the plan survives saving', '', async (page) => {
  await open(page, [trace('quick.csv', [[3.26, 40], [4.14, 90], [5.17, 60]]), trace('slow.csv', [[4.63, 40], [6.84, 90], [9.71, 60]])]);
  await tab(page, 'Plan');
  assert.match(await page.locator('.pl-says').innerText(), /Choose two or more runs/);
  await press(page, 'Choose the runs'); await press(page, 'Use 2 runs');
  assert.match(await page.locator('.pl-says').innerText(), /Fill in the gradient of every run/);
  for (const [run, minutes] of [['quick', '5'], ['slow', '15']]) for (const [what, v] of [['From', '5'], ['To', '95'], ['Minutes', minutes]]) await type(page.getByLabel(`${what}, ${run}`), v);
  assert.match(await page.locator('.pl-says').innerText(), /dead time/);
  await type(page.getByLabel('Dead time (min)'), '1');
  assert.match(await page.locator('.pl-says').innerText(), /dwell volume/);
  await type(page.getByLabel('Dwell time (min)'), '0.8');
  assert.match(await says(page), /should separate everything$/);
  assert.match(await page.locator('.pl-says').innerText(), /cannot be noticed/);
  await type(page.getByLabel('Name, compound 1'), 'Rutin');
  const file = await save(page, 'plan.isocratic'), said = await says(page);
  assert.match(cli('verify', file), /intact: (yes|true)/i);
  assert.equal(JSON.parse(readFileSync(file, 'utf8')).method.plan.compounds[0].name, 'Rutin');
  await open(page, [file]);
  await tab(page, 'Plan');
  assert.equal(await says(page), said);
  assert.equal(await page.getByLabel('Name, compound 1').inputValue(), 'Rutin');
  // A gradient with a hold, written as steps, and a run taken out again.
  await press(page, 'Steps'); await type(page.getByLabel('Steps, quick'), '0 5, 0.5 5, 5.5 95');
  assert.match(await page.locator('.pl-map').innerText(), /Safe/);
  await page.getByRole('button', { name: 'Take slow out' }).click();
  assert.match(await page.locator('.pl-says').innerText(), /Choose two or more runs/);
});

check('The page and the terminal come to the same plan', '', async (page) => {
  await demo(page);
  const p = JSON.parse(cli('plan', 'demo', '--json'));
  assert.equal(await gradient(page), p.map.fastest.program.map((s) => s.join(' ')).join(', '));
  const file = join(out, 'plan.json'); writeFileSync(file, JSON.stringify({ ...p.plan, try: [[0, 20], [6, 95]] }));
  await type(page.locator('#plan-try'), '0 20, 6 95');
  assert.ok((await words(page)).includes(JSON.parse(cli('plan', file, '--json')).try.resolution.toFixed(2)));
});

check('On a phone nothing sticks out', '', async (page) => {
  await demo(page);
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  const b = await page.locator('#plan-map').boundingBox();
  await page.mouse.click(b.x + b.width / 3, b.y + 100);
  assert.notEqual(await gradient(page), '0 35, 3.3 95');
}, { width: 390, height: 844 });

check('It opens from the command list too', '#demo', async (page) => {
  await command(page, 'scouting');
  await page.waitForSelector('#plan-map');
});

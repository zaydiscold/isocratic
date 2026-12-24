// The starting points: what a person works on, usual methods, and what a curve change did.
import assert from 'node:assert/strict';
import { describe } from 'node:test';
import { check, press, tab, undo, type } from './page.mjs';

const start = async (page) => { await page.goto(page.url().split('#')[0]); await page.waitForSelector('.start'); };

describe('starting points', { concurrency: 4 }, () => {

check('the opening page asks what you work on, and each card opens its made-up example', '', async (page) => {
  const cards = page.locator('.kit-card');
  assert.equal(await cards.count(), 6);
  const text = await page.locator('.kits').innerText();
  for (const name of ['Drug assay and impurities', 'Peptides and oligos', 'Proteins', 'GC and forensics', 'Food, water and environment', 'Teaching lab']) assert.match(text, new RegExp(name));
  // GC opens the seized drug pair on Compare.
  await page.locator('.kit-card', { hasText: 'GC and forensics' }).click();
  await page.waitForSelector('#two');
  assert.equal(await page.locator('.main').getAttribute('data-page'), 'Compare');
  assert.match(await page.locator('.tw-pick').innerText(), /Exhibit 4A/);
  // Teaching lab opens the scouting runs on Plan.
  await start(page);
  await page.locator('.kit-card', { hasText: 'Teaching lab' }).click();
  await page.waitForSelector('#plan-map');
  assert.equal(await page.locator('.main').getAttribute('data-page'), 'Plan');
  assert.match(await page.locator('.main').innerText(), /35% to 95% in 3\.3 min/);
  // Food opens the built-in sequence on Results.
  await start(page);
  await page.locator('.kit-card', { hasText: 'Food, water and environment' }).click();
  await page.waitForSelector('.main[data-page="Results"]');
  assert.match(await page.locator('.page').innerText(), /Filter coffee/);
  assert.match(await page.locator('.page').innerText(), /Caffeine/);
});

check('the other three cards open a pair or the thirty runs', '', async (page) => {
  await page.locator('.kit-card', { hasText: 'Proteins' }).click();
  await page.waitForSelector('#two');
  assert.match(await page.locator('.tw-pick').innerText(), /Antibody/);
  await start(page);
  await page.locator('.kit-card', { hasText: 'Peptides and oligos' }).click();
  await page.waitForSelector('#two');
  assert.match(await page.locator('.tw-pick').innerText(), /Peptide/);
  await start(page);
  await page.locator('.kit-card', { hasText: 'Drug assay and impurities' }).click();
  await page.waitForSelector('#two');
  assert.match(await page.locator('.tw-pick').innerText(), /E-liquid/);
});

check('a usual method fills limits, names its source, confirms an overwrite and undoes as one step', '#demo', async (page) => {
  await tab(page, 'Method');
  assert.equal(await page.locator('.kit-tpl').count(), 6);
  const tpl = page.locator('.kit-tpl', { hasText: 'System suitability' });
  assert.match(await tpl.innerText(), /USP ⟨621⟩/);
  assert.match(await tpl.getAttribute('title'), /https:\/\/www\.usp\.org\//);
  await tpl.click();
  assert.equal(await page.getByLabel('Tailing at least').inputValue(), '0.8');
  assert.equal(await page.getByLabel('Tailing at most').inputValue(), '1.8');
  assert.equal(await page.getByLabel('Spread of repeats at most (%)').inputValue(), '0.73');
  await undo(page);
  assert.equal(await page.getByLabel('Spread of repeats at most (%)').inputValue(), '');
  assert.equal(await page.getByLabel('Tailing at most').inputValue(), '1.8');
  // A value the person set is not overwritten until confirmed.
  await type(page.getByLabel('Tailing at most'), '2.2');
  await tpl.click();
  await page.getByRole('button', { name: 'Keep mine' }).click();
  assert.equal(await page.getByLabel('Tailing at most').inputValue(), '2.2');
  await tpl.click();
  await page.getByRole('button', { name: 'Apply template' }).click();
  assert.equal(await page.getByLabel('Tailing at most').inputValue(), '1.8');
  assert.equal(await page.getByLabel('Tailing at least').inputValue(), '0.8');
  await undo(page);
  assert.equal(await page.getByLabel('Tailing at most').inputValue(), '2.2');
  assert.equal(await page.getByLabel('Spread of repeats at most (%)').inputValue(), '');
});

check('ICH thresholds, M10, USP 905 and protein aggregates fill the method fields', '#demo', async (page) => {
  await tab(page, 'Method');
  // Protein aggregates: percent of total area over the main peak.
  await page.locator('.kit-tpl', { hasText: 'Protein aggregates' }).click();
  await tab(page, 'Results');
  await page.getByRole('button', { name: 'Impurities', exact: true }).click();
  assert.match(await page.locator('.page').innerText(), /Percent by area against all peaks that count/);
  await tab(page, 'Calibration');
  assert.equal(await page.getByRole('button', { name: 'Area', exact: true }).getAttribute('aria-pressed'), 'true');
  await tab(page, 'Method');
  await page.locator('.kit-tpl', { hasText: 'ICH Q3A' }).click();
  await page.getByRole('button', { name: 'Apply template' }).click();
  assert.equal(await page.getByLabel('Report above (%)').inputValue(), '0.05');
  await page.locator('.kit-tpl', { hasText: 'ICH Q3B' }).click();
  await page.getByRole('button', { name: 'Apply template' }).click();
  assert.equal(await page.getByLabel('Report above (%)').inputValue(), '0.1');
  await page.locator('.kit-tpl', { hasText: 'ICH M10' }).click();
  await page.getByRole('button', { name: 'Apply template' }).click();
  assert.equal(await page.getByLabel('Error at most (%)').inputValue(), '15');
  await tab(page, 'Calibration');
  assert.equal(await page.getByRole('button', { name: '1/x²', exact: true }).getAttribute('aria-pressed'), 'true');
  await tab(page, 'Method');
  await page.locator('.kit-tpl', { hasText: 'Uniformity of dosage units' }).click();
  assert.ok(await page.getByLabel('Compound to judge').inputValue());
});

check('changing the curve or the weighting says in one line what moved', '#demo', async (page) => {
  await tab(page, 'Calibration');
  await press(page, 'Through zero');
  const one = await page.locator('.kit-note').innerText();
  assert.match(one, /^Curve: Through zero\. Slope [\d.,]+ to [\d.,]+, Caffeine in Filter coffee [\d.,]+ to [\d.,]+ mg\/L\.$/);
  await press(page, '1/x²');
  const two = await page.locator('.kit-note').innerText();
  assert.match(two, /^Weighting: 1\/x²\. Slope [\d.,]+ to [\d.,]+, Caffeine in Filter coffee [\d.,]+ to [\d.,]+ mg\/L\.$/);
  // The line is below the controls and stays to one line of text.
  assert.equal(await page.locator('.kit-note').evaluate((n) => n.nextElementSibling.className), 'page');
});

});

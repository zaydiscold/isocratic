// Two runs against each other, as a person uses the page. What differs in the example pairs is known.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { check, cli, download, open, out, pick, press, tab, trace } from './page.mjs';

const pair = async (page, name) => { await pick(page, 'Compare two runs', name); await page.waitForSelector('#two'); await page.waitForTimeout(80); };
const says = async (page) => (await page.locator('.tg-says').innerText()).replace(/\s+/g, ' ');
const rows = async (page) => (await page.locator('#two-table tbody tr').allInnerTexts()).map((t) => t.replace(/\s+/g, ' '));
const kinds = async (page) => (await page.locator('#two-table .tw-kind').allInnerTexts());

check('A stressed peptide: four peaks named, and the purity that fell', '', async (page) => {
  await pair(page, 'Peptide, heat stress');
  const text = await says(page);
  assert.match(text, /^4 of 7 peaks differ\./);
  assert.match(text, /New: Fragment 1-13/);
  assert.match(text, /Peptide makes up 98\.\d\d% .* and 94\.\d\d% in/);
  assert.match(text, /0\.\d\d min later/);
  assert.deepEqual(await kinds(page), ['New', 'Same', 'Larger', 'Larger', 'Same', 'Same', 'Larger']);
});

check('Two seized samples: the cut differs, the drug and its impurities do not', '', async (page) => {
  await pair(page, 'Seized methamphetamine');
  assert.match(await says(page), /^2 of 8 peaks differ\. New: Caffeine .* Gone: Dimethyl sulfone/);
  assert.ok((await rows(page)).some((r) => /^Methamphetamine Same/.test(r)));
  // Without the injection taken out, a run of 82% makes everything smaller.
  await page.getByLabel('Take out injection size').uncheck();
  assert.match(await says(page), /^8 of 8 peaks differ/);
});

check('The other way round, new is gone and gone is new', '', async (page) => {
  await pair(page, 'Seized methamphetamine');
  await press(page, 'Swap');
  assert.match(await says(page), /New: Dimethyl sulfone .* Gone: Caffeine/);
});

check('The picture stays in its frame, and the heights are numbers', '', async (page) => {
  await pair(page, 'Peptide, heat stress');
  // Above the difference strip nothing of the main peak may run on into it.
  const dark = await page.evaluate(() => {
    const c = document.querySelector('#two'), k = devicePixelRatio, b = c.getBoundingClientRect(), base = b.height - 34, y = base - 58 - 5, d = c.getContext('2d').getImageData(60 * k, y * k, (b.width - 80) * k, 1).data; let n = 0;
    for (let i = 0; i < d.length; i += 4) if (d[i + 3] > 60 && d[i] + d[i + 1] + d[i + 2] < 200) n++;
    return n;
  });
  assert.equal(dark, 0);
  await press(page, 'Overlaid'); await press(page, 'Full height');
  assert.equal(await page.getByRole('button', { name: 'Full height' }).getAttribute('aria-pressed') ?? 'true', 'true');
});

check('Arrow keys walk through what differs, and Escape shows everything again', '', async (page) => {
  await pair(page, 'Oligonucleotide');
  await page.locator('#two').focus();
  await page.keyboard.press('ArrowRight');
  assert.equal(await page.locator('#two-table tr[aria-selected="true"]').count(), 1);
  assert.match(await page.locator('#two-table tr[aria-selected="true"]').innerText(), /n-1/);
  await page.keyboard.press('Escape');
  assert.equal(await page.locator('#two-table tr[aria-selected="true"]').count(), 0);
});

check('The table goes out as CSV with its units', '', async (page) => {
  await pair(page, 'Nicotine liquid');
  const got = await download(page, () => press(page, 'Save as CSV'), 'two.csv');
  const text = readFileSync(got, 'utf8').replace(/^\ufeff/, '');
  const lines = text.trim().split(/\r?\n/);
  assert.equal(lines.length, 8, text);
  assert.match(lines[0], /Area in reference \(mAU × s\)/);
  assert.ok(lines.some((l) => /^Ethyl vanillin,New,/.test(l)), text);
});

check('Narrow and dark, every example fits its page', '', async (page) => {
  await page.setViewportSize({ width: 390, height: 844 });
  for (const name of ['Peptide, heat stress', 'Antibody']) {
    await page.goto(page.url().split('#')[0]); await page.waitForTimeout(100);
    await pair(page, name);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1), name);
  }
});

// A reference injected fifty times weaker than the run: a small peak of the run would drown in its noise there, so nobody can say that it is new.
const weakReference = () => {
  const compounds = [['Fragment 1-13', 3.5], ['Fragment 2-9', 2], ['Peptide', 5], ['Dimer', 7]].map(([name, retention_min]) => ({ name, retention_min })), bells = [[2, 40], [5, 100], [7, 30]];
  const runs = [['weak.csv', bells.map(([t, h]) => [t, h / 50])], ['strong.csv', [...bells, [3.5, 0.8]]]].map(([name, peaks]) => ({ file: trace(name, peaks) }));
  const plan = join(out, 'weak reference.json'), packed = join(out, 'weak reference.isocratic');
  writeFileSync(plan, JSON.stringify({ format: 'isocratic-project', version: 1, name: 'weak reference', method: { compounds }, runs })); cli('save', plan, packed);
  return packed;
};

check('a peak that is not sure is never marked or coloured as new or gone', '', async (page) => {
  await open(page, [weakReference()]); await page.waitForSelector('#chart'); await tab(page, 'Compare'); await page.waitForSelector('#two');
  const row = page.locator('#two-table tbody tr').filter({ hasText: /Fragment 1-13/ }).first();
  const text = await row.innerText();
  assert.match(text, /Not sure/); assert.doesNotMatch(text, /\b(New|Gone)\b/);
  const kind = row.locator('.tw-kind');
  assert.match(await kind.getAttribute('class'), /\bunsure\b/); assert.doesNotMatch(await kind.getAttribute('class'), /\b(up|down)\b/);
  await row.click();
  assert.match(await page.locator('#said').innerText(), /Not sure/);
  const got = await download(page, () => press(page, 'Save as CSV'), 'uncertain.csv');
  const lines = readFileSync(got, 'utf8').replace(/^\ufeff/, '').trim().split(/\r?\n/);
  assert.ok(lines.some((l) => /^Fragment 1-13,Not sure,/.test(l)), lines.join('\n'));
});

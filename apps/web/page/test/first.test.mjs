// The first five minutes: links, the Compare and Together defaults, and names kept on Swap.
import assert from 'node:assert/strict';
import { check, open, pick, press, tab, trace } from './page.mjs';

const LINKS = [
  ['Source', 'https://github.com/zaydiscold/isocratic'],
  ['How accurate it is', 'https://github.com/zaydiscold/isocratic/blob/main/docs/accuracy.md'],
  ['Download', 'https://github.com/zaydiscold/isocratic/releases/latest'],
  ['Report a file it refused', 'https://github.com/zaydiscold/isocratic/issues/new'],
];

check('the opening page links out, finds them by help, source, download and report, and makes no request', '', async (page) => {
  const links = page.locator('.links a');
  assert.equal(await links.count(), 4);
  for (const [i, [text, href]] of LINKS.entries()) {
    const link = links.nth(i);
    assert.equal(await link.innerText(), text);
    assert.equal(await link.getAttribute('href'), href);
    assert.equal(await link.getAttribute('target'), '_blank');
    assert.match(await link.getAttribute('rel'), /noopener/);
  }
  const tops = await links.evaluateAll((list) => list.map((a) => Math.round(a.getBoundingClientRect().top)));
  assert.equal(new Set(tops).size, 1, 'the links stand in one line');
  const finds = async (text) => {
    await page.keyboard.press('ControlOrMeta+k'); await page.keyboard.type(text);
    const found = await page.locator('#commands li').allInnerTexts();
    await page.keyboard.press('Escape'); return found;
  };
  assert.deepEqual((await finds('help')).map((t) => t.split('\n')[0]), ['Show me around: a quick tour (help)', ...LINKS.map((l) => l[0])]);
  for (const [word, label] of [['source', 'Source'], ['download', 'Download'], ['report', 'Report a file it refused']]) {
    assert.ok((await finds(word)).some((t) => t.startsWith(label)), word);
  }
  const asked = [];
  page.on('request', (r) => { if (/^https?:/.test(r.url())) asked.push(r.url()); });
  await page.goto(page.url().split('#')[0]); await page.waitForSelector('.start'); await page.waitForTimeout(80);
  assert.deepEqual(asked, [], 'plain links ask for nothing');
});

check('Compare opens on two samples in the demo, and never a standard beside a sample by default', '#demo', async (page) => {
  await tab(page, 'Compare'); await page.waitForSelector('#two');
  const picked = (label) => page.getByLabel(label).evaluate((s) => s.options[s.selectedIndex].text);
  assert.equal(await picked('Reference run'), '9. Filter coffee');
  assert.equal(await picked('Run to compare'), '10. Decaf coffee');
  // With two standards and a sample, the two standards are shown.
  await page.goto(page.url().split('#')[0]); await page.waitForSelector('.start');
  const peaks = [[3, 40], [6, 20]];
  await open(page, [trace('01 Standard 1 mg per L.csv', peaks), trace('02 Standard 5 mg per L.csv', peaks), trace('03 Sample.csv', peaks)]);
  await page.waitForSelector('#chart'); await tab(page, 'Compare'); await page.waitForSelector('#two');
  const a = await picked('Reference run'), b = await picked('Run to compare');
  assert.ok(!/Sample/.test(a + b) && /Standard/.test(a) && /Standard/.test(b), `${a} / ${b}`);
  // With only a standard and a sample, those two are shown.
  await page.goto(page.url().split('#')[0]); await page.waitForSelector('.start');
  await open(page, [trace('01 Standard 1 mg per L.csv', peaks), trace('02 Sample.csv', peaks)]);
  await page.waitForSelector('#chart'); await tab(page, 'Compare'); await page.waitForSelector('#two');
  assert.match(await picked('Reference run') + ' / ' + await picked('Run to compare'), /Standard.*Sample|Sample.*Standard/);
});

check('Swap keeps the names on matched peaks', '', async (page) => {
  await pick(page, 'Compare two runs', 'Peptide, heat stress'); await page.waitForSelector('#two'); await page.waitForTimeout(80);
  await press(page, 'Swap'); await page.waitForTimeout(80);
  const said = await page.locator('.tg-says').innerText();
  assert.doesNotMatch(said, /\d+\.\d+ min by/);
  assert.match(said, /Dimer/); assert.match(said, /Oxidised/); assert.match(said, /Deamidated/);
  const rows = await page.locator('#two-table tbody tr').allInnerTexts();
  assert.ok(rows.some((r) => /\bDimer\b/.test(r)), rows.join('\n'));
  assert.ok(rows.every((r) => !/^\d+\.\d+ min\b/.test(r)), rows.join('\n'));
});

check('Together on the demo opens on its standards, and marks only the weakest', '#demo', async (page) => {
  await tab(page, 'Together'); await page.waitForSelector('#together'); await page.waitForTimeout(80);
  const said = await page.locator('.tg-says').innerText();
  assert.match(said, /Six standards of four compounds, at six amounts/);
  assert.doesNotMatch(said, /too few|too unlike|to look at|do(es)? not line up/);
  assert.deepEqual(await page.locator('.tg-list button b').allInnerTexts(), ['Standard 1 mg per L']);
});

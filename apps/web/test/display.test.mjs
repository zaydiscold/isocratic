// What the page shows: scales that hold, one verdict per amount, and marks only where they mean something.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { check, command, download, open, out, pick, press, tab, trace } from './page.mjs';

/** Every line and every text in a picture, with their places. */
const drawn = (svg) => ({
  texts: [...svg.matchAll(/<text x="([\d.-]+)" y="([\d.-]+)"[^>]*fill="(?!none)[^>]*text-anchor="(\w+)"[^>]*>([^<]*)</g)].map(([, x, y, anchor, text]) => ({ x: +x, y: +y, anchor, text })),
  paths: [...svg.matchAll(/<path d="([^"]*)" fill="none"/g)].map(([, d]) => [...d.matchAll(/([ML])([\d.-]+) ([\d.-]+)/g)].map(([, how, x, y]) => ({ how, x: +x, y: +y }))),
});
/** The bar that stands in for an axis: its height on the page and what it says. */
function bar({ texts, paths }) {
  const cap = paths.find((p) => p.length === 6 && p.every((q, i) => q.how === (i % 2 ? 'L' : 'M')) && p[0].y === p[1].y && p[2].x === p[3].x && p[4].y === p[5].y);
  assert.ok(cap, 'there is a scale bar');
  const beside = texts.filter((t) => t.anchor === 'end' && t.x < cap[2].x && t.y > cap[2].y && t.y < cap[3].y).map((t) => t.text);
  return { high: cap[3].y - cap[2].y, value: +beside[0].replaceAll(',', ''), units: beside[1], x: cap[2].x };
}

check('stacked runs have a scale bar that holds, and no axis with numbers', '', async (page) => {
  // Peaks of 120, 60 and 30 mAU, as they were written into the files.
  const heights = [120, 60, 30]; await open(page, heights.map((h, i) => trace(`run ${i + 1}.csv`, [[4, h]], 'Time (min),Signal (mAU)'))); await page.waitForSelector('#chart');
  await press(page, 'Stacked');
  const now = drawn(readFileSync(await download(page, () => pick(page, 'Figure', /SVG/), 'stack.svg'), 'utf8')), b = bar(now);
  assert.equal(b.units, 'mAU');
  assert.match(String(b.value), /^[125]0*$/, 'a round height');
  // Only the scale bar stands left of the traces: nothing there can be read as an axis.
  assert.deepEqual(now.texts.filter((t) => t.anchor === 'end' && t.x < 58).map((t) => t.text), [String(b.value), 'mAU']);
  const traces = now.paths.filter((p) => p.length > 200); assert.equal(traces.length, 3);
  const tall = traces.map((p) => Math.max(...p.map((q) => q.y)) - Math.min(...p.map((q) => q.y))).sort((p, q) => q - p);
  heights.forEach((h, i) => assert.ok(Math.abs(tall[i] / (b.high / b.value) - h) < h * 0.02, `${tall[i]} px at ${b.high} px for ${b.value} should be ${h} mAU`));
  // One run needs no bar: its axis is true.
  await press(page, 'One');
  const alone = drawn(readFileSync(await download(page, () => pick(page, 'Figure', /SVG/), 'one.svg'), 'utf8'));
  assert.ok(alone.texts.filter((t) => t.anchor === 'end' && t.x < 58).length > 3, 'numbers on the axis');
});

check('the report shows all runs together with the same scale bar', '#demo', async (page) => {
  await page.evaluate(() => { window.print = () => {}; });
  await command(page, 'Print'); await press(page, 'Continue');
  const svg = await page.locator('#report .curve.wide svg').first().evaluate((s) => s.outerHTML), b = bar(drawn(svg));
  assert.equal(b.units, 'mAU'); assert.ok(b.high > 15 && b.value > 0);
});

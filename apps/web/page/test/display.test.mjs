// What the page shows: scales that hold, one verdict per amount, and marks only where they mean something.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { check, command, download, open, out, pick, press, tab, trace, type } from './page.mjs';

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

/** What Review says about the amount of one compound in one run: its word and its causes. */
const inReview = async (page, run, compound) => {
  await page.locator('.run', { hasText: run }).first().click(); await tab(page, 'Review');
  await page.locator('.table tbody tr', { hasText: compound }).first().click();
  const box = page.locator('#verdict'); return (await box.count()) ? { word: await box.locator('b').innerText(), text: await box.innerText(), red: await page.locator('#amount.no').count() === 1 } : null;
};
check('Review and Results say the same about every amount', '#demo', async (page) => {
  await tab(page, 'Results');
  const heads = await page.locator('.page thead th').allInnerTexts(), rows = page.locator('.page tbody tr'), seen = [];
  for (let i = 0; i < await rows.count(); i++) {
    const cells = await rows.nth(i).locator('td').allInnerTexts(); if (!/^Sample/.test(cells[1])) continue;
    cells.slice(2).forEach((text, c) => { if (!/none/.test(text)) seen.push({ run: cells[0], compound: heads[c + 2].split(' (')[0], off: /not usable/.test(text) }); });
  }
  // The last check of the demo reads theophylline low, and nothing else: only the two teas hold any.
  assert.deepEqual([...new Set(seen.filter((x) => x.off).map((x) => x.compound))], ['Theophylline']); assert.equal(seen.filter((x) => x.off).length, 2); assert.ok(seen.length > 12);
  for (const x of seen) {
    const said = await inReview(page, x.run, x.compound);
    assert.ok(x.off ? said.word === 'Not usable' : ['No failed checks', 'Look'].includes(said.word), `${x.compound} in ${x.run}: ${said.word}`); assert.equal(said.red, x.off);
  }
  // One cause, in the same words on all three pages, and one click from the amount to the check.
  const cause = 'Check 10 mg per L (run 14) read Theophylline 17.8% too low'; assert.ok((await inReview(page, 'Black tea', 'Theophylline')).text.includes(cause));
  await tab(page, 'Results'); assert.ok((await page.locator('.why-not').innerText()).includes(cause)); assert.match(heads.find((h) => h.startsWith('Theophylline')), /run 14\) read 17\.8% too low/);
  // On paper the failed check has its run, its value and its limit.
  await page.evaluate(() => { window.print = () => {}; }); await press(page, 'Report'); await press(page, 'Continue');
  const paper = await page.locator('#report table', { hasText: 'Limit' }).first().locator('tr').evaluateAll((l) => l.map((t) => [...t.cells].map((c) => c.textContent)));
  assert.deepEqual(paper, [['Run', 'Compound', 'Check', 'Value', 'Limit'], ['Check 10 mg per L (run 14)', 'Theophylline', 'Error %', '−17.8%', 'at most 15']]);
  await tab(page, 'Review'); await page.getByRole('button', { name: 'See the check' }).click();
  assert.equal(await page.locator('.fault h2').innerText(), `${cause}.`); assert.equal(await page.evaluate(() => document.activeElement.className), 'fault hard');
});

/** Ten standards and checks and six samples of two compounds. The first peak is wide: too few plates in every run. The noise differs, or the check would be a copy of a standard. */
function wide() {
  const n = 2400, run = (name, amount) => { let text = 'Time (min),Signal (mAU)\n'; for (let i = 0; i <= n; i++) { const t = i / 200, g = (c, s) => Math.exp(-0.5 * ((t - c) / s) ** 2); text += `${t},${(amount * (2 * g(3, 0.08) + 4 * g(8, 0.09)) + Math.sin(i * 1.7 + parseInt(name)) * 0.004).toFixed(5)}\n`; } const file = join(out, `${name}.csv`); writeFileSync(file, text); return file; };
  return [...[1, 2, 5, 10, 20, 50].map((a, i) => run(`${String(i + 1).padStart(2, '0')} Standard ${a} mg per L`, a)), ...[7, 8, 9].map((i) => run(`${String(i).padStart(2, '0')} Lot ${i}`, i * 2)), run('10 Check 10 mg per L', 10)];
}
const nameTwo = async (page) => { await page.locator('.run', { hasText: 'Standard 50' }).click(); for (const [i, n] of ['Early', 'Late'].entries()) { await page.locator('.table tbody tr').nth(i).click(); await press(page, 'Name this peak'); await page.keyboard.type(n); await page.keyboard.press('Enter'); await page.locator('.table tbody tr', { hasText: n }).waitFor(); } };
check('one missed limit is one sentence, one picture and one way to change it', '', async (page) => {
  await open(page, wide()); await page.waitForSelector('#chart'); await nameTwo(page);
  // 5.545 (3 / 0.1884)^2 = 1,406 plates in a bell of that width, against the usual limit of 2,000.
  await tab(page, 'Checks'); assert.equal(await page.locator('.fault').count(), 1);
  assert.equal(await page.locator('.fault h2').innerText(), 'Early has fewer plates than the limit in all 7 standards and checks.');
  assert.match(await page.locator('.fault p').innerText(), /^1,\d{3}( to 1,\d{3})?\. The limit is 2,000\. It is the one Isocratic starts with/);
  assert.equal(await page.locator('.against i.v.out').count(), 7); assert.match(await page.locator('.against').getAttribute('aria-label'), /7 of 7 values miss the limit of 2,?000/);
  // No row is filled, no run in the list is coloured, and the tab counts one thing to look at.
  assert.equal(await page.locator('td.fail').count(), 0); assert.equal(await page.locator('td.no').count(), 7);
  assert.equal(await page.locator('.dot.bad, .dot.look').count(), 0); assert.equal(await page.locator('.count').innerText(), '1');
  assert.equal(await page.locator('.every').innerText(), 'Few plates of Early in the standards and checks');
  // Results says it once, over the compound it is about.
  await tab(page, 'Results'); assert.match(await page.locator('.page thead').innerText(), /Early \(mg\/L\)\s+Few plates in the standards and checks/); assert.doesNotMatch(await page.locator('.page tbody').innerText(), /plates|Look/);
  // The limit is one click away, and the change is on record.
  await page.locator('.every').click(); await press(page, 'Change the limit'); await page.keyboard.type('1000'); await page.keyboard.press('Enter');
  assert.equal(await page.locator('.fault, .every, .count').count(), 0); assert.match(await page.locator('.bar').innerText(), /Everything passes|What was tested passes/);
  await tab(page, 'Audit'); assert.match(await page.locator('.page tbody tr').first().innerText(), /Change method\s+Plates at least: 1,?000/);
  await tab(page, 'Method'); await type(page.getByLabel('Plates at least'), '1500'); await tab(page, 'Checks');
  assert.match(await page.locator('.fault p').innerText(), /The limit is 1,?500\.$/, 'a limit somebody set is theirs');
});

/** A run of bells on a flat line, written as a spreadsheet would. */
function bells(name, list, end = 10) {
  let text = 'Time (min),Signal (mAU)\n'; const n = Math.round(end * 200);
  for (let i = 0; i <= n; i++) { const t = i / 200; text += `${t},${(list.reduce((v, [c, h, s = 0.08]) => v + h * Math.exp(-0.5 * ((t - c) / s) ** 2), 0) + Math.sin(i * 1.7) * 0.004).toFixed(5)}\n`; }
  const file = join(out, `${name}.csv`); writeFileSync(file, text); return file;
}
check('a warning sign stands only where somebody would use the number', '', async (page) => {
  // A tall peak, two traces of 0.4% each that share a valley, and a tall peak that the end of the run cuts off.
  await open(page, bells('Lot 12', [[3, 100], [5, 0.6], [5.3, 0.6], [9.95, 40]])); await page.waitForSelector('#chart');
  await tab(page, 'Method'); await press(page, 'Drop line'); await tab(page, 'Review');
  const signs = () => page.locator('.table tbody tr').evaluateAll((l) => l.map((t) => [t.cells[1].textContent, t.querySelector('.care[role=img]')?.title ?? ''])), rows = await signs();
  assert.deepEqual(rows.map((r) => (+r[0]).toFixed(1)), ['3.0', '5.0', '5.3', '9.9']);
  assert.deepEqual(rows.map((r) => !!r[1]), [false, false, false, true]); assert.match(rows[3][1], /^Cut off: the run ends on this peak/);
  // What was left off the table is still said beside the peak.
  await page.locator('.table tbody tr').nth(1).click(); assert.match(await page.locator('.info').innerText(), /Cut at a valley that is \d+% of its height/);
  // Once the trace has a name its amount is in use, and the sign comes.
  await press(page, 'Name this peak'); await page.keyboard.type('Residue'); await page.keyboard.press('Enter'); await page.locator('.table tbody tr', { hasText: 'Residue' }).waitFor();
  const named = await signs(); assert.match(named[1][1], /^Cut at a valley/); assert.equal(named[3][1], '', 'with names given, a peak without one is not in use');
});

check('every column says its unit, and an empty field says why', '', async (page) => {
  await open(page, bells('Lot 12', [[3, 100], [5, 50], [5.25, 40], [8, 30]])); await page.waitForSelector('#chart');
  const text = async (sel) => (await page.locator(sel).innerText()).replace(/\s+/g, ' ').trim();
  assert.match(await text('.table thead'), /^Peak Retention \(min\) Amount Area \(mAU × s\) Area % Height \(mAU\) Resolution Tailing Plates S\/N Type$/);
  const body = await page.locator('.table tbody tr').evaluateAll((l) => l.map((t) => [...t.cells].map((c) => c.textContent)));
  assert.equal(body[0][2], 'Name a peak'); assert.equal(body[0][6], 'first peak');
  assert.ok(body.flat().every((t, i) => t || i % 11 === 2), 'nothing else is left empty');
  assert.equal(body[0].at(-1), 'to baseline'); assert.ok(!body.flat().some((t) => /^(BB|BV|VB|VV|Fit)$/.test(t)));
  assert.match(await page.locator('.table tbody td.kind').first().getAttribute('title'), /Other software writes BB/);
  // Naming starts from the empty amount.
  await page.locator('.table').getByRole('button', { name: 'Name a peak' }).click(); await page.keyboard.type('Drug'); await page.keyboard.press('Enter');
  assert.match(await page.locator('.table tbody tr').first().innerText(), /Drug/); assert.equal(await page.locator('.table').getByRole('button', { name: 'Name a peak' }).count(), 0);
  // One run cannot be compared, and the button says what is missing.
  const over = page.getByRole('button', { name: 'Overlay' }); assert.ok(await over.isDisabled()); assert.equal(await over.getAttribute('title'), 'Open a second run to compare');
});

check('a sequence opens on its first sample, and a calibration plot names its axes', '', async (page) => {
  await open(page, [bells('01 Blank', []), bells('02 Standard 5 mg per L', [[3, 50]]), bells('03 Standard 10 mg per L', [[3, 100]]), bells('04 Lot 7', [[3, 70]])]); await page.waitForSelector('#chart');
  assert.equal(await page.locator('.bar h1').innerText(), '04 Lot 7');
  await page.locator('.table tbody tr').first().click(); await press(page, 'Name this peak'); await page.keyboard.type('Drug'); await page.keyboard.press('Enter');
  await page.evaluate(() => { window.print = () => {}; }); await press(page, 'Report'); await press(page, 'Continue');
  const words = await page.locator('#report svg text').allTextContents(); assert.ok(words.includes('Amount (mg/L)'), words.join()); assert.ok(words.includes('Area (mAU × s)'));
});

check('on a phone the name of the peak stays while the numbers are moved along', '#demo', async (page) => {
  const box = page.locator('.table'), left = () => page.locator('.table tbody td').first().evaluate((c) => Math.round(c.getBoundingClientRect().left - c.closest('.table').getBoundingClientRect().left));
  await box.evaluate((b) => { b.scrollLeft = 200; }); assert.ok(await box.evaluate((b) => b.scrollLeft) > 20, 'the table is wider than a phone');
  assert.equal(await left(), 0);
}, { width: 390, height: 844 });

check('the mean of repeats says what it counts, on the page and on paper', '', async (page) => {
  // Two runs of one sample with peaks of 60 and 62 high and 0.08 min wide: 61 x 0.08 x 60 x 2.50663 = 733.9 mAU s on average.
  await open(page, [bells('01 Standard 5 mg per L', [[3, 50]]), bells('02 Lot 7', [[3, 60]]), bells('03 Lot 7', [[3, 62]])]); await page.waitForSelector('#chart');
  await page.locator('.table tbody tr').first().click(); await press(page, 'Name this peak'); await page.keyboard.type('Drug'); await page.keyboard.press('Enter');
  await tab(page, 'Sequence'); for (const [i, t] of ['Std', 'Lot 7', 'Lot 7'].entries()) await type(page.getByLabel(`Sample, row ${i + 1}`), t);
  await page.getByLabel('Amount (mg/L), row 1').fill(''); await page.keyboard.press('Enter');
  await tab(page, 'Results'); await press(page, 'Repeats'); const mean = await page.locator('.page tbody tr').first().locator('td').nth(3).innerText();
  assert.match(mean, /^73\d\.\d+ mAU × s$/); assert.ok(Math.abs(parseFloat(mean) / 733.9 - 1) < 0.005, mean);
  await page.evaluate(() => { window.print = () => {}; }); await press(page, 'Report'); await press(page, 'Continue'); assert.ok((await page.locator('#report').textContent()).includes(mean));
});

check('a spike does not push the table apart, and an empty tailing gives its true reason', '', async (page) => {
  // The third one is 0.004 min wide at 9 min: 5.545 (9 / 0.00942)^2 is about 5 million plates.
  await open(page, bells('Lot 12', [[3, 100], [3.35, 80], [9, 60, 0.004]])); await page.waitForSelector('#chart');
  await tab(page, 'Method'); await press(page, 'Drop line'); await tab(page, 'Review');
  const rows = await page.locator('.table tbody tr').evaluateAll((l) => l.map((t) => ({ text: [...t.cells].map((c) => c.textContent), why: [...t.cells].map((c) => c.querySelector('[title]')?.title ?? '') })));
  const spike = rows.at(-1); assert.equal(spike.text[8], 'over 2 million'); assert.match(spike.why[8], /^\d,\d{3},\d{3}\. /);
  assert.equal(await page.locator('.table').evaluate((t) => t.scrollWidth - t.clientWidth), 0);
  for (const r of rows.slice(0, 2)) if (/^[a-z]/.test(r.text[7])) { assert.equal(r.text[7], 'cut off'); assert.match(r.why[7], /a neighbour/); }
});

check('the chosen peak is brought into view and no row is half behind the headings', '#demo', async (page) => {
  const cut = () => page.locator('.table').evaluate((b) => { const head = b.querySelector('thead').getBoundingClientRect().bottom, on = b.querySelector('tr[aria-selected="true"]').getBoundingClientRect(), box = b.getBoundingClientRect(); return { half: [...b.querySelectorAll('tbody tr')].some((t) => { const q = t.getBoundingClientRect(); return q.top < head - 1.5 && q.bottom > head + 1.5; }), seen: on.top >= head - 1.5 && on.bottom <= box.bottom + 1.5 }; });
  assert.deepEqual(await cut(), { half: false, seen: true }, 'as it opens');
  await page.locator('.table').evaluate((b) => { b.scrollTop = 0; }); await page.locator('#chart').focus();
  for (const key of ['ArrowRight', 'ArrowLeft', 'ArrowLeft', 'ArrowLeft', 'ArrowLeft', 'ArrowLeft', 'ArrowLeft', 'ArrowLeft']) { await page.keyboard.press(key); assert.equal((await cut()).seen, true, key); }
});

/** Notes every text that is written on the chart, with its place in pixels. It runs in the page before the page's own script. */
const note = () => {
  window.written = []; const { fillText } = CanvasRenderingContext2D.prototype;
  CanvasRenderingContext2D.prototype.fillText = function (text, x, y) { if (this.canvas.id === 'chart') window.written.push({ text, x, y, align: this.textAlign, base: this.textBaseline, wide: this.measureText(text).width }); return fillText.call(this, text, x, y); };
  // Lines of two points too: how they start and where they end.
  window.lines = []; const { moveTo, lineTo, stroke, beginPath } = CanvasRenderingContext2D.prototype, P = CanvasRenderingContext2D.prototype; let path = [];
  P.beginPath = function () { path = []; return beginPath.call(this); }; P.moveTo = function (x, y) { path.push([x, y]); return moveTo.call(this, x, y); }; P.lineTo = function (x, y) { path.push([x, y]); return lineTo.call(this, x, y); };
  P.stroke = function (...a) { if (this.canvas.id === 'chart' && path.length === 2) window.lines.push(path.flat()); return stroke.apply(this, a); };
};
/** What stands on the chart after one more drawing, and where a time lies on it, read off the numbers under the axis. */
async function written(page, act) {
  await page.evaluate(() => { window.written = []; }); await act(); await page.waitForTimeout(120); const all = await page.evaluate(() => window.written);
  const from = all.findLastIndex((t) => t.text === 'minutes'), last = all.slice(0, from).findLastIndex((t) => t.text === 'minutes') + 1, texts = all.slice(last);
  const under = texts.filter((t) => t.align === 'center' && t.base === 'top' && /^[\d.]+$/.test(t.text)).map((t) => ({ t: +t.text, x: t.x })), [a, b] = [under[0], under.at(-1)];
  return { texts: all.slice(from + 1), at: (t) => a.x + ((t - a.t) / (b.t - a.t)) * (b.x - a.x) };
}

check('on a phone every name stands nearest to its own peak', '#demo', async (page) => {
  let seen = 0; const count = await page.locator('.run').count(); assert.equal(count, 14);
  for (let i = count - 1; i >= 0; i--) {
    const { texts, at } = await written(page, () => page.locator('.run').nth(i).click());
    const peaks = await page.locator('.table tbody tr').evaluateAll((l) => l.map((r) => ({ name: r.cells[0].textContent.trim(), x: parseFloat(r.cells[1].textContent) })));
    for (const p of peaks.filter((q) => !/^Peak \d+$/.test(q.name))) {
      const t = texts.find((q) => q.text === p.name); if (!t) continue; seen++;
      const nearest = peaks.reduce((a, b) => (Math.abs(at(b.x) - t.x) < Math.abs(at(a.x) - t.x) ? b : a));
      assert.equal(nearest.name, p.name, `run ${i + 1}: ${p.name} stands over the peak at ${nearest.x} min, its own is at ${p.x}`);
    }
  }
  assert.ok(seen > 40, `${seen} names`);
}, { width: 390, height: 844 }, note);

check('the names in Overlay stand beside the peaks and not across them', '', async (page) => {
  // Three runs of 10 min with one peak: first late, where the names usually stand, then early.
  for (const [where, side] of [[8.5, 'left'], [2, 'right']]) {
    if (side === 'right') { await page.reload(); await page.waitForSelector('.start'); }
    await open(page, ['Lot 7 morning', 'Lot 7 noon', 'Lot 7 evening'].map((n, i) => bells(n, [[where, 60 + 20 * i]]))); await page.waitForSelector('#chart');
    const { texts, at } = await written(page, () => press(page, 'Overlay')), names = texts.filter((t) => t.text.startsWith('Lot 7'));
    assert.equal(names.length, 3); assert.equal(new Set(names.map((t) => t.x)).size, 1, 'one edge');
    for (const t of names) assert.ok(side === 'left' ? t.x + t.wide < at(where - 0.2) : t.x - 14 > at(where + 0.2), `${t.text} at ${t.x} px, the peak at ${at(where)} px`);
  }
}, { width: 390, height: 844 }, note);

check('a name that finds no place at its own peak is joined to it by a line', '', async (page) => {
  // Two peaks in the last half minute of 10. On a phone a long name does not fit above the last one.
  await open(page, bells('Lot 9', [[9.55, 80], [9.9, 50, 0.03]])); await page.waitForSelector('#chart');
  for (const [i, n] of ['First impurity of two', 'Second impurity of two'].entries()) { await page.locator('.table tbody tr').nth(i).locator('td').first().click(); await press(page, 'Name this peak'); await page.keyboard.type(n); await page.keyboard.press('Enter'); }
  await page.evaluate(() => { window.lines = []; }); const { texts, at } = await written(page, () => page.locator('.table tbody tr').first().locator('td').first().click()), name = texts.find((t) => t.text === 'Second impurity of two');
  assert.ok(name, 'the name is there'); assert.ok(Math.abs(at(9.55) - name.x) < Math.abs(at(9.9) - name.x), 'it stands nearer to the first peak');
  const lines = await page.evaluate(() => window.lines);
  assert.ok(lines.some(([x0, , x1, y1]) => Math.abs(x0 - at(9.9)) < 1.5 && x1 > name.x - name.wide / 2 - 1 && x1 < name.x + name.wide / 2 + 1 && Math.abs(y1 - name.y) < 5), `a line from ${at(9.9)} to the name at ${name.x}: ${JSON.stringify(lines)}`);
}, { width: 390, height: 844 }, note);

check('on a phone what failed can be seen, and opened, without scrolling', '#demo', async (page) => {
  const failed = page.locator('.side .failed'); assert.equal(await failed.isVisible(), false);
  await page.setViewportSize({ width: 390, height: 844 }); assert.equal(await failed.innerText(), '1 failed check');
  const b = await failed.boundingBox(); assert.ok(b.y + b.height < 400 && b.x + b.width <= 390, JSON.stringify(b));
  await failed.click(); assert.match(await page.locator('.fault h2').first().innerText(), /17\.8% too low/);
});

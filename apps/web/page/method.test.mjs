// What a method holds, read on the page, changed there, undone, saved and opened again. Every change is held to the
// same change made in a file and packed by the command line program: the method, the runs and every amount to the last
// digit. The list of fields is the engine's own: a field it learns that the page has no place for fails the first test.
import assert from 'node:assert/strict';
import { copyFileSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { check, download, open, out, pick, save, tab, undo } from './test/page.mjs';
import { compounds, csv, iso, pack, parsed, place, someRuns, traceFile, variants } from './methodfile.mjs';

const runs = someRuns(), WIDE = { width: 1440, height: 1200 };
const runsOf = (v) => (v === 'lent' ? runs.filter((r) => r.role !== 'standard') : runs);
const button = (p, name) => p.getByRole('button', { name, exact: true }).first();
const box = (p, name) => p.locator('.page').getByLabel(name, { exact: true }).first();
const type = async (p, name, v) => { await box(p, name).fill(v); await box(p, name).press('Tab'); };
const choose = (p, name, v) => box(p, name).selectOption(v);
const look = (p, who) => choose(p, 'Compound', who);
const cellOf = (p, ...way) => p.locator(`[data-do='${JSON.stringify(['cell', ...way])}']`);
const useIt = async (p, way) => { await p.locator(`[data-do='${JSON.stringify(['use', way])}']`).click(); await p.locator('#method-compound').waitFor(); };

/** Everything the Method and the Calibration page say, a line each: a box with its label and what is in it, a sentence as it stands. */
export async function said(p) {
  let all = '';
  for (const name of ['Calibration', 'Method']) {
    await tab(p, name);
    all += await p.evaluate(() => [...document.querySelectorAll('.page input, select, .page textarea, .seg button[aria-pressed="true"], .page .m-line, .page .m-says')].map((e) => (e.matches('.m-line, .m-says') ? e.innerText.replace(/\s+/g, ' ') : e.matches('button') ? `${e.closest('.seg').getAttribute('aria-label') ?? e.closest('.seg').previousElementSibling?.innerText ?? ''}: ${e.innerText}` : `${e.getAttribute('aria-label') ?? e.labels?.[0]?.innerText} = ${e.value}`)).join('\n')) + '\n';
  }
  return all;
}

// Where each field stands: the method that sets it, and what the page then says.
const FIELDS = {
  'blank': ['full', /Blank: Take it off/],
  'calibration.basis': ['means', /^Response = relative_area/m], 'calibration.bracketing': ['uniformity', /^[^=\n]*= overall/mi],
  'calibration.curve': ['factors', /^Curve = average_factor/m], 'calibration.height': ['heights', /: Height/i], 'calibration.internal': ['uniformity', /^Internal standard = I$/m],
  'calibration.replicates': ['means', /^Fitted through = means/m], 'calibration.source': ['lent', /come from Monday: 12 rows, measured on UV 254 in mAU/], 'calibration.unit': ['uniformity', /^Unit of amount = mg$/m], 'calibration.weight': ['means', /^Weighting = inverse_rsd/m],
  'columns': ['full', /Ratio: peak\.A\.area \/ peak\.B\.area, in x/],
  'compounds[].curve': ['full', /Read off the curve of A/], 'compounds[].factor': ['full', /response 0\.6 times as strong/], 'compounds[].group': ['full', /Several peaks as one: A, 2\.7 to 3\.3/], 'compounds[].internal': ['full', /Internal standard I\. Confirmed/],
  'compounds[].limit_percent': ['impurities', /^Limit of B = 70/m], 'compounds[].name': ['full', /^Name of A = A/m], 'compounds[].qualifiers': ['full', /Confirmed by UV 280/], 'compounds[].reference_spectrum': ['factors', /Held to a reference spectrum/],
  'compounds[].relative_response': ['impurities', /^Response of B = 1\.5/m], 'compounds[].retention_min': ['full', /^Retention of A = 2/m], 'compounds[].window_min': ['full', /^Window of A = 0\.2/m],
  'fixed_windows': ['full', /: Windows stay/],
  'integration.dips': ['full', /: Count dips/], 'integration.from_min': ['full', /^Start integrating at \(min\) = 0\.1/m], 'integration.min_height': ['full', /^Smallest height = 0\.02/m], 'integration.overlap': ['full', /: Drop line/], 'integration.peak_width_min': ['full', /^Narrowest peak.* = 0\.11/m], 'integration.slope': ['full', /^Slope that starts a peak = 0\.001/m], 'integration.to_min': ['full', /^Stop integrating at \(min\) = 7\.9/m], 'integration.widening': ['full', /^Widening per minute = 0\.01/m],
  'limits.internal_range_percent': ['uniformity', /^Internal standard at least \(%\) = 60[^]*^Internal standard at most \(%\) = 140/m], 'limits.max_blank_percent': ['full', /^Blank beside a sample at most \(%\) = 1\.2/m], 'limits.max_drift_percent': ['uniformity', /^Drift between standards at most \(%\) = 12/m], 'limits.max_error_percent': ['full', /^Error at most \(%\) = 16/m], 'limits.max_factor_rsd_percent': ['factors', / = 12\.5$/m], 'limits.max_rsd_percent': ['full', /^Spread of repeats at most \(%\) = 6/m], 'limits.max_tailing': ['full', /^Tailing at most = 3\.1/m], 'limits.min_plates': ['full', /^Plates at least = 1,?500/m], 'limits.min_r2': ['full', /^R² at least = 0\.91/m], 'limits.min_resolution': ['full', /^Resolution at least = 1\.4/m], 'limits.min_signal_to_noise': ['full', /^Signal to noise at least = 9/m], 'limits.min_tailing': ['full', /^Tailing at least = 0\.7/m],
  'related.against': ['impurities', /: A dilution/], 'related.decimals': ['impurities', /^Places below 1% = 3/m], 'related.ignore_before_min': ['impurities', /^Ignore peaks before \(min\) = 0\.3/m], 'related.limit_percent': ['impurities', /^Each at most \(%\) = 80/m], 'related.limit_total_percent': ['impurities', /^Total at most \(%\) = 300/m], 'related.main': ['impurities', /^Main compound = A/m], 'related.reference.percent': ['impurities', /^It stands for \(%\) = 0\.5/m], 'related.reference.sample': ['impurities', /^Which solution = Std 1/m], 'related.round_first': ['impurities', /: As printed/], 'related.threshold_percent': ['impurities', /^Report above \(%\) = 0\.06/m],
  'rules[].area': ['full', /area below 1 are left out/], 'rules[].end_min': ['full', /from 1 to 6 min/], 'rules[].kind': ['full', /The baseline is level/], 'rules[].level': ['full', /as high as at the start/], 'rules[].percent': ['full', /below 0\.1% of the largest/], 'rules[].start_min': ['full', /from 1 to 6 min/], 'rules[].stretches': ['full', /from 0 to 0\.5, 7 to 7\.5 min/],
  'tests': ['full', /A is there: area of A in every run, at least 10/],
  'uniformity.compound': ['uniformity', /^Compound to judge = A/m], 'uniformity.target_percent': ['uniformity', /^Aimed at \(% of label\) = 101/m],
  'void_min': ['full', /^Void time \(min\) = 0\.8/m],
};
test('method page: every field the engine takes has its place in this list', () => {
  const all = [], walk = (o, way) => { for (const [k, v] of Object.entries(o.properties ?? {})) { const at = way ? `${way}.${k}` : k, inner = v.items?.properties ? [v.items, `${at}[]`] : v.properties ? [v, at] : null; if (inner) walk(...inner); else all.push(at); } };
  const s = JSON.parse(iso('schema', 'tool:process_sequence'));
  walk((s.input_schema ?? s.inputSchema ?? s).properties.project.properties.method, '');
  assert.ok(all.length > 60, `${all.length} fields`);
  assert.deepEqual(all.sort(), Object.keys(FIELDS).sort());
});

const all = variants(), packed = {};
const fileOf = (v) => (packed[v] ??= pack(all[v], runsOf(v)));
for (const v of Object.keys(all)) check(`method page: reads all of ${v}`, '', async (page) => {
  await open(page, fileOf(v)); await page.waitForSelector('#chart');
  assert.equal(await page.locator('.toast', { hasText: 'Careful' }).count(), 0, 'a file of the command line is not trusted');
  const text = await said(page), wrong = Object.entries(FIELDS).filter(([, [of, words]]) => of === v && !words.test(text)).map(([k]) => k);
  assert.deepEqual(wrong, [], text); assert.doesNotMatch(text, /undefined|null|NaN|\[object/);
}, WIDE);

// What changes a result and has no place of its own in the report must be named there in words.
const PRINTS = {
  full: [/Dips below the baseline\s+Measured as peaks too/, /blank listed last before it in the sequence taken off/, /Nothing is integrated from 0 to 0\.5, 7 to 7\.5 min/, /area below 1 are left out/, /below 0\.1% of the largest/, /The baseline is level from 1 to 6 min/, /A\s+Internal standard I\. Confirmed by UV 280/, /A confirmed by\s+UV 280: the ratio of the standards, give or take 20%/, /Read off the curve of A, response 0\.6 times as strong/, /Several peaks as one: A, 2\.7 to 3\.3/, /Check\s+A is there: area of A in every run, at least 10/, /Result column\s+Ratio: peak\.A\.area \/ peak\.B\.area, in x, 0\.1 to 50/, /Result columns of this method\s+Sample\s+Ratio \(x\)/],
  factors: [/Average factor, not weighted/, /the factors spread by/, /Held to a reference spectrum/, /response factors may spread by at most/],
  means: [/weighted 1\/relative spread of each amount/, /Fitted through the mean of each amount/, /area in percent of all peaks/],
  lent: [/The standards come from Monday: 12 rows, measured on UV 254 in mAU\. Standards of this sequence are not used/],
};
const printed = async (page) => { await page.evaluate(() => { window.print = () => {}; }); await button(page, 'Report').click(); await button(page, 'Continue').click(); return page.locator('#report').evaluate((r) => { r.style.display = 'block'; return r.innerText; }); };
for (const v of Object.keys(all)) check(`method page: the report names what ${v} sets`, '', async (page) => {
  await open(page, fileOf(v)); await page.waitForSelector('#chart');
  const text = await printed(page);
  assert.deepEqual((PRINTS[v] ?? []).filter((words) => !words.test(text)).map(String), [], text); assert.doesNotMatch(text, /undefined|NaN|\[object/);
}, WIDE);

// The four curves 1.0 did not have, over five standards of a detector that flattens off.
const bent = [1, 2, 5, 10, 20].map((k) => ({ file: `bent ${k}.csv`, sample: `Bent ${k}`, role: 'standard', amount: k })), sorts = { cubic: /Cubic, weighted 1\/x.*y = [\d.,]+x [−+] [\d.e-]+x² [−+] [\d.e-]+x³/s, power: /Power, not weighted.*y = [\d.,]+ · x\^0\.9/s, point_to_point: /Point to point, not weighted.*Straight lines from each amount to the next/s, average_factor: /Average factor, not weighted.*the factors spread by/s };
for (const [curve, words] of Object.entries(sorts)) check(`method page: a ${curve} curve is written out as it is`, '', async (page) => {
  for (const r of bent) traceFile(r.file, [[2, 100 * r.amount ** 0.9]]);
  await open(page, pack({ compounds: [{ name: 'A', retention_min: 2, window_min: 0.2 }], calibration: { curve, weight: '1/x', unit: 'mg/L' } }, [...bent, { file: traceFile('bent x.csv', [[2, 600]]), sample: 'X' }])); await page.waitForSelector('#chart');
  await tab(page, 'Calibration'); const seen = await page.locator('.page').innerText(); assert.doesNotMatch(seen, /undefined|NaN|One point\n/);
  assert.match(await printed(page), words);
}, WIDE);

check('method page: own result columns stand in Results as the command line gives them', '', async (page) => {
  const file = fileOf('full'); await open(page, file); await page.waitForSelector('#chart'); await tab(page, 'Results');
  const want = JSON.parse(iso('process', file, '--json')), values = (want.result ?? want).runs.filter((r) => r.columns).map((r) => r.columns[0].value);
  assert.match(await page.locator('.page thead').innerText(), /Ratio \(x\)/);
  const got = await page.locator('.page tbody tr td:last-child').allInnerTexts(); assert.equal(got[0], '', 'a blank has none');
  got.slice(1).forEach((t, i) => (values[i] == null ? assert.match(t, /\w/) : assert.ok(Math.abs(+t.replaceAll(',', '') - values[i]) <= Math.abs(values[i]) * 1e-3, `${t} for ${values[i]}`)));
  // The same column in the file for a spreadsheet, with every digit.
  const rows = readFileSync(await download(page, () => pick(page, 'Export', 'Amounts as CSV'), 'own-columns.csv'), 'utf8').replace(/^\uFEFF/, '').trim().split(/\r?\n/).map((l) => [...l.matchAll(/(?:^|,)("(?:[^"]|"")*"|[^,]*)/g)].map((m) => m[1])), at = rows[0].indexOf('Ratio (x)');
  assert.ok(at > 0, rows[0].join()); assert.deepEqual(rows.slice(2).map((r) => (r[at] === '' ? null : +r[at] === +r[at] ? +r[at] : null)), values.map((v) => v ?? null));
  await page.locator('.page tbody tr').nth(1).locator('td').last().click(); assert.equal(await page.locator('[aria-current="page"]').innerText(), 'Review');
}, WIDE);

// Each change: which method, what a person does, and the same change in the file.
const drop = (o, ...ks) => { for (const k of ks) delete o[k]; }, who = (m, name) => m.compounds.find((c) => c.name === name);
const CHANGES = {
  full: [
    ['the blank stays', (p) => button(p, 'Leave it').click(), (m) => drop(m, 'blank')],
    ['a rule goes', (p) => button(p, 'Remove rule 1').click(), (m) => m.rules.splice(0, 1)],
    ['a rule changes', async (p) => { await button(p, 'Change rule 2').click(); await cellOf(p, 'rules', 1, 4).fill('5'); await useIt(p, 'rules'); }, (m) => { m.rules[1].area = 5; }],
    ['a check goes', (p) => button(p, 'Remove Apart').click(), (m) => m.tests.splice(1, 1)],
    ['a check changes, with a new name', async (p) => { await button(p, 'Change Apart').click(); await cellOf(p, 'tests', 0, 0).fill('Well apart'); await cellOf(p, 'tests', 0, 6).fill('2'); await useIt(p, 'tests'); }, (m) => { m.tests[1].name = 'Well apart'; m.tests[1].min = 2; }],
    ['a column goes', (p) => button(p, 'Remove Ratio').click(), (m) => drop(m, 'columns')],
    ['a column changes and keeps its limits', async (p) => { await button(p, 'Change Ratio').click(); await p.getByLabel(/^Formula/).first().fill('peak.B.area / peak.A.area'); await useIt(p, 'column'); }, (m) => { m.columns[0].formula = 'peak.B.area / peak.A.area'; }],
    ['a limit of a column', (p) => type(p, 'Ratio, at least', ''), (m) => drop(m.columns[0], 'min')],
    ['no internal standard, for who reads the curve as well', async (p) => { await look(p, 'A'); await choose(p, 'Internal standard', ''); }, (m) => { drop(who(m, 'A'), 'internal'); drop(who(m, 'B'), 'internal'); }],
    ['a curve of its own', async (p) => { await look(p, 'B'); await choose(p, 'Curve', ''); }, (m) => drop(who(m, 'B'), 'curve', 'factor')],
    ['another factor', async (p) => { await look(p, 'B'); await type(p, 'Response against that curve', '0.75'); }, (m) => { who(m, 'B').factor = 0.75; }],
    ['another internal standard', async (p) => { await look(p, 'A'); await choose(p, 'Internal standard', 'C'); }, (m) => { who(m, 'A').internal = 'C'; who(m, 'B').internal = 'C'; }, 'amounts'],
    ['a peak less in the group', async (p) => { await look(p, 'Sum'); await button(p, 'Remove the peak of A').click(); }, (m) => drop(who(m, 'Sum').group, 'members')],
    ['a peak more in the group', async (p) => { await look(p, 'Sum'); await choose(p, 'Add the peak of', 'C'); }, (m) => { who(m, 'Sum').group.members = ['A', 'C']; }],
    ['a stretch of the group', async (p) => { await look(p, 'Sum'); await type(p, 'Peaks from, stretch 1', '2.8'); }, (m) => { who(m, 'Sum').group.windows[0].start_min = 2.8; }],
    ['a stretch more in the group', async (p) => { await look(p, 'Sum'); await type(p, 'Peaks from, new stretch', '4.8'); await type(p, 'Peaks to, new stretch', '5.2'); }, (m) => { who(m, 'Sum').group.windows.push({ start_min: 4.8, end_min: 5.2 }); }],
    ['one peak in place of a group', async (p) => { await look(p, 'Sum'); await button(p, 'One peak').click(); }, (m) => { const c = who(m, 'Sum'); drop(c, 'group'); c.retention_min = 3; c.window_min = 0.3; }],
    ['nothing confirms it', async (p) => { await look(p, 'A'); await button(p, 'Remove UV 280').click(); }, (m) => drop(who(m, 'A'), 'qualifiers')],
    ['a wider tolerance', async (p) => { await look(p, 'A'); await button(p, 'Change UV 280').click(); await cellOf(p, 'qualifiers', 0, 2).fill('25'); await useIt(p, 'qualifiers'); }, (m) => { who(m, 'A').qualifiers[0].relative_percent = 25; }],
    ['a compound goes, and what named it', (p) => p.locator('.page tr', { has: p.getByLabel('Name of C', { exact: true }) }).getByRole('button', { name: /Remove/ }).click(), (m) => { m.compounds = m.compounds.filter((c) => c.name !== 'C'); }],
    ['a new name goes everywhere', (p) => type(p, 'Name of A', 'Caffeine'), (m) => { who(m, 'A').name = 'Caffeine'; who(m, 'B').curve = 'Caffeine'; who(m, 'Sum').group.members = ['Caffeine']; m.tests[0].peak = 'Caffeine'; m.tests[1].other = 'Caffeine'; m.columns[0].formula = 'peak.Caffeine.area / peak.B.area'; }],
    ['another weight', (p) => choose(p, 'Weighting', '1/x2'), (m) => { m.calibration.weight = '1/x2'; }],
  ],
  impurities: [
    ['held as measured', (p) => button(p, 'As measured').click(), (m) => { m.related.round_first = false; }],
    ['places as usual', (p) => type(p, 'Places below 1%', ''), (m) => drop(m.related, 'decimals')],
    ['the blank comes off', (p) => button(p, 'Take it off').click(), (m) => { m.blank = 'latest'; }],
    ['a first rule', async (p) => { await button(p, 'Add a rule').click(); await cellOf(p, 'rules', 0, 0).selectOption('smallest_area'); await cellOf(p, 'rules', 0, 4).fill('31'); await useIt(p, 'rules'); }, (m) => { m.rules = [{ kind: 'smallest_area', area: 31 }]; }],
  ],
  means: [
    ['every injection', (p) => choose(p, 'Fitted through', 'injections'), (m) => drop(m.calibration, 'replicates')],
    ['plain areas', (p) => choose(p, 'Response', 'area'), (m) => drop(m.calibration, 'basis')],
    ['no weight', (p) => choose(p, 'Weighting', 'none'), (m) => { m.calibration.weight = 'none'; }],
  ],
  factors: [
    ['spread of the factors', (p) => type(p, 'Spread of the factors at most (%)', '3'), (m) => { m.limits.max_factor_rsd_percent = 3; }],
    ['no reference spectrum', async (p) => { await look(p, 'A'); await button(p, 'Remove the reference spectrum').click(); }, (m) => drop(who(m, 'A'), 'reference_spectrum')],
  ],
  lent: [
    ['the name of the other sequence', async (p) => { await type(p, 'Its name', 'Tuesday'); await button(p, 'Keep what is typed').click(); }, (m) => { m.calibration.source.sequence = 'Tuesday'; }],
  ],
  heights: [
    ['areas and a line', async (p) => { await tab(p, 'Calibration'); await button(p, 'Area').click(); await tab(p, 'Method'); await choose(p, 'Curve', 'linear'); }, (m) => { m.calibration.curve = 'linear'; m.calibration.height = false; }, 2],
  ],
};
/** The page writes what a method leaves open with its usual value. Those of the first save, put where a file has nothing. */
const filled = (saved, plan, want) => { const o = { ...want }; for (const [k, v] of Object.entries(saved)) { if (!(k in plan)) { if (!(k in o)) o[k] = v; } else if (k in o && v && typeof v === 'object' && !Array.isArray(v)) o[k] = filled(v, plan[k], o[k]); } return o; };
const plain = (v) => JSON.parse(JSON.stringify(v));
/** The amounts as the page exports them, a run each, by compound. */
async function exported(page, name) { const file = await download(page, async () => { await button(page, 'Export').click(); await page.getByRole('menuitem', { name: 'Amounts as CSV' }).click(); }, name); return file; }
export const numbersIn = (o) => o.runs.map((r) => r.amounts.map((a) => a.amount ?? null));

const parts = Object.entries(CHANGES).flatMap(([v, list]) => Array.from({ length: Math.ceil(list.length / 8) }, (_, i) => [v, list.slice(i * 8, i * 8 + 8), i + 1]));
for (const [v, list, part] of parts) check(`method page: what is changed in ${v}, part ${part}, is what the command line makes of the same change`, '', async (page) => {
  await open(page, fileOf(v)); await page.waitForSelector('#chart'); await tab(page, 'Method');
  const wrong = [], first = plain(parsed(await save(page, `${v}.isocratic`)).method);
  for (const [i, [words, act, same, note]] of list.entries()) {
    try {
      await tab(page, 'Method'); await act(page);
      const mine = await save(page, `${v} ${part} ${i}.isocratic`), want = structuredClone(all[v]); same(want);
      const theirs = pack(want, runsOf(v)), a = parsed(mine), b = parsed(theirs);
      assert.deepEqual(plain(a.method), filled(first, all[v], plain(b.method)), `another method: ${JSON.stringify(a.method)}`);
      assert.match(iso('verify', mine), /intact|not changed|nothing/i);
      const x = JSON.parse(iso('process', mine, '--json')), y = JSON.parse(iso('process', theirs, '--json'));
      assert.deepEqual(numbersIn(x), numbersIn(y), 'other amounts');
      await tab(page, 'Results'); assert.deepEqual(csv(await exported(page, `${v} ${part} ${i}.csv`), want), numbersIn(x), 'the page shows other amounts');
      for (let k = 0; k < (note === 2 ? 2 : 1); k++) await undo(page);
      assert.deepEqual(plain(parsed(await save(page, `${v} ${part} ${i} back.isocratic`)).method), first, 'undo leaves something');
    } catch (e) { wrong.push(`${words}: ${e.message.slice(0, 4000)}`); await page.keyboard.press('Escape'); await page.goto('about:blank'); break; }
  }
  assert.deepEqual(wrong, []);
}, WIDE);

// The marks set beforehand --------------------------------------------------------------------

const MARKUP = '<img src=x onerror=alert(1)>"\'&', TURNED = '\u202eevil\u2066 \u05d0\u05d1', LONG = 'x'.repeat(10000);
/** Nothing of a name becomes an element, and nothing makes the page wider than its window. */
async function calm(page, names) {
  for (const width of [1440, 390]) {
    await page.setViewportSize({ width, height: 900 }); await tab(page, 'Method');
    for (const name of names) { await look(page, name); assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), `wider than ${width} with ${name.slice(0, 20)}`); }
    assert.equal(await page.locator('.page img').count(), 0);
  }
}
check('marks: names made to hurt stay text, and a name is followed by whatever points to it', '', async (page) => {
  const names = [MARKUP, TURNED, 'x'.repeat(128)], next = '\u202e]).evil([\' <b>';
  await open(page, pack({ compounds: names.map((name, i) => ({ name, retention_min: 2 + i, window_min: 0.2, ...(i === 0 ? { internal: TURNED } : {}) })), calibration: { curve: 'linear', weight: 'none', unit: 'mg/L' },
    tests: [{ name: MARKUP, peak: TURNED, metric: 'area', statistic: 'value', min: 1 }], columns: [{ name: TURNED, formula: `peak[${JSON.stringify(TURNED)}].area * 2`, unit: MARKUP }], rules: [{ kind: 'smallest_area', area: 1 }] }, runs.map((r) => (r.amounts ? { ...r, amounts: { [TURNED]: 2 } } : r))));
  await page.waitForSelector('#chart'); await calm(page, names);
  await type(page, `Name of ${TURNED}`, LONG); assert.match(await page.locator('.toast').last().innerText(), /at most 128 letters/);
  await type(page, `Name of ${TURNED}`, 'a"b'); assert.match(await page.locator('.toast').last().innerText(), /no quotation mark/);
  await type(page, `Name of ${TURNED}`, next);
  const got = parsed(await save(page, 'hostile.isocratic')), m = got.method;
  assert.equal(m.compounds[0].internal, next); assert.equal(m.tests[0].peak, next); assert.equal(m.columns[0].formula, `peak[${JSON.stringify(next)}].area * 2`);
  assert.deepEqual(got.runs.filter((r) => r.role === 'standard').map((r) => r.amounts), Array(3).fill({ [next]: 2 }));
}, WIDE);
check('marks: a name of 10,000 letters breaks nothing, and what the engine refuses with it is not offered', '', async (page) => {
  await open(page, pack({ compounds: [{ name: LONG, retention_min: 2, window_min: 0.2 }, { name: 'B', retention_min: 3, window_min: 0.2 }, { name: 'C', retention_min: 5, window_min: 0.2 }] }, runs.map(({ amounts, ...r }) => r)));
  await page.waitForSelector('#chart'); await calm(page, [LONG, 'B']);
  assert.equal(await page.getByRole('button', { name: /^Add a (check|column)$/ }).count(), 0);
  assert.deepEqual(await box(page, 'Internal standard').locator('option').allInnerTexts(), ['None', 'C']);
}, WIDE);

/** The time from a click on a tab until its page is drawn, the middle of five. */
export const opens = async (page, name, sel) => page.evaluate(async ([word, what]) => {
  const go = (w) => [...document.querySelectorAll('nav button')].find((b) => b.innerText.trim().startsWith(w)).click(), all = [];
  for (let i = 0; i < 5; i++) { go('Results'); await new Promise((r) => setTimeout(r, 60)); const t = performance.now(); go(word); while (!document.querySelector(what)) await new Promise((r) => requestAnimationFrame(r)); document.body.getBoundingClientRect(); all.push(performance.now() - t); }
  return all.sort((x, y) => x - y)[2];
}, [name, sel]);
check('marks: 256 compounds, 128 rules, 128 checks and 128 columns open within 100 ms', '', async (page) => {
  const names = Array.from({ length: 256 }, (_, i) => `C${i}`);
  const m = { compounds: names.map((name, i) => ({ name, retention_min: +(0.2 + i * 0.03).toFixed(3), window_min: 0.01, ...(i % 2 ? { qualifiers: [{ signal: 'UV 280', relative_percent: 20 }] } : {}) })), calibration: { curve: 'linear', weight: 'none', unit: 'mg/L' },
    rules: names.slice(0, 128).map((_, i) => ({ kind: 'smallest_area', area: 1 + i })), tests: names.slice(0, 128).map((n) => ({ name: `of ${n}`, peak: n, metric: 'area', statistic: 'value', min: 1 })), columns: names.slice(0, 128).map((n) => ({ name: `times ${n}`, formula: `peak.${n}.area * 2` })) };
  await open(page, pack(m, runs.filter((r) => r.role !== 'standard').map(({ amounts, ...r }) => r))); await page.waitForSelector('#chart');
  await tab(page, 'Method'); assert.equal(await page.locator('.m-line').count(), 384); assert.equal(await page.getByRole('button', { name: /^Add a (rule|check|column)$/ }).count(), 0, 'one more than the engine takes is offered');
  const ms = await opens(page, 'Method', '#method-compound'); console.log(`# Method with everything at its most: ${ms.toFixed(0)} ms`); assert.ok(ms < (process.env.CI ? 400 : 100), `${ms} ms`);
}, WIDE);

check('marks: the keyboard alone reaches and names every control of the Method page', '', async (page) => {
  await open(page, fileOf('full')); await page.waitForSelector('#chart'); await tab(page, 'Method'); await look(page, 'A');
  const nameless = await page.evaluate(() => [...document.querySelectorAll('.page button, .page input, .page select, .page textarea')].filter((e) => !(e.getAttribute('aria-label') || e.labels?.[0]?.innerText || e.innerText.trim() || e.title)).map((e) => e.outerHTML.slice(0, 120)));
  assert.deepEqual(nameless, []);
  const twice = await page.locator('.m-more button').evaluateAll((l) => { const n = l.map((e) => e.getAttribute('aria-label') ?? e.innerText); return n.filter((x, i) => n.indexOf(x) !== i); });
  assert.deepEqual(twice, []);
  await page.locator('.m-more select').first().focus(); const seen = new Set(), want = await page.locator('.m-more button:enabled, .m-more input:enabled, .m-more select:enabled').count();
  for (let i = 0; i < want + 3; i++) { seen.add(await page.evaluate(() => { const l = [...document.querySelectorAll('.m-more button:enabled, .m-more input:enabled, .m-more select:enabled')]; return l.indexOf(document.activeElement); })); await page.keyboard.press('Tab'); }
  seen.delete(-1); assert.equal(seen.size, want);
  // A rule is taken away and comes back without the mouse.
  await button(page, 'Remove rule 1').focus(); await page.keyboard.press('Enter'); assert.equal(await page.getByRole('button', { name: /^Change rule/ }).count(), 3);
  await undo(page); assert.equal(await page.getByRole('button', { name: /^Change rule/ }).count(), 4);
}, WIDE);

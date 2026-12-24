// What a sample is worth: how it was prepared, what the standards around it say, its impurities,
// and content uniformity. Each part shows only where the method or a run asks for it.
import { fixed, plain, readNumber, short, signed, size } from './names.js';
import { button, el, heads, segments, select } from './view.js';
import { S, change, methodIn, nameOf, result, unit } from './work.js';
import { equation, field, pick, pickPeak, tile } from './app.js';
import { against, causeLine, faultText, faults, inShort } from './why.js';

const runBy = (id) => S.runs.find((r) => r.id === id);
/** "A", "A and B", or "A to F" for a longer row of runs. */
const namesOf = (ids) => { const list = [...new Set((ids ?? []).map((id) => nameOf(runBy(id))))]; return list.length > 2 ? `${list[0]} to ${list.at(-1)}` : list.join(' and '); };
/** What a standard or check holds: worked out from its preparation, or as it was typed. */
export const stated = (r) => result(r)?.prepared?.amount ?? r.amount;

// Sequence: weights and volumes -----------------------------------------

const madeUp = (p) => (p?.volumes ?? []).filter(Array.isArray), flask = (p) => (p?.volumes ?? []).find((v) => !Array.isArray(v)) ?? null;
function prepare(r, more) {
  const { volume = flask(r.prep), steps = madeUp(r.prep), ...rest } = more, p = { ...r.prep, ...rest, volumes: [...(volume == null ? [] : [volume]), ...steps] };
  for (const k of Object.keys(p)) if (p[k] == null || (typeof p[k] === 'object' && !Object.keys(p[k]).length)) delete p[k];
  r.prep = Object.keys(p).length ? p : null;
  // A weight in a volume is an amount. One typed before would only stand in its way.
  if (r.prep?.weight != null && flask(r.prep) != null && (r.role === 'standard' || r.role === 'check')) r.amount = null;
}
/** "5/50 × 2/20": 5 taken and made up to 50, then 2 to 20. Nothing when it is not understood. */
export function readSteps(text) {
  const parts = text.replace(/\s*(\/|\bto\b|:)\s*/gi, '/').split(/[\s;×x*]+/i).map((t) => t.replace(/,$/, '')).filter(Boolean);
  const steps = parts.map((t) => t.split('/').map(readNumber));
  return steps.every((s) => s.length === 2 && s.every((v) => v > 0) && s[0] <= s[1]) ? steps : null;
}
export const prepared = () => S.runs.some((r) => r.prep);
/** The cells for weights and volumes. `number` reads one and says what is wrong with it. */
export const prepColumns = (number) => {
  const cell = (head, key, title) => ({ head, get: (r) => plain(r.prep?.[key]), set: number(head, (r, v) => prepare(r, { [key]: v }), true), title });
  return [
    cell('Weight', 'weight', 'What was weighed, in the mass unit of the amounts: mg for mg/mL'),
    cell('Purity %', 'purity_percent', 'Purity of a reference standard. Empty means 100'),
    { head: 'Volume', get: (r) => plain(flask(r.prep)), set: number('Volume', (r, v) => prepare(r, { volume: v }), true), title: 'The flask it was dissolved in, in the volume unit of the amounts: mL for mg/mL' },
    { head: 'Diluted', get: (r) => madeUp(r.prep).map(([a, b]) => `${plain(a)}/${plain(b)}`).join(' × '), set: (r, t) => { const steps = readSteps(t); if (!steps) return `Write a dilution as 5/50: 5 taken, made up to 50. “${t}” is not one`; prepare(r, { steps }); return null; }, title: '5/50 means 5 taken and made up to 50. Several in a row: 5/50 × 2/20', text: true },
    cell('Unit weighs', 'unit_weight', 'Average weight of one tablet or vial, when a pooled powder was weighed'),
    cell('Label claim', 'label_claim', 'What one unit should hold, in the mass unit'),
  ];
};
/** The sum behind a preparation, to read beside its cells. */
export function sumOf(r) {
  if (!r.prep) return '';
  const res = result(r), a = res.amounts.find((x) => x.prepared);
  return res.prepared?.sum ?? a?.prepared.sum ?? '';
}

/** What a preparation comes to: the amount in a standard, the content of a sample. */
export function comesTo(r) {
  const own = result(r).prepared;
  return own ? `${short(own.amount)}${unit()}` : result(r).amounts.filter((a) => a.prepared).map((a) => contentText(a.prepared)).join('; ');
}

// Calibration -----------------------------------------------------------

/** How many separate groups of standards the running order holds. */
const standardSets = () => { let sets = 0, open = false; for (const r of S.runs) { if (r.role === 'blank') continue; const is = r.role === 'standard'; if (is && !open) sets++; open = is; } return sets; };
export function bracketChoice() {
  const C = S.method.calibration;
  if (C.bracketing === 'none' && standardSets() < 2) return null;
  return select('Bracketing', [['none', 'No bracketing'], ['overall', 'Standards before and after, one curve'], ['each', 'Nearest standards on each side']], C.bracketing, (v) => change('Change calibration', `Bracketing: ${{ none: 'none', overall: 'one curve', each: 'nearest standards on each side' }[v]}`, () => { C.bracketing = v; }), { className: 'auto', title: 'Nearest standards on each side takes out a slow drift of the detector' });
}
const slopeText = (f) => (S.method.calibration.curve === 'quadratic' ? equation(f) : short(f.coefficients[1], 6));
/** What a card says about its curve besides the points: drift, and one line per bracket. */
export function curveMore(c) {
  const d = S.out.drift?.find((x) => x.compound === c.compound);
  return [d && el('p', { className: d.pass === false ? 'no small' : 'soft small', style: 'margin:4px 0' }, `Standards from first to last set: ${signed(d.percent, 2)}%${d.limit != null ? `, limit ${plain(d.limit)}%` : ''}`),
    c.brackets?.length > 0 && el('table', {}, heads([['Samples between', 'l'], S.method.calibration.curve === 'quadratic' ? 'Curve' : 'Slope']), el('tbody', {}, c.brackets.filter((b) => b.before && b.after).map((b) => el('tr', {}, el('td', { className: 'l' }, `${namesOf(b.before)}, ${namesOf(b.after)}`), el('td', {}, b.fit ? slopeText(b.fit) : el('span', { className: 'no' }, b.problem))))))];
}

// Results ---------------------------------------------------------------

export const VERDICT = { usable: ['Nothing against it', 'yes'], look: ['Look', 'care'], 'partly usable': ['Partly usable', 'care'], 'not usable': ['Not usable', 'no'] };
/** In words. When only some compounds failed, they are named, or counted when that would be long. */
export const verdictWords = (v) => (v.state !== 'partly usable' ? VERDICT[v.state][0] : v.not_usable.length < 3 ? `${v.not_usable.join(' and ')} not usable` : `${v.not_usable.length} compounds not usable`);
export const judged = () => S.out.runs.some((r) => r.verdict);
/** The verdict on a sample with its gravest cause. `elsewhere` says which causes are written somewhere better already. */
export function verdictText(r, elsewhere = () => false) {
  const v = against(r), left = v.causes.filter((c) => !elsewhere(c)); if (v.causes.length && !left.length) return '';
  const short = inShort({ ...v, causes: left });
  return el('span', { className: left.length ? VERDICT[left.some((c) => c.hard) ? v.whole.state : 'look'][1] : 'soft' }, short || verdictWords(v.whole));
}
/** The same for one amount, for the panel in Review: the word the results use, and every cause in full. */
export function verdictOn(r, name) {
  const v = against(r, name); if (v) return el('div', { id: 'verdict', className: `judge ${VERDICT[v.state][1]}` }, el('b', {}, VERDICT[v.state][0]), v.causes.map(causeLine), !v.causes.length && el('p', { className: 'soft' }, 'in the standards, checks and blanks of this sequence.'));
  // A standard or a check has no verdict, but it can miss a limit.
  const missed = faults().map((f) => ({ f, list: f.list.filter((x) => x.r === r) })).filter(({ f, list }) => list.length && f.compound === name);
  return missed.length > 0 && el('div', { id: 'verdict', className: `judge ${missed.some(({ f }) => f.hard) ? 'no' : 'care'}` }, el('b', {}, 'Outside the limit'), missed.map(({ f, list }) => causeLine({ f, ...faultText(f, list) })));
}
/** Why samples need a look, under the table: every cause once, with the samples it bears on. */
export function reasons() {
  const by = new Map(), samples = S.runs.filter((r) => result(r).verdict);
  for (const r of samples) for (const c of against(r).causes) {
    // What most standards share is one cause for everybody. What a single check found belongs to the samples beside it.
    const key = [c.hard, ...(c.f ? [c.f.check, c.f.compound, c.f.low, ...(c.f.shared ? [] : c.list.map((x) => x.r.id))] : [c.text])].join('\n');
    if (!by.has(key)) by.set(key, { c, runs: [], list: new Set() });
    const row = by.get(key); row.runs.push(r); for (const x of c.list ?? []) row.list.add(x);
  }
  const rows = [...by.values()].sort((p, q) => q.c.hard - p.c.hard || q.runs.length - p.runs.length), who = (runs) => (runs.length === samples.length && runs.length > 2 ? `All ${runs.length} samples` : [...new Set(runs.map(nameOf))].join(', '));
  return rows.length > 0 && el('section', { className: 'why-not' }, el('h2', { className: 'part' }, 'Why'), rows.map(({ c, runs, list }) => el('div', { className: c.hard ? 'note bad wide' : 'note wide' }, causeLine(c.f ? { ...c, ...faultText(c.f, [...list]) } : c), el('p', { className: 'small' }, `${who(runs)}: ${c.hard ? `${c.compounds.length ? `${c.compounds.join(' and ')} ` : ''}not usable` : 'have a look before you use them'}`))));
}
const OF = { unit: 'in one unit', weight: 'per unit of weight', flask: 'in the flask', solution: 'before dilution' };
/** What the amount in the solution comes to in the sample itself. */
export const contentText = (p) => (p ? [p.percent_of_label != null && `${fixed(p.percent_of_label, 2)}% of label`, `${short(p.content)} ${OF[p.of]}`].filter(Boolean).join(', ') : '');

// Rounded as the engine did: below 1% to the places the engine gives, or the threshold's places but at least two, from there on to one.
export const share = (v, places) => { const t = S.method.related.threshold_percent; const fine = places ?? (t > 0 ? Math.max(2, (String(t).split('.')[1] ?? '').length) : 2); return v == null ? '' : fixed(v, v >= 1 ? 1 : fine); };
export function relatedPart() {
  const q = S.method.related, runs = S.runs.filter((r) => result(r).related), r = runs.find((x) => x.id === S.at) ?? runs[0];
  if (!r) return el('p', { className: 'lead' }, 'No sample to look at yet. Set the types under Sequence.');
  const against = { total: 'all peaks that count', main: `the peak of ${q.main}`, reference: `${q.reference?.sample ?? 'the reference solution'}, which stands for ${plain(q.reference?.percent)}%` }[q.against], T = result(r).related;
  const largest = (t) => t.peaks.filter((p) => p.reported).reduce((a, b) => (a && a.percent >= b.percent ? a : b), null);
  return [el('p', { className: 'lead' }, `Percent by ${S.method.calibration.height ? 'height' : 'area'} against ${against}. ${q.threshold_percent > 0 ? `Only peaks above ${plain(q.threshold_percent)}% are reported and added up.` : 'No reporting threshold is set, so every peak counts.'} The total is added up first and rounded after.`),
    el('table', { className: 'fit', style: 'margin-bottom:26px' }, heads([['Sample', 'l'], 'Reported', 'Largest (%)', 'Total (%)', ...(q.limit_total_percent != null ? ['Limit (%)'] : [])]), el('tbody', {}, runs.map((x) => { const t = result(x).related, top = t.problem ? null : largest(t); return el('tr', { className: 'pick', 'aria-selected': String(x === r), onclick: () => pick(x.id) }, el('td', { className: 'l' }, nameOf(x)), t.problem ? el('td', { className: 'l no', colSpan: 4 }, t.problem) : [el('td', {}, String(t.peaks.filter((p) => p.reported).length)), el('td', {}, top ? share(top.rounded, t.places) : 'none'), el('td', { className: t.total_pass === false ? 'fail' : '' }, share(t.total_rounded, t.places)), q.limit_total_percent != null && el('td', { className: 'soft' }, plain(t.total_limit))]); }))),
    el('h2', { className: 'part' }, nameOf(r)), T.problem ? el('p', { className: 'note bad wide' }, T.problem) : [el('table', { className: 'fit' }, heads([['Peak', 'l'], 'Percent', 'Limit (%)', 'Retention', ['Relative', '', `Retention divided by that of ${q.main}`], ['Response', '', 'Relative response factor. The area is divided by it'], 'Area', ['', 'l']]),
      el('tbody', {}, T.peaks.map((p, k) => el('tr', { className: `pick${p.reported || p.main ? '' : ' faded'}`, onclick: () => { S.tab = 'Review'; pick(r.id); pickPeak(p.peak); } }, el('td', { className: 'l' }, p.compound ?? `Peak ${k + 1}`), el('td', { className: p.pass === false ? 'fail' : '', title: p.percent == null ? '' : `Before rounding: ${plain(+p.percent.toPrecision(6))}` }, share(p.rounded, T.places)), el('td', { className: 'soft' }, plain(p.limit)), el('td', {}, fixed(p.retention_min, 3)), el('td', {}, fixed(p.relative_retention, 2)), el('td', { className: 'soft' }, plain(p.relative_response)), el('td', {}, size(p.area)), el('td', { className: 'l soft why' }, p.main ? 'main peak' : p.ignored ? `not counted, ${p.ignored}` : !p.reported ? 'at or below the threshold' : p.warnings[0] ?? '')))),
      el('tfoot', {}, el('tr', {}, el('td', { className: 'l' }, 'Total'), el('td', { className: T.total_pass === false ? 'fail' : '', title: `Before rounding: ${plain(+T.total.toPrecision(6))}` }, share(T.total_rounded, T.places)), el('td', { className: 'soft' }, plain(T.total_limit)), el('td', { colSpan: 5 })))), T.notes.map((n) => el('p', { className: 'note wide' }, n))]];
}
export const UNIFORM = { pass: ['Passes', 'yes'], fail: ['Fails', 'no'], 'test 20 more': ['Test 20 more units', 'care'] };
export function uniformityPart() {
  const u = S.out.uniformity, list = u.runs;
  return [el('p', { className: 'lead' }, `Content uniformity of ${u.compound}, after USP ⟨905⟩ and Ph. Eur. 2.9.40. The acceptance value is how far the mean lies from the reference value, plus k times the standard deviation. It may be 15 at most.`),
    u.problem ? el('p', { className: 'note wide' }, `${u.problem}.${u.without ? '' : ' A unit is a sample with a label claim and a volume, and without a weight of its own.'}`)
      : el('div', { className: 'tiles' }, tile('Acceptance value', fixed(u.acceptance_value, 2), el('span', { className: UNIFORM[u.verdict][1] }, UNIFORM[u.verdict][0])), tile('Mean', `${fixed(u.mean, 2)}%`, `of label, ${u.units} units`), tile('Standard deviation', fixed(u.deviation, 3), `k is ${fixed(u.k, 1)}`), tile('Reference value', `${fixed(u.reference, 2)}%`, u.outside ? `${u.outside} outside 75 to 125% of it` : 'every unit within 75 to 125% of it')),
    list.length > 0 && el('table', { className: 'fit' }, heads([['Unit', 'l'], '% of label', ['How', 'l']]), el('tbody', {}, list.map((x) => { const r = runBy(x.run); return el('tr', { className: 'pick', onclick: () => { S.tab = 'Review'; pick(r.id); } }, el('td', { className: 'l' }, nameOf(r)), el('td', {}, fixed(x.percent_of_label, 2)), el('td', { className: 'l soft why' }, result(r).amounts.find((a) => a.compound === u.compound)?.prepared?.sum ?? '')); })))];
}

// Method ----------------------------------------------------------------

const above = (v) => { if (!(v > 0)) throw new Error('That needs a number above 0'); return v; };
// The last reference solution chosen, kept out of the method while another comparison is on so switching back can restore it.
let keptReference = null;
const looksLikeReference = (name) => /ref|dil|0[.,]\d+\s*%/i.test(name);
/** The cards for impurities and content uniformity. Off, they are one line each. */
export function testCards() {
  const M = S.method, names = M.compounds.map((c) => c.name), q = M.related, u = M.uniformity;
  if (!names.length) return [];
  const f = (o, key, text, more) => field(text, o[key], (v) => change('Change method', `${text}: ${plain(v) || 'none'}`, () => { o[key] = v ?? (key === 'threshold_percent' ? 0 : null); }), more);
  const which = (text, value, set) => el('div', { className: 'field' }, el('span', { className: 'soft' }, text), select(text, [['', 'Not used'], ...names.map((n) => [n, n])], value ?? '', set));
  const samples = [...new Set(S.runs.filter((r) => r.role === 'unknown').map(nameOf))];
  const point = (sample, percent) => { if (sample) q.reference = { sample, percent }; else delete q.reference; };
  const solutions = () => [...new Set([...(q.reference ? [q.reference.sample] : []), ...samples])];
  const compareWith = (v, t) => change('Change method', `Impurities compared with: ${t}`, () => {
    if (q.against === 'reference' && q.reference) keptReference = { ...q.reference };
    q.against = v;
    if (v === 'reference') {
      if (!q.reference) {
        const back = keptReference && samples.includes(keptReference.sample) ? keptReference : null;
        const auto = samples.find(looksLikeReference);
        const next = back ? { ...back } : auto ? { sample: auto, percent: 0.1 } : null;
        if (next) q.reference = next; else delete q.reference;
      }
    } else delete q.reference;
  });
  return [el('article', { className: 'card' }, el('h2', {}, 'Impurities'), el('p', { className: 'soft small' }, 'Every other peak of a sample as a percentage of the main one.'),
    which('Main compound', q?.main, (v) => change('Change method', `Impurities beside: ${v || 'not used'}`, () => { if (!v) delete M.related; else M.related = { ...(q ?? { against: 'total', threshold_percent: 0.05 }), main: v }; })),
    q && [el('div', { className: 'stack' }, el('span', { className: 'soft' }, 'Compared with'), segments('Compared with', [['total', 'All peaks', 'Area percent'], ['main', 'Main peak'], ['reference', 'A dilution', 'A solution of the main compound, diluted to a known percentage']], q.against, compareWith)),
      q.against === 'reference' && [el('div', { className: 'field' }, el('span', { className: 'soft' }, 'Which solution'), select('Which solution', [...(q.reference ? [] : [['', 'Choose a solution']]), ...solutions().map((n) => [n, n])], q.reference?.sample ?? '', (v) => change('Change method', `Reference solution: ${v || 'none'}`, () => point(v, q.reference?.percent ?? 0.1)))),
        q.reference && field('It stands for (%)', q.reference.percent, (v) => change('Change method', `Reference solution stands for ${plain(v)}%`, () => point(q.reference.sample, above(v))))],
      f(q, 'threshold_percent', 'Report above (%)', { title: 'Peaks at or below this are left out of the total' }), f(q, 'ignore_before_min', `Ignore peaks before (${methodIn()})`, { placeholder: 'none', title: 'Solvent and salts' }), f(q, 'limit_percent', 'Each at most (%)', { placeholder: 'not tested' }), f(q, 'limit_total_percent', 'Total at most (%)', { placeholder: 'not tested' }),
      names.length > 1 && el('table', { className: 'grid', style: 'margin-top:8px' }, heads([['Known impurity', 'l'], ['Response', '', 'Relative response factor: how strongly it answers beside the main compound. The area is divided by it'], 'Limit (%)']), el('tbody', {}, M.compounds.filter((c) => c.name !== q.main).map((c) => el('tr', {}, el('td', { className: 'l' }, c.name), ['relative_response', 'limit_percent'].map((k) => el('td', {}, el('input', { value: plain(c[k]), placeholder: k === 'limit_percent' ? plain(q.limit_percent) : '1', 'aria-label': `${k === 'limit_percent' ? 'Limit' : 'Response'} of ${c.name}`, autocomplete: 'off', inputMode: 'decimal', onchange: (e) => { const t = e.target.value.trim(), v = t === '' ? null : readNumber(t); change('Change compound', `${c.name}, ${k === 'limit_percent' ? 'limit' : 'relative response'}: ${t || 'none'}`, () => { if (t === '') delete c[k]; else c[k] = above(v); }); } }))))))) ]),
  (prepared() || u) && el('article', { className: 'card' }, el('h2', {}, 'Content uniformity'), el('p', { className: 'soft small' }, 'For 10 or 30 single units, each with a volume and a label claim under Sequence.'),
    which('Compound to judge', u?.compound, (v) => change('Change method', `Content uniformity: ${v || 'not used'}`, () => { if (!v) delete M.uniformity; else M.uniformity = { target_percent: u?.target_percent ?? 100, compound: v }; })), u && field('Aimed at (% of label)', u.target_percent, (v) => change('Change method', `Aimed at ${plain(v)}% of label`, () => { u.target_percent = above(v); })))].filter(Boolean);
}

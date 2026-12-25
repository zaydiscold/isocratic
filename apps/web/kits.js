// Ready-made starting points: what a person works on, usual methods, and what a change did.
//
// Methods and their numbers come from these sources, read on 24 December 2026:
// USP <621>, harmonised text, November 2021:
// https://www.usp.org/sites/default/files/usp/document/harmonization/gen-chapter/harmonization-november-2021-m99380.pdf
// Tailing 0.8 to 1.8; Table 1 repeatability: for B = 2.0 (an assay limit of 98.0 to 102.0%), 5 injections give a maximum permitted RSD of 0.73%.
// ICH Q3A(R2), impurities in a new drug substance:
// https://database.ich.org/sites/default/files/Q3A%28R2%29%20Guideline.pdf
// Reporting threshold 0.05% for a maximum daily dose of 2 g or less, and 0.03% above 2 g.
// ICH Q3B(R2), impurities in a new drug product:
// https://database.ich.org/sites/default/files/Q3B%28R2%29%20Guideline.pdf
// Reporting threshold 0.1% for a maximum daily dose of 1 g or less, and 0.05% above 1 g; round first.
// ICH M10, bioanalytical method validation and study sample analysis:
// https://database.ich.org/sites/default/files/M10_Guideline_Step4_2022_0524.pdf
// Back-calculated calibration standards within 15%, and within 20% at the lowest standard (LLOQ); the weighting scheme is chosen during method validation. The template starts with 1/x2.
// USP <905>, uniformity of dosage units, harmonised text, 2011:
// https://www.usp.org/sites/default/files/usp/document/harmonization/gen-method/q0304_stage_6_monograph_25_feb_2011.pdf
// Acceptance value 15 at most; target 100% of label is the default here.

import { fixed, short } from './names.js';
import { choose, el, toast } from './view.js';
import { S, change, nameOf, openDemo } from './work.js';
import { openPair } from './two.js';
import { openPlanDemo } from './plan.js';
import { go, render } from './app.js';

const KIT = { note: null };

// What do you work on? ------------------------------------------------

const KIT_CARDS = [
  { title: 'Drug assay and impurities', sub: 'Nicotine liquid, label and content', open: async () => { await openPair('Nicotine liquid, label and content'); }, says: 'Start with the nicotine peak, then look for ethyl vanillin that only the online bottle has.' },
  { title: 'Peptides and oligos', sub: 'Peptide, heat stress', open: async () => { await openPair('Peptide, heat stress'); }, says: 'Look first at the oxidised and deamidated peaks beside the main peptide after heat stress.' },
  { title: 'Proteins', sub: 'Size exclusion, freeze and thaw', open: async () => { await openPair('Antibody, freeze and thaw'); }, says: 'Compare the aggregate and dimer peaks before and after five freeze-thaw cycles.' },
  { title: 'GC and forensics', sub: 'Seized methamphetamine, two bags', open: async () => { await openPair('Seized methamphetamine, two bags'); }, says: 'Look at impurities B and C, and the caffeine that appears in only one of the two bags.' },
  { title: 'Food, water and environment', sub: 'Coffee and tea', open: async () => { await openDemo(); go('Results'); }, says: 'Look at the caffeine amount in filter coffee, then the theobromine in cocoa.', titleAttr: 'The built-in sequence of example coffee and tea runs' },
  { title: 'Teaching lab', sub: 'Scouting runs and the next gradient', open: async () => { await openPlanDemo(); }, says: 'Look at the suggested next gradient and how it parts the peaks that overlap now.' },
];

export function kitCards() {
  return el('section', { className: 'kits', 'aria-label': 'What do you work on?' },
    el('h2', {}, 'What do you work on?'),
    el('div', { className: 'kit-grid' }, KIT_CARDS.map((c) => el('button', { type: 'button', className: 'kit-card', title: c.titleAttr ?? `Example: ${c.sub}`, onclick: c.open },
      el('b', {}, c.title), el('span', { className: 'soft' }, c.sub), el('small', {}, c.says)))));
}

// Start from a usual method --------------------------------------------

const KIT_SOURCES = {
  usp621: 'USP ⟨621⟩, harmonised 2021',
  q3a: 'ICH Q3A(R2)',
  q3b: 'ICH Q3B(R2)',
  m10: 'ICH M10',
  usp905: 'USP ⟨905⟩, harmonised 2011',
  sec: 'Size exclusion, percent of total area',
};
const KIT_URL = {
  usp621: 'https://www.usp.org/sites/default/files/usp/document/harmonization/gen-chapter/harmonization-november-2021-m99380.pdf',
  q3a: 'https://database.ich.org/sites/default/files/Q3A%28R2%29%20Guideline.pdf',
  q3b: 'https://database.ich.org/sites/default/files/Q3B%28R2%29%20Guideline.pdf',
  m10: 'https://database.ich.org/sites/default/files/M10_Guideline_Step4_2022_0524.pdf',
  usp905: 'https://www.usp.org/sites/default/files/usp/document/harmonization/gen-method/q0304_stage_6_monograph_25_feb_2011.pdf',
  sec: 'https://www.usp.org/sites/default/files/usp/document/harmonization/gen-chapter/harmonization-november-2021-m99380.pdf',
};
const kitMain = (M) => M.related?.main ?? M.compounds[0]?.name ?? null;

/** One field a template would set, what it holds now, and its new value. */
const KIT_FIELDS = {
  usp621: (M) => [
    { label: 'Tailing at least', get: () => M.limits.min_tailing, set: (v) => { M.limits.min_tailing = v; }, value: 0.8, why: 'USP ⟨621⟩ tailing 0.8 to 1.8' },
    { label: 'Tailing at most', get: () => M.limits.max_tailing, set: (v) => { M.limits.max_tailing = v; }, value: 1.8, why: 'USP ⟨621⟩ tailing 0.8 to 1.8' },
    { label: 'Spread of repeats at most (%)', get: () => M.limits.max_rsd_percent, set: (v) => { M.limits.max_rsd_percent = v; }, value: 0.73, why: 'USP ⟨621⟩ Table 1: B = 2.0%, 5 injections, maximum RSD 0.73%' },
  ],
  q3a: (M) => {
    const main = kitMain(M);
    if (!main) return null;
    return [{ label: 'Reporting threshold (%)', get: () => M.related?.threshold_percent, set: (v) => { M.related = { ...(M.related ?? { main, against: 'total' }), main: M.related?.main ?? main, threshold_percent: v }; }, value: 0.05, why: 'ICH Q3A(R2): 0.05% up to 2 g daily dose, 0.03% above' }];
  },
  q3b: (M) => {
    const main = kitMain(M);
    if (!main) return null;
    return [{ label: 'Reporting threshold (%)', get: () => M.related?.threshold_percent, set: (v) => { M.related = { ...(M.related ?? { main, against: 'total' }), main: M.related?.main ?? main, threshold_percent: v, round_first: true }; }, value: 0.1, why: 'ICH Q3B(R2): 0.1% up to 1 g daily dose, 0.05% above; round first' }];
  },
  m10: (M) => [
    { label: 'Weighting', get: () => M.calibration.weight, set: (v) => { M.calibration.weight = v; }, value: '1/x2', why: 'ICH M10 leaves the weighting to validation; this starts with 1/x2' },
    { label: 'Error at most (%)', get: () => M.limits.max_error_percent, set: (v) => { M.limits.max_error_percent = v; }, value: 15, why: 'ICH M10: 15%, and 20% at the lowest standard' },
  ],
  usp905: (M) => {
    const compound = M.uniformity?.compound ?? kitMain(M);
    if (!compound) return null;
    return [{ label: 'Content uniformity', get: () => M.uniformity?.compound, set: (v) => { M.uniformity = { ...(M.uniformity ?? { target_percent: 100 }), compound: v }; }, value: compound, why: 'USP ⟨905⟩: acceptance value at most 15' }];
  },
  sec: (M) => {
    const main = kitMain(M);
    if (!main) return null;
    return [
      { label: 'Impurities compared with', get: () => M.related?.against, set: (v) => { M.related = { ...(M.related ?? { main, threshold_percent: 0 }), main: M.related?.main ?? main, against: v }; }, value: 'total', why: 'Percent of total area' },
      { label: 'Response', get: () => M.calibration.height, set: (v) => { M.calibration.height = v; }, value: false, why: 'Areas, not heights' },
    ];
  },
};

const KIT_TEMPLATES = [
  { id: 'usp621', name: 'System suitability, USP ⟨621⟩', about: 'Tailing 0.8 to 1.8. Spread of 5 repeat injections at most 0.73% for an assay limit of 98.0 to 102.0% (B = 2.0).', title: 'USP ⟨621⟩ harmonised 2021, tailing 0.8 to 1.8 and Table 1 (B = 2.0%, n = 5: RSD at most 0.73%). ' + KIT_URL.usp621, needsMain: false },
  { id: 'q3a', name: 'Impurities in a drug substance, ICH Q3A(R2)', about: 'Report above 0.05% up to 2 g daily dose. Use 0.03% above 2 g.', title: 'ICH Q3A(R2): reporting threshold 0.05% for a maximum daily dose of 2 g or less, 0.03% above 2 g. Set the reporting threshold in Method. ' + KIT_URL.q3a, needsMain: true },
  { id: 'q3b', name: 'Degradation products in a drug product, ICH Q3B(R2)', about: 'Report above 0.1% up to 1 g daily dose, round first. Use 0.05% above 1 g.', title: 'ICH Q3B(R2): reporting threshold 0.1% for a maximum daily dose of 1 g or less, 0.05% above 1 g, and round before comparing. Set the reporting threshold in Method. ' + KIT_URL.q3b, needsMain: true },
  { id: 'm10', name: 'Bioanalysis, ICH M10', about: 'Error 15% (20% at the lowest standard). Weighting 1/x²; M10 leaves the weighting to validation.', title: 'ICH M10 section 3.2.4: back-calculated standards within ±15%, and ±20% at the LLOQ. The weighting scheme is determined during validation; this starts with 1/x². Isocratic has one error limit, so it keeps 15%, the tighter one for every level above the lowest. ' + KIT_URL.m10, needsMain: false },
  { id: 'usp905', name: 'Uniformity of dosage units, USP ⟨905⟩', about: 'Acceptance value at most 15, target 100% of label.', title: 'USP ⟨905⟩: acceptance value at most 15 for 10 or 30 units, target 100% of label unless a monograph says another. ' + KIT_URL.usp905, needsMain: true },
  { id: 'sec', name: 'Protein aggregates, size exclusion', about: 'Percent of total area over the main peak. Volume runs already count in mL.', title: 'Percent of total area (areas, not heights) against the main peak. Runs recorded by volume, as UNICORN writes for size exclusion, already show their axis in mL. ' + KIT_URL.sec, needsMain: true },
];

function kitApply(id) {
  const M = S.method, spec = KIT_TEMPLATES.find((t) => t.id === id), fields = KIT_FIELDS[id]?.(M);
  if (!spec || !fields) { toast('Name a compound first'); return; }
  const set = (v) => v != null && v !== '';
  const conflicts = fields.filter((f) => set(f.get()) && f.get() !== f.value);
  const changed = fields.filter((f) => f.get() !== f.value);
  if (!changed.length) { toast(`Method already matches ${spec.name}`); return; }
  const run = () => {
    const ok = change('Use method template', spec.name, () => { fields.forEach((f) => f.set(f.value)); });
    if (ok) toast(`${spec.name} is in use`, 5000);
  };
  if (!conflicts.length) { run(); return; }
  choose('Overwrite what you set?', `These fields already hold another value: ${conflicts.map((f) => `${f.label} (${f.get() === false ? 'Height' : String(f.get())})`).join('; ')}. Use ${spec.name} anyway?`, ['Apply template', 'Keep mine']).then((a) => { if (a === 'Apply template') run(); });
}

export function kitTemplates() {
  return el('article', { className: 'card kit-methods' },
    el('h2', {}, 'Start from a usual method'),
    el('p', { className: 'soft small' }, 'Each fills the limits and settings named in its source. Anything already set is kept unless you confirm. Undo takes it back in one step.'),
    el('div', { className: 'kit-tpls' }, KIT_TEMPLATES.map((t) => {
      const off = t.needsMain && !S.method.compounds.length;
      return el('button', { type: 'button', className: 'kit-tpl', disabled: off, title: off ? 'Name a compound first. ' + t.title : t.title, onclick: () => kitApply(t.id) },
        el('b', {}, t.name), el('small', { className: 'soft' }, KIT_SOURCES[t.id]), el('span', { className: 'tiny soft' }, t.about));
    })));
}

// What a curve change did ---------------------------------------------

const kitNum = (v) => (v == null || !Number.isFinite(v) ? 'none' : Math.abs(v) >= 1 ? fixed(v, 2) : short(v, 3));
const kitSlope = (out, c) => out?.curves?.[c]?.fit?.coefficients?.[1] ?? null;
const kitAmount = (out, c, id) => out?.runs?.find((r) => r.id === id)?.amounts?.[c]?.amount ?? null;

/** Runs one calibration change and keeps one line on what moved in the compound and sample in view. */
export function kitCurveChange(key, text, choice, value, act) {
  const before = S.out, ok = act();
  if (!ok) return;
  const after = S.out, c = S.last >= 0 && S.last < S.method.compounds.length ? S.last : 0;
  const b = kitSlope(before, c), a = kitSlope(after, c), label = `${key === 'curve' ? 'Curve' : 'Weighting'}: ${choice}.`;
  if (!S.method.compounds.length) { KIT.note = `${label} No compound in view yet.`; render(); return; }
  const parts = [];
  if (b != null || a != null) parts.push(`Slope ${kitNum(b)} to ${kitNum(a)}`);
  const id = S.at ?? S.runs[0]?.id, rb = before?.runs?.find((r) => r.id === id), ra = after?.runs?.find((r) => r.id === id);
  const ab = kitAmount(before, c, id), aa = kitAmount(after, c, id);
  if (rb && ra && (ab != null || aa != null)) parts.push(`${S.method.compounds[c].name} in ${nameOf(now())} ${kitNum(ab)} to ${kitNum(aa)}${S.method.calibration.unit ? ` ${S.method.calibration.unit}` : ''}`);
  const same = parts.length > 0 && b === a && ab === aa;
  const tail = parts.length ? (same ? ' Nothing changes with these data.' : '') : ' Nothing in view to compare yet.';
  KIT.note = `${label} ${parts.length ? parts.join(', ') + '.' : ''}${tail}`.replace(/\s+/g, ' ').trim();
  render();
}

export function kitCurveNote() {
  return KIT.note && el('div', { className: 'kit-note', role: 'status', 'aria-live': 'polite' }, KIT.note);
}

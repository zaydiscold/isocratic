// A sequence made up for the tests of the Method and Audit trail pages: runs with known areas, two detector signals,
// and a method that uses what 1.0 had no place for. Packed with the command line program of this tree.
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const at = (p) => fileURLToPath(new URL('../../' + p, import.meta.url));
export const place = mkdtempSync(join(tmpdir(), 'isocratic-method-'));
const DIR = process.env.ISOCRATIC_CLI_DIR ?? at('../bin');
/** This tree's command line. Exit code 3 means that it ran and some checks failed. */
export const iso = (...args) => { try { return execFileSync(join(DIR, 'isocratic'), args, { maxBuffer: 1e9 }).toString(); } catch (e) { if (e.status !== 3) throw new Error(e.stderr?.toString() || e.message); return e.stdout.toString(); } };
/** A run as text: bells of [time, area] and, on a second signal, the same with other areas. */
export function traceFile(name, peaks, ratio = 0.5) {
  const w = 0.05, y = (t, k) => peaks.reduce((v, [c, a]) => v + (k * a / (w * Math.sqrt(2 * Math.PI) * 60)) * Math.exp(-0.5 * ((t - c) / w) ** 2), 0);
  let text = 'Time (min),UV 254 (mAU),UV 280 (mAU)\n';
  for (let i = 0; i <= 1600; i++) { const t = i * 0.005; text += `${t.toFixed(4)},${y(t, 1).toFixed(9)},${y(t, ratio).toFixed(9)}\n`; }
  const file = join(place, name); writeFileSync(file, text); return name;
}
let count = 0;
/** Packs a method and runs into a project file. */
export function pack(method, runs, more = {}) {
  const plan = join(place, `plan ${++count}.json`), packed = join(place, `project ${count}.isocratic`);
  writeFileSync(plan, JSON.stringify({ format: 'isocratic-project', version: 1, name: `Lot ${count}`, method, runs, ...more }));
  iso('save', plan, packed); return packed;
}
/** Runs with A, B, C and the internal standard I: three standards, two samples, a blank. */
export function someRuns() {
  const std = (n, k) => ({ file: traceFile(`std ${n}.csv`, [[2, 100 * k], [3, 60 * k], [4, 80], [5, 30 * k]]), sample: `Std ${n}`, role: 'standard', amount: k, amounts: { I: 2 } });
  return [
    { file: traceFile('blank.csv', []), sample: 'Blank', role: 'blank' }, std(1, 1), std(2, 2), std(3, 4),
    { file: traceFile('tea.csv', [[2, 150], [3, 90], [4, 80], [5, 45]]), sample: 'Tea', amounts: { I: 2 } },
    { file: traceFile('milk.csv', [[2, 250], [3, 150], [4, 78], [5, 60]]), sample: 'Milk', amounts: { I: 2 } },
  ];
}
export const compounds = (...more) => [['A', 2], ['B', 3], ['I', 4], ['C', 5]].map(([name, retention_min]) => ({ name, retention_min, window_min: 0.2, ...more.find((m) => m.name === name) }));
/** A method with an internal standard, a borrowed curve, a group, qualifiers, rules, checks, columns and the blank rule. */
export const fullMethod = () => ({
  blank: 'latest', compounds: [...compounds({ name: 'A', internal: 'I', qualifiers: [{ signal: 'UV 280', relative_percent: 20 }] }, { name: 'B', internal: 'I', curve: 'A', factor: 0.6 }), { name: 'Sum', group: { members: ['A'], windows: [{ start_min: 2.7, end_min: 3.3 }] } }],
  calibration: { curve: 'linear', weight: '1/x', unit: 'mg/L' }, limits: { min_r2: 0.9, max_tailing: 3 },
  rules: [{ kind: 'leave_out', stretches: [[0, 0.5], [7, 7.5]] }, { kind: 'smallest_area', area: 1 }, { kind: 'smallest_share', percent: 0.1 }, { kind: 'flat', start_min: 1, end_min: 6, level: 'start' }],
  tests: [{ name: 'A is there', peak: 'A', metric: 'area', statistic: 'value', min: 10 }, { name: 'Apart', peak: 'B', other: 'A', metric: 'resolution_half', statistic: 'value', runs: ['Std 1'], min: 1.5 }],
  columns: [{ name: 'Ratio', formula: 'peak.A.area / peak.B.area', unit: 'x', min: 0.1, max: 50 }],
});
export const parsed = (file) => JSON.parse(readFileSync(file, 'utf8'));
/** Methods that together set every field a method has: where some shut others out, they stand in another one. */
export const variants = () => {
  const full = fullMethod();
  return {
    full: { ...full, void_min: 0.8, fixed_windows: true, integration: { peak_width_min: 0.11, widening: 0.01, slope: 0.001, min_height: 0.02, from_min: 0.1, to_min: 7.9, overlap: 'drop', dips: true }, limits: { min_resolution: 1.4, min_tailing: 0.7, max_tailing: 3.1, min_plates: 1500, min_signal_to_noise: 9, min_r2: 0.91, max_error_percent: 16, max_rsd_percent: 6, max_blank_percent: 1.2 } },
    impurities: { compounds: compounds({ name: 'B', relative_response: 1.5, limit_percent: 70 }), related: { main: 'A', against: 'reference', reference: { sample: 'Std 1', percent: 0.5 }, threshold_percent: 0.06, limit_percent: 80, limit_total_percent: 300, ignore_before_min: 0.3, round_first: true, decimals: 3 } },
    uniformity: { compounds: compounds(), uniformity: { compound: 'A', target_percent: 101 }, calibration: { curve: 'linear', weight: '1/x2', unit: 'mg', internal: 'I', bracketing: 'overall' }, limits: { internal_range_percent: [60, 140], max_drift_percent: 12 } },
    heights: { compounds: compounds(), calibration: { curve: 'quadratic', weight: 'none', unit: 'mg/L', height: true } },
    factors: { compounds: compounds({ name: 'A', reference_spectrum: { name: 'A', nm: [220, 254, 280], values: [1, 0.8, 0.4], noise: 0.001, apex_min: 2.01 } }), calibration: { curve: 'average_factor', weight: 'none', unit: 'mg/L' }, limits: { max_factor_rsd_percent: 12.5 } },
    means: { compounds: compounds(), calibration: { curve: 'linear', weight: 'inverse_rsd', unit: 'mg/L', replicates: 'means', basis: 'relative_area' } },
    lent: { compounds: compounds(), calibration: { curve: 'linear', weight: 'none', unit: 'mg/L', source: { sequence: 'Monday', signal: 'UV 254', units: 'mAU', unit: 'mg/L', standards: [1, 2, 4].flatMap((k) => ['A', 'B', 'C', 'I'].map((compound, i) => ({ compound, amount: k, area: k * (100 - 20 * i) }))) } } },
  };
};
/** The amounts in a table that the page exported, a list for each run, in the order of the method's compounds. */
export function csv(file, method) {
  const cells = (l) => [...l.matchAll(/(?:^|,)(?:"((?:[^"]|"")*)"|([^,]*))/g)].map((m) => m[2] ?? m[1].replaceAll('""', '"'));
  const [head, ...body] = readFileSync(file, 'utf8').replace(/^\ufeff/, '').trimEnd().split('\r\n').map(cells);
  const unit = method.calibration?.unit, at = method.compounds.map((c) => head.indexOf(unit ? `${c.name} (${unit})` : c.name));
  return body.map((r) => at.map((k) => (r[k] ? +r[k] : null)));
}

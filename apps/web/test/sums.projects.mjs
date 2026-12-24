// The sequences of docs/sums.md, as projects. The numbers they must give were worked out with NumPy.
import { project } from './page.mjs';

const drug = [{ name: 'Drug', retention_min: 4, window_min: 0.2 }], one = { curve: 'one_point', unit: 'mg/mL' };

export const assay = () => {
  const std = { role: 'standard', sample: 'Standard', prep: { weight: 25.12, purity_percent: 99.5, volumes: [50, [5, 50]] } }, tablets = (n) => ({ sample: `Tablets ${n}`, prep: { weight: 612.4, volumes: [250, [5, 50]], unit_weight: 305.8, label_claim: 62.5 } });
  return project('assay', { compounds: drug, calibration: one }, [...[3000, 3006, 2991, 3003, 3000].map((a, i) => [`std ${i + 1}.csv`, [[4, a]], std]), ['t1.csv', [[4, 2948]], tablets(1)], ['t2.csv', [[4, 2952]], tablets(2)]]);
};
export const drift = (bracketing = 'none') => project(`drift ${bracketing}`, { compounds: drug, calibration: { curve: 'one_point', unit: '%', bracketing } }, [1, 0.99, 0.98, 0.97, 0.96, 0.95, 0.94].map((g, i) => (i % 2 ? [`sample ${(i + 1) / 2}.csv`, [[4, 3000 * g]], { sample: `Sample ${(i + 1) / 2}` }] : [`std ${i / 2 + 1}.csv`, [[4, 3000 * g]], { role: 'standard', amount: 100, sample: `Standard ${i / 2 + 1}` }])));
export const impurities = (related) => {
  const c = (name, t, r) => ({ name, retention_min: t, window_min: 0.1, relative_response: r });
  return project('impurities', { compounds: [c('Drug', 4, 1), c('A', 2, 0.5), c('B', 3, 1), c('C', 4.8, 1.6), c('D', 8, 0.5)], ...(related ? { related } : {}) },
    [['ref.csv', [[4, 100]], { sample: '0.1% solution' }], ['batch 1.csv', [[2, 60], [3, 45], [4, 100000], [4.8, 120], [5.24, 54], [8, 30]], { sample: 'Batch 1' }], ['batch 2.csv', [[2, 30], [4, 100000], [8, 75]], { sample: 'Batch 2' }]]);
};
export const REFERENCE = { main: 'Drug', against: 'reference', reference: { sample: '0.1% solution', percent: 0.1 }, threshold_percent: 0.05 };
export const tablets = () => project('tablets', { compounds: drug, calibration: one, uniformity: { compound: 'Drug' } }, [['std.csv', [[4, 1500]], { role: 'standard', amount: 0.5, sample: 'Standard' }],
  ...[93.23, 96.79, 94.84, 93.98, 104.42, 111.78, 100.33, 102.06, 104.58, 101.98].map((v, i) => [`tablet ${i + 1}.csv`, [[4, 15 * v]], { sample: `Tablet ${i + 1}`, prep: { volumes: [100], label_claim: 50 } }])]);

export const local = () => project('local', { compounds: drug, calibration: { unit: 'mg/L', bracketing: 'each' } },
  [0, 1, 2, 3].flatMap((i) => [
    ...[10, 20, 30].map((a) => [`set ${i + 1} ${a}.csv`, [[4, a * 10 * (i ? 1 : 1.067)]], { role: 'standard', amount: a, sample: `Set ${i + 1} ${a}` }]),
    ...(i < 3 ? [[`between ${i + 1}.csv`, [[4, 150]], { sample: `Between ${i + 1}` }]] : []),
  ]));
export const nine = () => project('nine', { compounds: drug, calibration: one, uniformity: { compound: 'Drug' } }, [['std.csv', [[4, 1500]], { role: 'standard', amount: 0.5, sample: 'Standard' }],
  ...[93.23, 96.79, 94.84, 93.98, 104.42, 111.78, 100.33, 102.06, 104.58].map((v, i) => [`tablet ${i + 1}.csv`, [[4, 15 * v]], { sample: `Tablet ${i + 1}`, prep: { volumes: [100], label_claim: 50 } }])]);
export const openBracket = () => project('open bracket', { compounds: drug, calibration: { curve: 'one_point', unit: 'mg/L', bracketing: 'each' } },
  [[10, 'Standard 10'], [20, 'Standard 20'], [30, 'Standard 30']].map(([a, sample]) => [`std ${a}.csv`, [[4, a * 100]], { role: 'standard', amount: a, sample }])
    .concat([['sample.csv', [[4, 1500]], { sample: 'Sample 1' }]]));

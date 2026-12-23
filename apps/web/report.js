// The report for paper or PDF: what was found, how far to trust it, and how it was measured.
import { $, choose, el, heads } from './view.js';
import { fixed, plain, short, size, when } from './names.js';
import { SvgPen, colourAt, drawCurve, drawRun } from './plot.js';
import { heightFor, single } from './chart.js';
import { ROLE, S, log, nameOf, native, result, troubles, unit, compoundAt } from './work.js';
import { checkText, equation, render } from './app.js';
import { STEADY, allWords, wordFor, wordText } from './steady.js';

const PARTS = [['curves', 'Calibration curves', true], ['charts', 'A chromatogram of every run', true], ['peaks', 'Every peak of every run', false], ['method', 'Method and limits', true]];

const table = (head, rows, left = 1) => el('table', {}, heads(head.map((h, i) => [h, i < left ? 'l' : ''])), el('tbody', {}, rows.map((r) => el('tr', {}, r.map((c, i) => el('td', { className: i < left ? 'l' : '' }, c ?? ''))))));
const drawing = (w, h, draw) => { const pen = new SvgPen(w, h), d = el('div'); draw(pen); d.innerHTML = pen.toString(); return d; };
const leaf = (title, ...kids) => el('section', { className: 'leaf' }, el('h1', {}, title), ...kids);

export async function report() {
  if ($('.veil') || !S.runs.length) return;
  const last = JSON.parse(localStorage.getItem('isocratic-report') ?? '{}'), boxes = PARTS.map(([k, text, on]) => [k, el('label', { className: 'tick' }, el('input', { type: 'checkbox', checked: last[k] ?? on }), text)]);
  if (await choose('Print or save as PDF', el('div', { className: 'ticks' }, el('p', {}, 'Results, notes and failed checks are always on it. Add:'), boxes.map((b) => b[1])), ['Continue', 'Cancel']) !== 'Continue') return;
  const want = Object.fromEntries(boxes.map(([k, b]) => [k, b.querySelector('input').checked]));
  localStorage.setItem('isocratic-report', JSON.stringify(want));
  log('Print report', PARTS.filter(([k]) => want[k]).map((p) => p[1]).join(', '));
  $('#report').replaceChildren(...pages(want)); render();
  if (native) native.core.invoke('print_page'); else window.print();
}

function pages(want) {
  allWords();
  const C = S.method.compounds, u = unit() && ` (${unit().trim()})`, notes = [], K = S.method.calibration;
  // Notes are numbered and spelled out under the table, since paper has nothing to hover over.
  const mark = (list) => list.map((t) => { let i = notes.indexOf(t); if (i < 0) i = notes.push(t) - 1; return i + 1; });
  const amount = (r) => (a) => { if (a.peak == null) return 'none'; const list = mark([a.note, ...a.flags, a.manual && 'Baseline set by hand', wordFor(r, a.peak)?.steady === 'hangs' && `Hangs on choices. ${wordFor(r, a.peak).why.replace(/\.$/, '')}`].filter(Boolean)); return [a.amount == null ? 'no amount' : short(a.amount), list.length > 0 && el('sup', {}, list.join(', '))]; };
  const main = C.length ? table(['Sample', 'Type', ...C.map((c) => c.name + u)], S.runs.map((r) => [nameOf(r), ROLE[r.role], ...result(r).amounts.map(amount(r))]), 2) : table(['Sample', 'Type', 'Peaks', 'Detector', 'Acquired', 'File'], S.runs.map((r) => [nameOf(r), ROLE[r.role], String(result(r).peaks.length), r.signal.name, when(r.run.acquired), r.run.file]), 2);
  const limit = (c) => (c.check === 'Found' ? '' : `${c.at_least ? 'at least' : 'at most'} ${plain(c.limit)}`), name = (id) => nameOf(S.runs.find((r) => r.id === id));
  const wrong = [...S.out.problems.map((x) => [name(x.run), '', x.problem, '', '']), ...S.out.curves.filter((c) => c.pass === false).map((c) => ['Calibration', c.compound, 'R²', c.fit.r2.toFixed(5), `at least ${plain(S.method.limits.min_r2)}`]), ...S.out.repeats.filter((g) => g.pass === false).map((g) => [[...new Set(g.runs.map(name))].join(', '), g.compound, 'Spread of repeats', `${fixed(g.rsd_percent)}%`, `at most ${plain(S.method.limits.max_rsd_percent)}%`]),
    ...S.runs.flatMap((r) => result(r).checks.filter((c) => !c.pass).map((c) => [nameOf(r), c.compound, c.check, c.check === 'Found' ? 'missing' : checkText(c), limit(c)]))];
  const tested = S.out.passed + S.out.failed, edits = S.runs.filter((r) => r.edits.length), assumed = S.runs.flatMap((r) => [...r.run.notes, ...result(r).notes].map((n) => `${nameOf(r)}: ${n}`));
  const words = S.runs.flatMap((r) => (C.length ? result(r).amounts.map((a) => a.peak) : result(r).peaks.map((_, k) => k)).filter((k) => k != null).map((k) => wordFor(r, k).steady)), count = (w) => words.filter((x) => x === w).length;
  const steadiness = words.length > 0 && el('p', { className: 'gap' }, `Each ${C.length ? 'result' : 'peak'} was measured again with a narrower and a wider peak width. ${Object.entries(STEADY).map(([w, text]) => `${text}: ${count(w)}`).join('. ')}. This is not an error bar, and it cannot see a hidden peak.`);
  const out = [
    el('h1', {}, S.name),
    el('p', {}, `Printed ${new Date().toLocaleString()} by ${S.who}, with Isocratic ${S.version}. Not validated for regulated use.`),
    el('p', {}, tested ? `${S.out.passed} checks passed, ` : 'Nothing was tested: no run is a standard or a check with a named compound.', tested > 0 && el('span', { className: S.out.failed ? 'no' : '' }, `${S.out.failed} failed.`), ` ${edits.length ? `Hand edits in ${edits.length} of ${S.runs.length} runs.` : 'No hand edits.'} Audit trail: ${S.trail.length} entries, last seal ${S.trail.at(-1).hash.slice(0, 16)}.`),
    troubles().map((t) => el('p', { className: 'no' }, `Opened with a problem on ${new Date(t.entry.when).toLocaleString()}: ${t.entry.detail}.`)),
    el('div', { className: 'gap' }, main), notes.length > 0 && el('ol', { className: 'notes' }, notes.map((n) => el('li', {}, n))), steadiness,
    S.out.repeats.length > 0 && el('div', { className: 'gap' }, el('h2', {}, 'Repeats'), table(['Runs', 'Compound', 'Count', 'Mean', 'RSD'], S.out.repeats.map((g) => [[...new Set(g.runs.map(name))].join(', '), g.compound, String(g.count), g.of === 'amount' ? short(g.mean) + unit() : size(g.mean), `${fixed(g.rsd_percent)}%`]), 2)),
    wrong.length > 0 && el('div', { className: 'gap' }, el('h2', {}, 'Checks that failed'), table(['Run', 'Compound', 'Check', 'Value', 'Limit'], wrong, 3)),
    assumed.length > 0 && el('div', { className: 'gap' }, el('h2', {}, 'What to know about the runs'), el('ul', { className: 'notes' }, assumed.map((n) => el('li', {}, n)))),
  ];
  if (want.curves && C.length) out.push(leaf('Calibration', el('p', { className: 'gap' }, `${{ linear: 'Straight line', linear_zero: 'Straight line through zero', quadratic: 'Quadratic' }[K.curve]}, ${K.weight === 'none' ? 'not weighted' : `weighted ${K.weight === '1/x2' ? '1/x²' : K.weight}`}, by peak ${K.height ? 'height' : 'area'}${K.internal ? `, divided by ${K.internal} in the same run` : ''}. Lower bars show the error of each standard. Hollow ones were left out.`), el('div', { className: 'curves' }, S.out.curves.filter((c) => !c.internal).map((c) => {
    const gone = c.points.filter((p) => p.skipped || p.zero);
    return el('div', { className: 'curve' }, el('h2', {}, c.compound), c.points.length > 0 && drawing(420, 250, (pen) => drawCurve(pen, 420, 250, { curve: c, colour: colourAt(C.findIndex((x) => x.name === c.compound), true), unit: K.unit, unknowns: [], forPaper: true })), el('p', {}, c.fit ? `${equation(c.fit)}. R² ${c.fit.r2.toFixed(5)}. Detection limit ${short(c.fit.lod, 3)}${unit()}, quantitation limit ${short(c.fit.loq, 3)}${unit()}.` : c.problem, gone.length > 0 && ` Left out: ${gone.map((p) => name(p.run)).join(', ')}.`, c.notes.length > 0 && ` ${c.notes.join('. ')}.`));
  }))));
  if (want.charts) out.push(leaf('Chromatograms', el('div', { className: 'curves' }, S.runs.map((r) => { const s = r.signal, x1 = s.start_min + s.step_min * (s.values.length - 1); return el('div', { className: 'curve' }, el('h2', {}, nameOf(r)), el('p', {}, [ROLE[r.role], s.name, when(r.run.acquired), r.edits.length > 0 && `${r.edits.length} hand edit${r.edits.length > 1 ? 's' : ''}`].filter(Boolean).join(', ')), drawing(560, 270, (pen) => drawRun(pen, 560, 270, single(true, r, { x0: s.start_min, x1, ...heightFor(s, s.start_min, x1, result(r)) })))); }))));
  if (want.peaks) out.push(leaf('Peaks', S.runs.map((r) => { const res = result(r); return el('div', { className: 'run-peaks' }, el('h2', {}, nameOf(r)), el('p', {}, `${r.run.file}. SHA-256 ${r.run.sha256}`), res.peaks.length ? table(['Peak', 'Retention', 'Area', 'Height', `Amount${u}`, 'Resolution', 'Tailing', 'Plates', 'S/N', 'Type', 'Steadiness'], res.peaks.map((p, k) => { const a = res.amounts[compoundAt(res, k)]; return [a?.compound ?? `Peak ${k + 1}`, fixed(p.retention_min, 3), size(p.area), size(p.height), short(a?.amount), fixed(p.resolution), fixed(p.tailing), fixed(p.plates, 0), fixed(p.signal_to_noise, 0), `${p.kind}${p.manual && p.kind !== 'MM' ? ', by hand' : ''}${(a?.flags ?? p.warnings).length ? ' !' : ''}`, wordText(r, k)]; })) : el('p', {}, 'No peaks.')); }), el('p', { className: 'gap' }, 'Type: B meets the baseline, V a valley, Fit was separated with fitted curves, MM was set by hand. An exclamation mark means a warning, spelled out in the app.')));
  if (want.method) {
    const I = S.method.integration, L = S.method.limits, auto = (v, now) => (v != null ? plain(v) : now != null ? `${short(now, 3)}, measured from the runs` : 'automatic'), lim = (v) => (v == null ? 'not tested' : plain(v));
    out.push(leaf('Method', el('div', { className: 'curves' }, table(['Finding peaks', ''], [['Narrowest peak (min)', auto(I.peak_width_min, S.out.peak_width_min)], ['Widening per minute', auto(I.widening, S.out.widening)], ['Slope', auto(I.slope)], ['Smallest height', auto(I.min_height)], ['From', I.from_min != null ? `${plain(I.from_min)} min` : 'start of run'], ['To', I.to_min != null ? `${plain(I.to_min)} min` : 'end of run'], ['Merged peaks', { auto: 'automatic', drop: 'drop line', fit: 'curve fit' }[I.overlap]]]),
      table(['Limits', ''], [['Resolution at least', lim(L.min_resolution)], ['Tailing', `${lim(L.min_tailing)} to ${lim(L.max_tailing)}`], ['Plates at least', lim(L.min_plates)], ['Signal to noise at least', lim(L.min_signal_to_noise)], ['R² at least', lim(L.min_r2)], ['Error at most (%)', lim(L.max_error_percent)], ['Spread of repeats at most (%)', lim(L.max_rsd_percent)]])),
    C.length > 0 && el('div', { className: 'gap' }, table(['Compound', 'Retention (min)', 'Window (min)'], C.map((c) => [c.name, plain(c.retention_min), `± ${plain(c.window_min)}`])), el('p', { className: 'gap' }, S.method.fixed_windows ? 'Windows stay where they are in every run.' : 'Windows move along in a run where several compounds came early or late together, and the report names that run. ' + (S.out.runs.some((r) => r.notes.some((n) => n.includes('moved along'))) ? '' : 'Here that was not needed.'))),
    edits.length > 0 && el('div', { className: 'gap' }, el('h2', {}, 'Hand edits'), table(['Run', 'Edit'], edits.flatMap((r) => r.edits.map((e) => [nameOf(r), e.kind === 'split' ? `Split at ${fixed(e.at_min, 3)} min` : `${e.kind === 'set' ? 'Baseline' : 'Removed'} from ${fixed(e.start_min, 3)} to ${fixed(e.end_min, 3)} min`])), 2))));
  }
  return out.flat().filter(Boolean);
}

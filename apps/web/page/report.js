// The report for paper or PDF. Blood words and lays it out (apps/page/report.blood, report_leaves.blood).
// Here are the browser's parts: the box, what is remembered, the drawings and the printer.
import { askRuns } from './acts.js';
import { $, choose, el, grow } from './view.js';
import { SvgPen, colourAt, drawCurve, drawMany, drawRun } from './plot.js';
import { curveNames, heightFor, single, stackOf } from './chart.js';
import { S, countsIn, log, native, result, troubles } from './work.js';
import { handChanges, render } from './app.js';
import { allWords, wordFor } from './steady.js';

export const report = () => withTools(async () => {
  if ($('.veil') || !S.runs.length) return;
  const [title, tree, answers, keys] = askRuns('reportDialog', JSON.parse(localStorage.getItem('isocratic-report') ?? '{}')), box = el('div', {}, grow(tree)), ticks = [...box.querySelectorAll('input')];
  if (await choose(title, box.firstChild, answers) !== answers[0]) return;
  const want = Object.fromEntries(keys.map((k, i) => [k, ticks[i].checked]));
  localStorage.setItem('isocratic-report', JSON.stringify(want));
  log('Print report', askRuns('reportSaid', want));
  allWords();
  const sheet = el('div', {}, grow(askRuns('reportPages', want, reportFacts())));
  for (const place of sheet.querySelectorAll('[data-draw]')) { const [what, i] = place.dataset.draw.split(' '); delete place.dataset.draw; place.innerHTML = REPORT_DRAWS[what](Number(i)); }
  $('#report').replaceChildren(...sheet.childNodes);
  render();
  if (native) native.core.invoke('print_page'); else window.print();
});

// What the page keeps and Blood does not see: the files, the hand edits, the word for every peak, the audit trail, and times as this browser writes them.
const reportFacts = () => ({
  printed: new Date().toLocaleString(), entries: S.trail.length, seal: S.trail.at(-1).hash.slice(0, 16), hand: handChanges(), agreed: S.trail.filter((t) => t.entry.action === 'Accept agent suggestion').length,
  troubles: troubles().map((t) => [new Date(t.entry.when).toLocaleString(), t.entry.detail]),
  runs: S.runs.map((r) => ({ signal: r.signal.name, units: r.signal.units, axis: r.signal.axis, acquired: r.run.acquired, file: r.run.file, injection: r.run.injection, sha256: r.run.sha256, notes: r.run.notes, edits: r.edits, words: result(r).peaks.map((_, k) => { const w = wordFor(r, k); return w ? [w.steady, w.why] : null; }) })),
});

// The drawings, by the word that Blood leaves in their place.
const reportInk = (w, h, draw, what) => { const pen = new SvgPen(w, h); draw(pen, w, h, what); return pen.toString(); };
const REPORT_DRAWS = {
  curve: (i) => { const c = S.out.curves[i]; return reportInk(420, 250, drawCurve, { curve: c, colour: colourAt(S.method.compounds.findIndex((x) => x.name === c.compound), true), names: curveNames(c), unknowns: [], forPaper: true }); },
  all: (n) => reportInk(1140, Math.min(620, 200 + n * 24), drawMany, stackOf(S.runs.filter((r) => countsIn(r) === countsIn()))),
  run: (i) => { const r = S.runs[i], s = r.signal, x1 = s.start_min + s.step_min * (s.values.length - 1); return reportInk(560, 270, drawRun, single(true, r, { x0: s.start_min, x1, ...heightFor(s, s.start_min, x1, result(r)) })); },
};

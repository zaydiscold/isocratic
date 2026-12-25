// How far a result can be trusted, what would move it, and the sums behind it. The engine works all
// of it out. It is asked a moment after the screen has settled, once, and the answer is kept.
import { blood } from './blood.js';
import { call } from './engine.js';
import { $, el, grow, morph, overlay, toast } from './view.js';
import { repaint } from './chart.js';
import { against } from './why.js';
import { S, asked, compoundAt, log, native, now, result } from './work.js';

// Answers belong to one result of the whole sequence. Any change makes a new one, and these go with the old.
const answers = new WeakMap();
const kept = () => { if (!answers.has(S.out)) answers.set(S.out, { words: new Map(), peaks: new Map() }); return answers.get(S.out); };
const batch = (more) => ({ method: S.method, runs: S.runs.map(asked), peak_width_min: S.out.peak_width_min, widening: S.out.widening, ...more });
const keyOf = (r, k) => `${r.id}:${k}`;

// One word for every result ----------------------------------------------

/** The word for one peak of a run, if it is known by now. */
export const steadyIn = (r) => kept().words.get(r.id);
export const wordFor = (r, k) => steadyIn(r)?.[k];
function learn(list) { const said = call('steady', batch({ only: list.map((r) => r.id) })); for (const r of said.runs) kept().words.set(r.id, r.peaks); }
const unknown = () => S.runs.filter((r) => !kept().words.has(r.id));
/** Everything that goes on paper or into a file has its word. */
export function allWords() { const list = unknown(); if (list.length) learn(list); }

let marking = 0;
/** Works through the runs a few at a time, so the page stays quick, and fills in the marks as it goes. */
export function markSoon() {
  clearTimeout(marking);
  if (!S.out || !unknown().length) return;
  marking = setTimeout(() => {
    if (!S.out || S.tab !== 'Results') return;
    learn(unknown().slice(0, 6));
    for (const at of document.querySelectorAll('[data-word]')) { const [id, k] = at.dataset.word.split(':').map(Number), r = S.runs.find((x) => x.id === id); if (r) morph(at, wordMark(r, k)); }
    const key = $('#ringkey'); if (key) morph(key, ringKey());
    markSoon();
  }, 60);
}
/** Says under the table what the ring means, once there is one. */
export const ringKey = () => grow(blood('ringKey', S.runs.some((r) => result(r).amounts.some((a) => a.peak != null && wordFor(r, a.peak)?.steady === 'hangs'))));
/** A quiet ring beside a result that hangs on choices. Nothing beside the others. */
export const wordMark = (r, k) => grow(blood('wordMark', keyOf(r, k), wordFor(r, k) ?? null));

// The selected peak -------------------------------------------------------

const explained = (r = now(), k = S.peak) => kept().peaks.get(keyOf(r, k));
let asking = 0, allWays = false;
function askSoon() {
  const out = S.out, r = now(), k = S.peak;
  clearTimeout(asking);
  asking = setTimeout(() => {
    if (S.out !== out || now() !== r || S.peak !== k || S.tab !== 'Review') return;
    try { kept().peaks.set(keyOf(r, k), call('explain', batch({ run: r.id, peak: k }))); } catch (e) { kept().peaks.set(keyOf(r, k), { failed: e.message }); }
    const part = $('#steady'), big = $('#amount'); if (part) morph(part, steadyPart()); if (big) morph(big, amountPart());
  }, 140);
}

/** The amount in large. Digits that change with the choices below it are lighter. */
export function amountPart() {
  const res = result(), a = res.amounts[compoundAt(res, S.peak)], v = explained();
  return grow(blood('amountPart', a.amount, v && { of: v.of, moves: v.moves && { low: v.moves.low, high: v.moves.high } }, against(now(), a.compound)?.state === 'not usable', S.method.calibration.unit));
}

// Blood words an explanation once, folded and unfolded, and the page keeps what it said.
const worded = new WeakMap(), STEADY_DEEDS = { sums: () => sums(), allWays: () => { allWays = !allWays; morph($('#steady'), steadyPart()); } };
let steadyWaits;
/** Sections for the panel beside the chart, about the selected peak. */
export function steadyPart() {
  const v = explained();
  if (!v) { askSoon(); return grow(steadyWaits ??= blood('steadyPart', null)); }
  if (!worded.has(v)) worded.set(v, []);
  return grow(worded.get(v)[+allWays] ??= blood('steadyPart', v, allWays), STEADY_DEEDS);
}

/** The other way being pointed at, for the chart. */
export const trialNow = () => (S.trial?.out === S.out && S.trial.peak === S.peak && S.trial.run === S.at ? S.trial.way : null);
function point(e) {
  const i = e.target.closest?.('#steady [data-way]')?.dataset.way, way = i == null ? null : explained()?.moves?.ways[i], next = way?.baseline ? way : null;
  if ((S.trial?.way ?? null) === next) return;
  S.trial = next && { out: S.out, run: S.at, peak: S.peak, way: next }; repaint();
}
for (const kind of ['pointerover', 'focusin']) addEventListener(kind, point);

// The sums ----------------------------------------------------------------


/** Every step from the trace to the number, to read, copy or print. */
export const sums = () => withTools(openSums);
function openSums() {
  const v = explained();
  if (!v || v.failed || $('.veil')) return;
  const r = now(), k = S.peak, points = () => blood('pointsText', v.measured_in, call('explain', batch({ run: r.id, peak: k, moves: false, points: true })).points);
  const print = () => { close(); log('Print the sums', blood('sumsTitle', v)); $('#report').replaceChildren(grow(blood('sumsPrint', v, S.version, new Date().toLocaleString(), S.who))); if (native) native.core.invoke('print_page'); else window.print(); };
  const close = overlay(grow(blood('sumsBox', v, S.version), { copy: () => copyWords(blood('sumsText', v, S.version), 'Copied, every step'), copyPoints: () => copyWords(points(), 'Copied. Paste the points into a spreadsheet to add them up'), print, close: () => close() }));
}

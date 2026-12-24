// How far a result can be trusted, what would move it, and the sums behind it. The engine works all
// of it out. It is asked a moment after the screen has settled, once, and the answer is kept.
import { call } from './engine.js';
import { $, button, el, heads, morph, overlay, toast } from './view.js';
import { fixed, plain, short, signed } from './names.js';
import { repaint } from './chart.js';
import { against } from './why.js';
import { S, asked, compoundAt, log, nameOf, native, now, result, unit } from './work.js';

export const STEADY = { steady: 'Steady', moves: 'Moves a little', hangs: 'Depends on choices made' };
const MARKS = { steady: '●', moves: '◐', hangs: '○' };
// Answers belong to one result of the whole sequence. Any change makes a new one, and these go with the old.
const answers = new WeakMap();
const kept = () => { if (!answers.has(S.out)) answers.set(S.out, { words: new Map(), peaks: new Map() }); return answers.get(S.out); };
const batch = (more) => ({ method: S.method, runs: S.runs.map(asked), peak_width_min: S.out.peak_width_min, widening: S.out.widening, ...more });
const keyOf = (r, k) => `${r.id}:${k}`;

// One word for every result ----------------------------------------------

/** The word for one peak of a run, if it is known by now. */
export const wordFor = (r, k) => kept().words.get(r.id)?.[k];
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
export function ringKey() {
  const some = S.runs.some((r) => result(r).amounts.some((a) => a.peak != null && wordFor(r, a.peak)?.steady === 'hangs'));
  return el('p', { id: 'ringkey', className: 'soft ringkey' }, some && [el('span', { 'aria-hidden': 'true' }, '○'), ' Depends on choices made: other reasonable ways to measure give another number. Click one to see which.']);
}
/** A quiet ring beside a result that hangs on choices. Nothing beside the others. */
export function wordMark(r, k) {
  const w = wordFor(r, k), on = w?.steady === 'hangs';
  return el('span', { className: `ring${on ? ' on' : ''}`, 'data-word': keyOf(r, k), title: on ? `Depends on choices made. ${w.why}` : null, role: on ? 'img' : null, 'aria-label': on ? 'Depends on choices made' : null }, on ? ' ○' : '');
}
export const wordText = (r, k) => { const w = wordFor(r, k); return w ? STEADY[w.steady] : ''; };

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

const spread = (v) => (v?.moves && v.of === 'amount' ? v.moves.high - v.moves.low : 0);
/** The amount in large. Digits that change with the choices below it are lighter. */
export function amountPart() {
  const res = result(), a = res.amounts[compoundAt(res, S.peak)], text = short(a.amount), wide = spread(explained());
  // The place of each digit: 0 for ones, -1 for tenths.
  const point = text.includes('.') ? text.indexOf('.') : text.length;
  let place = text.slice(0, point).replace(/\D/g, '').length, cut = text.length, seen = false;
  if (wide > 0 && !/e/i.test(text)) for (let i = 0; i < text.length; i++) {
    if (!/\d/.test(text[i])) continue;
    place--;
    // The first digit always stands, or there would be no number left.
    if (seen && wide >= 10 ** place) { cut = i; break; }
    if (text[i] !== '0') seen = true;
  }
  if (text[cut - 1] === '.') cut--;
  const loose = text.slice(cut);
  return el('div', { className: `big${against(now(), a.compound)?.state === 'not usable' ? ' no' : ''}`, id: 'amount', title: loose ? 'The lighter digits change with the choices listed below' : null }, text.slice(0, cut), loose && el('span', { className: 'loose' }, loose), el('small', {}, S.method.calibration.unit));
}

const unitOf = (v) => (v.unit ? ` ${v.unit.replace('·', ' × ')}` : '');
const shiftText = (v) => (v == null ? 'not found' : Math.abs(v) < 0.005 ? '0%' : `${signed(v, Math.abs(v) < 10 ? 2 : 0)}%`);
/** Two ends of a range with as many digits as it takes to tell them apart. */
function range(a, b) {
  for (let n = 2; n < 7; n++) if (short(a, n) !== short(b, n) || n === 6) return n < 6 || short(a, 6) !== short(b, 6) ? [short(a, Math.max(n, 3)), short(b, Math.max(n, 3))] : [short(a), short(a)];
}
/** Where the other choices fall. Never narrower than five percent to each side, so a steady result looks steady. */
function strip(v) {
  const ways = v.moves.ways.map((w, i) => ({ ...w, i })).filter((w) => w.change_percent != null), far = Math.min(100, Math.max(5, ...ways.filter((w) => w.counts).map((w) => Math.abs(w.change_percent)))) * 1.08;
  const x = (c) => 50 + (Math.max(-far, Math.min(far, c)) / far) * 50, off = (n) => (v.value ? 100 * (n / v.value - 1) : 0), [low, high] = range(v.moves.low, v.moves.high), a = x(off(v.moves.low)), b = x(off(v.moves.high));
  return el('div', { className: 'strip' },
    el('p', { className: 'soft' }, low === high ? 'Other reasonable choices give the same.' : ['Other reasonable choices give ', el('b', {}, `${low} to ${high}`), unitOf(v)]),
    el('div', { className: 'line', role: 'img', 'aria-label': `Other choices give ${low} to ${high}${unitOf(v)}` }, el('i', { className: 'span', style: `left:${a}%;width:${Math.max(0, b - a)}%` }),
      ways.map((w) => el('i', { className: `tick${w.counts ? '' : ' aside'}`, 'data-way': String(w.i), style: `left:${x(w.change_percent)}%`, title: `${w.what}: ${short(w.value)}, ${shiftText(w.change_percent)}` })), el('i', { className: 'here', style: 'left:50%' })),
    el('div', { className: 'ends' }, el('span', {}, `−${fixed(far, 0)}%`), el('span', {}, 'now'), el('span', {}, `+${fixed(far, 0)}%`)));
}

/** Sections for the panel beside the chart, about the selected peak. */
export function steadyPart() {
  const v = explained();
  if (!v) { askSoon(); return el('section', { id: 'steady' }, el('h2', {}, 'How steady the peak is'), el('p', { className: 'soft', 'aria-live': 'polite' }, 'Measuring it in other ways'), el('div', { className: 'wait' })); }
  if (v.failed) return el('section', { id: 'steady' }, el('h2', {}, 'How steady the peak is'), el('p', { className: 'soft' }, `This could not be worked out: ${v.failed}.`));
  const s = v.steadiness, ways = v.moves.ways, shown = allWays ? ways : ways.slice(0, 4);
  return el('section', { id: 'steady' },
    el('h2', {}, 'How steady the peak is', el('button', { type: 'button', className: 'link right', onclick: sums, title: 'Every step from the trace to this number' }, 'Show the sums')),
    v.label && el('div', { className: 'note' }, el('b', {}, 'Look at a standard first. '), v.label.text),
    el('p', { className: `word ${s.steady}` }, el('span', { 'aria-hidden': 'true' }, MARKS[s.steady]), ` ${STEADY[s.steady]}`),
    el('p', { className: 'soft', title: v.limits_of_this }, s.why, v.curve_moves && !v.label && ` ${v.curve_moves}`),
    ways.length > 0 && strip(v),
    ways.length > 0 && el('ul', { className: 'ways' }, shown.map((w, i) => el('li', {}, el(w.baseline ? 'button' : 'div', { className: 'way', type: w.baseline ? 'button' : null, 'data-way': String(i), title: w.counts ? (w.baseline ? 'Point here to see it on the chart' : null) : 'Shown, but not in the range: it cuts real area away' }, el('span', {}, w.what, !w.counts && el('small', {}, ' loses area')), el('span', {}, shiftText(w.change_percent)))))),
    ways.length > 4 && el('button', { type: 'button', className: 'link', 'aria-expanded': String(allWays), onclick: () => { allWays = !allWays; morph($('#steady'), steadyPart()); } }, allWays ? 'Fewer choices' : `All ${ways.length} choices`));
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

const standardRow = (q) => [q.sample, plain(q.amount), short(q.back), q.error_percent == null ? '' : `${signed(q.error_percent, 2)}%`, q.used ? 'yes' : `no, ${q.why_not}`];
const titleOf = (v) => `${v.compound ?? `Peak at ${fixed(v.retention_min, 3)} ${v.measured_in ?? 'min'}`} in ${v.sample}`;
function wayRow(w) { return [w.what, w.value == null ? 'not found' : short(w.value), w.value == null ? '' : shiftText(w.change_percent), w.counts ? '' : 'not in the range, it cuts real area away']; }

/** The same page as plain text. */
function sumsText(v) {
  const line = (cells) => cells.filter((c) => c !== '').join('\t');
  return [titleOf(v), `${short(v.value, 9)}${unitOf(v)}`, `${STEADY[v.steadiness.steady]}. ${v.steadiness.why}`, v.limits_of_this, v.curve_moves, v.label?.text, ...v.warnings.map((w) => `Warning: ${w}`), '',
    ...v.steps.flatMap((s, i) => [`${i + 1}. ${s.title}. ${s.text}`, s.sum && `   ${s.sum}`]), ...(v.standards.length ? ['', line(['Standard', 'Stated', 'Found', 'Error', 'Used']), ...v.standards.map((q) => line(standardRow(q)))] : []),
    ...(v.moves.ways.length ? ['', line(['Another choice', 'Gives', 'Change']), ...v.moves.ways.map((w) => line(wayRow(w)))] : []), '', `File: ${v.file}`, `SHA-256: ${v.sha256}`, `Signal: ${v.signal}`, `Isocratic ${S.version}`].filter((x) => x != null && x !== false && x !== undefined).join('\n');
}
async function copyWords(text, said) {
  try { await navigator.clipboard.writeText(text); } catch {
    const box = el('textarea', { value: text }), back = document.activeElement; ($('.veil') ?? document.body).append(box); box.select(); document.execCommand('copy'); box.remove(); back?.focus();
  }
  toast(said);
}

function sumsPage(v) {
  const table = (head, rows, left = 1) => el('table', {}, heads(head.map((h, i) => [h, i < left || h === 'Used' || h === '' ? 'l' : ''])), el('tbody', {}, rows.map((r) => el('tr', {}, r.map((c, i) => el('td', { className: i < left || head[i] === 'Used' || head[i] === '' ? 'l' : '' }, c))))));
  const s = v.steadiness;
  return [
    el('p', { className: 'answer' }, el('b', {}, `${short(v.value, 6)}${unitOf(v)}`), v.note && el('span', { className: 'soft' }, ` ${v.note}`)),
    v.label && el('div', { className: 'note' }, el('b', {}, 'Look at a standard first. '), v.label.text),
    v.warnings.map((w) => el('p', { className: 'note' }, w)),
    el('ol', { className: 'steps' }, v.steps.map((x) => el('li', {}, el('h3', {}, x.title), el('p', {}, x.text), x.sum && el('code', {}, x.sum)))),
    v.standards.length > 0 && el('section', {}, el('h3', {}, 'The standards behind the curve'), el('p', { className: 'soft' }, 'Found is what the curve makes of the standard’s own response.'), el('div', { className: 'scroll' }, table(['Standard', 'Stated', 'Found', 'Error', 'Used'], v.standards.map(standardRow)))),
    el('section', {}, el('h3', {}, STEADY[s.steady]), el('p', {}, s.why, v.curve_moves && ` ${v.curve_moves}`), el('p', { className: 'soft' }, v.limits_of_this)),
    v.moves.ways.length > 0 && el('section', {}, el('h3', {}, 'What other choices give'), el('div', { className: 'scroll' }, table(['Another choice', 'Gives', 'Change', ''], v.moves.ways.map(wayRow)))),
    el('p', { className: 'soft source' }, `${v.file}, ${v.signal || 'one signal'}. SHA-256 ${v.sha256}. Isocratic ${S.version}. Not validated for regulated use.`),
  ];
}
/** Every step from the trace to the number, to read, copy or print. */
export function sums() {
  const v = explained();
  if (!v || v.failed || $('.veil')) return;
  const r = now(), k = S.peak, points = () => { const p = call('explain', batch({ run: r.id, peak: k, moves: false, points: true })).points; return `${v.measured_in ? `Volume (${v.measured_in})` : 'Time (min)'}\tSignal\tBaseline\n${p.map((q) => q.join('\t')).join('\n')}`; };
  const print = () => { close(); log('Print the sums', titleOf(v)); $('#report').replaceChildren(el('div', { className: 'sums' }, el('h1', {}, titleOf(v)), el('p', { className: 'soft' }, `Printed ${new Date().toLocaleString()} by ${S.who}.`), sumsPage(v))); if (native) native.core.invoke('print_page'); else window.print(); };
  const close = overlay(el('div', { className: 'box sums', role: 'dialog', 'aria-label': `The sums behind ${titleOf(v)}` },
    el('header', {}, el('h2', {}, titleOf(v)), el('div', { className: 'row' }, button('Copy', () => copyWords(sumsText(v), 'Copied, every step')), v.steps[0]?.title === 'The points' && button('Copy the points', () => copyWords(points(), 'Copied. Paste the points into a spreadsheet to add them up'), { title: 'Time, signal and baseline of every point under the peak' }), button('Print', print), button('Close', () => close(), { className: 'btn quiet' }))),
    el('div', { className: 'body', tabIndex: 0 }, sumsPage(v))));
}

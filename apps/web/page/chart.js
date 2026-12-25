// The chromatogram: what part of it is in view, how it is painted, and what the pointer does to it.
import { $, all, choose, grow, toast } from './view.js';
import { HELD, SvgPen, colourAt, drawCurve, drawMany, drawMap, drawRun, fitCanvas, signalSent, viewSent } from './plot.js';
import { S, change, compared, compoundAt, compute, countsIn, keep, methodIn, nameOf, now, restore, result, saveText, snapshot } from './work.js';
import { pick, render } from './app.js';
import { sketch } from './start.js';
import { trialNow } from './steady.js';
import { askRuns, showBlood } from './acts.js';
import { blood } from './blood.js';

/** A run as Blood reads it, and what the page looks at: one run, or those compared. */
const runSent = (r) => [r.id, signalSent(r.signal), r.floor], lookedAt = () => (S.mode === 'One' ? [now()] : compared()).map(runSent);
/** The lowest and highest level to show for a stretch of time. What is not integrated only counts when nothing else is there, and a stray point never does. */
export function heightFor(s, x0, x1, res) { const [y0, y1] = askRuns('heightFor', signalSent(s), x0, x1, res?.strays, res?.noise, countsIn()); return { y0, y1 }; }
// The view that shows everything, and the unit it was made for.
let whole = [null, null];
export const home = () => { S.view = S.runs.length ? askRuns('chartView', 'full', lookedAt()) : null; whole = [S.view, countsIn()]; };
export const zoomed = () => !!S.view && askRuns('chartView', 'zoomed', lookedAt(), viewSent(S.view));
export const zoomTo = (p) => { S.view = askRuns('zoomTo', p.retention_min, p.width_half_min, p.height, p.baseline); };
/** Another run. The whole of it when the last one was shown whole, or when it is over before the stretch being looked at. Otherwise the same stretch of time, at its own height. */
export const refit = () => { const v = S.runs.length ? askRuns('chartView', 'refit', lookedAt(), S.view && viewSent(S.view), whole) : true; if (v === true) home(); else if (v) S.view = v; };

// Painting --------------------------------------------------------------

let geometry = null;
// The engine holds the runs that are open, each signal at its place, and Blood the newest answer. What a drawing finds there is not sent.
HELD.signal = (s) => { for (const r of S.runs) { const k = r.signal === s ? r.trace : r.run.signals.indexOf(s); if (k >= 0) return [r.id, k]; } return null; };
HELD.peaks = (list) => { const k = S.out?.runs.findIndex((r) => r.peaks === list) ?? -1; if (k < 0) return null; showBlood(); return k; };
export let mapRow = null;
export function paint() {
  if (!S.runs.length) { const art = $('#art'); if (art) sketch(art); return; }
  const chart = $('#chart'), map = $('#map'), mini = $('#mini');
  if (chart) { const { ctx, w, h } = fitCanvas(chart); geometry = S.mode === 'One' ? drawRun(ctx, w, h, single()) : drawMany(ctx, w, h, many()); }
  if (map) mapRow = drawMap(map, { rows: S.runs.map((r) => ({ id: r.id, signal: r.signal, floor: r.floor, other: countsIn(r) !== countsIn() ? countsIn(r) : null, top: Math.max(0, ...(result(r)?.peaks ?? []).map((p) => p.height)) })), view: S.view, beside: S.mode === 'Stacked' ? map.clientWidth : null, current: now().id, marks: (countsIn() === methodIn() ? S.method.compounds : []).map((c, i) => ({ t: c.retention_min, colour: colourAt(i) })) }).row;
  const c = mini ? compoundAt(result(), S.peak) : -1;
  if (c >= 0) { const { ctx, w, h } = fitCanvas(mini); drawCurve(ctx, w, h / 0.76, { curve: S.out.curves[c], colour: colourAt(c), names: curveNames(S.out.curves[c]), unknowns: unknownsFor(c, now().id) }); }
  for (const box of all('canvas[data-curve]')) { const i = +box.dataset.curve, { ctx, w, h } = fitCanvas(box); box.spots = drawCurve(ctx, w, h, { curve: S.out.curves[i], colour: colourAt(i), names: curveNames(S.out.curves[i]), unknowns: unknownsFor(i) }); }
}
/** What a calibration plot counts across and up. */
export const curveNames = (curve) => askRuns('curveNames', signalSent((S.runs.find((x) => x.id === curve.points[0]?.run) ?? now()).signal));
export const single = (forPaper = false, r = now(), view = S.view) => {
  const res = result(r), I = countsIn(r) === methodIn() ? S.method.integration : {}, live = !forPaper && r === now();
  return { signal: r.signal, view, peaks: res.peaks, selected: live ? S.peak : null, hover: live ? S.hover : null, draft: live ? S.draft : null, trial: live ? trialNow() : null, from: I.from_min, to: I.to_min, marks: r.run.marks, forPaper, theirs: S.theirs ? r.signal.vendor : null,
    colour: (k) => { const c = compoundAt(res, k); return c < 0 ? null : colourAt(c, forPaper); }, names: (k) => res.amounts[compoundAt(res, k)]?.compound };
};
const several = (list, view, more) => ({ list: list.map((r) => ({ id: r.id, signal: r.signal, floor: r.floor, name: nameOf(r) })), view, ...more });
const many = (forPaper = false) => several(compared(), S.view, { stacked: S.mode === 'Stacked', current: now().id, forPaper, near: forPaper ? null : nearest, hover: forPaper ? null : S.hover, draft: forPaper ? null : S.draft });
/** The whole of some runs, one above the other, for paper. */
export const stackOf = (list) => several(list, askRuns('chartView', 'whole', list.map(runSent)), { stacked: true, forPaper: true });
/** Where the samples lie on a curve: of all runs, or of one. */
export const unknownsFor = (c, id) => askRuns('unknownsFor', c, id);

// At most once per frame: 1 paints the charts, 2 brings the whole page up to date.
let queued = 0, nearest = null;
const later = (much) => { const was = queued; queued = Math.max(queued, much); if (!was) requestAnimationFrame(() => { const q = queued; queued = 0; if (q > 1) render(); else paint(); }); };
export const repaint = () => later(1);
/** Several runs are drawn, and one of them is pointed at in the list. */
export const pointAt = (id) => { if (S.mode !== 'One' && S.tab === 'Review' && nearest !== id) { nearest = id; repaint(); } };
const soon = () => later(2);

// Pointer ---------------------------------------------------------------

/** What the peak under the pointer comes to, beside the pointer: its name, then what stands in the box where that is new. The table holds the same numbers, so nothing is read out twice. */
function showTip(said, at, canvas) {
  const box = $('#tip'); if (!box) return;
  box.hidden = !said; if (!said) return;
  const [name, ...inside] = said;
  if (inside.length) { box.dataset.peak = name; box.replaceChildren(...inside.map((tree) => grow(tree))); }
  box.style.transform = blood('chartTip', at.px, at.py, canvas.clientWidth, canvas.clientHeight, box.offsetWidth, box.offsetHeight);
}
export function bindChart(canvas) {
  if (!canvas || canvas.bound) return;
  canvas.bound = true;
  let drag = null, before, at = null;
  const settle = (t, a, b) => { S.peak = askRuns('chartInside', now().id, t, a, b); }, read = (text) => { const out = $('#read'); if (out) out.textContent = text; };
  // What Blood answers to a hand on the chart, one thing after the other. What is not here is a part of the page's state.
  const DOES = {
    drag: (d) => { if (d.kind === 'edge' && !d.moved) before = snapshot(); drag = d; },
    cursor: (name) => { canvas.style.cursor = name; }, read, tip: (said) => showTip(said, at, canvas),
    edge: (edit) => { restore(before); now().edits.push(edit); compute(); settle(drag.apex, edit.start_min, edit.end_min); },
    edit: ([name, detail, edit, middle]) => { change(name, detail, () => now().edits.push(edit)); if (middle != null) settle(middle, edit.start_min, edit.end_min); },
    keep: (said) => { keep(before, ...said); render(); }, near: () => zoomTo(result().peaks[S.peak]), home, pick: (id) => pick(id), render: () => render(), toast: (text) => toast(text),
  };
  const spot = (e) => { const b = canvas.getBoundingClientRect(); at = { px: e.clientX - b.left, py: e.clientY - b.top }; };
  const hand = (what, d, ...more) => {
    const said = askRuns('chartHand', what, runSent(now()), viewSent(S.view), geometry.frame, viewSent(geometry.view), at.px, at.py, S.tool, d, ...more);
    for (const [k, v] of Object.entries(said)) if (DOES[k]) DOES[k](v); else S[k] = v;
  };
  const nearestTo = () => (S.mode === 'One' ? null : geometry.near(at.px, at.py));

  canvas.addEventListener('pointerdown', (e) => {
    if (!geometry || e.button) return;
    canvas.setPointerCapture(e.pointerId); canvas.focus({ preventScroll: true });
    spot(e); hand('down', null, e.shiftKey);
  });
  canvas.addEventListener('pointermove', (e) => {
    if (!geometry || !S.view) return;
    spot(e); nearest = drag ? null : nearestTo();
    const r = nearest == null ? null : S.runs.find((x) => x.id === nearest), box = $('#tip');
    hand('move', drag, r && runSent(r), box?.childElementCount ? box.dataset.peak : null, e.pointerType === 'touch');
    if (drag?.kind === 'pan' || drag?.kind === 'edge') soon(); else repaint();
  });
  canvas.addEventListener('pointerup', (e) => { const d = drag, draft = S.draft; drag = null; S.draft = null; if (d && geometry) { spot(e); hand('up', d, draft, nearestTo()); } });
  canvas.addEventListener('pointercancel', () => { if (drag?.moved) { restore(before); compute(); } drag = null; S.draft = null; render(); });
  canvas.addEventListener('pointerleave', () => { S.hover = nearest = null; read(''); showTip(null); repaint(); });
  canvas.addEventListener('dblclick', (e) => { spot(e); hand('twice', null); });
  // The last bit of `Math.exp` is the browser's own, so how much nearer a turn of the wheel brings the chart is worked out here.
  canvas.addEventListener('wheel', (e) => { if (!geometry || !S.view) return; e.preventDefault(); spot(e); hand('wheel', null, Math.exp(Math.max(-60, Math.min(60, e.deltaY || e.deltaX)) * 0.006), e.altKey); soon(); }, { passive: false });
}

// Figures ---------------------------------------------------------------

const WIDE = 960, HIGH = 460;
const draw = (pen) => (S.tab === 'Review' && S.mode !== 'One' ? drawMany(pen, WIDE, HIGH, many(true)) : drawRun(pen, WIDE, HIGH, single(true)));
const figureName = () => askRuns('figureName', now().id);
export function saveSvg() { const pen = new SvgPen(WIDE, HIGH); draw(pen); return saveText(`${figureName()}.svg`, pen.toString(), 'image/svg+xml'); }
// Three dots for every point: 2,880 across, sharp in print.
export async function png(dots = 3) {
  const box = Object.assign(document.createElement('canvas'), { width: WIDE * dots, height: HIGH * dots }), ctx = box.getContext('2d');
  ctx.fillStyle = '#fff'; ctx.fillRect(0, 0, box.width, box.height); ctx.scale(dots, dots); draw(ctx);
  return new Promise((done) => box.toBlob(done, 'image/png'));
}
export const savePng = async () => saveText(`${figureName()}.png`, new Uint8Array(await (await png()).arrayBuffer()), 'image/png');
export async function copyPng() {
  try { await navigator.clipboard.write([new ClipboardItem({ 'image/png': png() })]); toast('Copied. Paste it into a document or a message'); } catch { if (await choose('This window may not copy pictures', 'Save it as a file instead?', ['Save PNG', 'Cancel']) === 'Save PNG') await savePng(); }
}

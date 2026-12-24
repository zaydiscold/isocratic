// The chromatogram: what part of it is in view, how it is painted, and what the pointer does to it.
import { $, all, choose, toast } from './view.js';
import { SvgPen, besideStack, colourAt, drawCurve, drawMany, drawMap, drawRun, fitCanvas, valueAt } from './plot.js';
import { S, areaHead, change, compared, compoundAt, compute, countsIn, heightHead, keep, methodIn, nameOf, now, restore, result, saveText, snapshot, unit } from './work.js';
import { fixed, short } from './names.js';
import { pick, render, sentence } from './app.js';
import { sketch } from './start.js';
import { trialNow } from './steady.js';

/** What the peak under the pointer comes to, beside the pointer. The table holds the same numbers, so nothing is read out twice. */
function showTip(at) {
  const box = $('#tip'); if (!box) return;
  const res = at && result(), k = res ? res.peaks.findIndex((p) => at.t >= p.start_min && at.t <= p.end_min) : -1;
  box.hidden = k < 0; if (k < 0) return;
  const p = res.peaks[k], c = compoundAt(res, k), a = res.amounts[c], u = countsIn();
  if (box.dataset.peak !== `${now().id} ${k}` || !box.childElementCount) {
    const line = (text, value) => value && el('div', {}, el('span', {}, text), el('b', {}, value));
    box.dataset.peak = `${now().id} ${k}`;
    box.replaceChildren(...[el('strong', {}, c >= 0 ? S.method.compounds[c].name : `Peak ${k + 1}`),
      line('Amount', a?.amount != null && `${short(a.amount)}${unit()}`), line(u === 'min' ? 'Retention' : 'Elutes at', `${fixed(p.retention_min, 3)} ${u}`), line('Area', p.area_percent != null && `${fixed(p.area_percent, 2)}%`),
      line('Width at half height', p.width_half_min > 0 && `${fixed(p.width_half_min, 3)} ${u}`), line('Resolution', p.resolution != null && fixed(p.resolution, 2)), line('Signal to noise', p.signal_to_noise > 0 && short(p.signal_to_noise)),
      p.warnings?.length > 0 && el('p', {}, sentence(p.warnings[0]))].filter(Boolean));
  }
  const { offsetWidth: w, offsetHeight: h } = box;
  box.style.transform = `translate(${Math.round(at.px + 18 + w > at.w ? Math.max(4, at.px - 18 - w) : at.px + 18)}px, ${Math.round(Math.max(4, Math.min(at.py - h / 2, at.h - h - 4)))}px)`;
}

const endOf = (s) => s.start_min + s.step_min * (s.values.length - 1);

// View ------------------------------------------------------------------

function wholeOf(list) {
  const from = (countsIn(list[0]) === methodIn() ? S.method.integration.from_min : null) ?? -Infinity; let top = 1e-9;
  for (const r of list) { const s = r.signal, odd = result(r)?.strays; for (let i = Math.max(0, Math.round((from - s.start_min) / s.step_min)); i < s.values.length; i++) if (s.values[i] - r.floor > top && !odd?.includes(i)) top = s.values[i] - r.floor; }
  return { x0: Math.min(...list.map((r) => r.signal.start_min)), x1: Math.max(...list.map((r) => endOf(r.signal))), y0: -top * 0.04, y1: top * 1.08 };
}
function fullView() {
  if (S.mode !== 'One') return wholeOf(compared());
  const s = now().signal;
  return { x0: s.start_min, x1: endOf(s), ...heightFor(s, s.start_min, endOf(s), result()) };
}
/** The lowest and highest level to show for a stretch of time. What is not integrated only counts when nothing else is there, and a stray point never does. */
export function heightFor(s, x0, x1, res) {
  const I = countsIn() === methodIn() ? S.method.integration : {}; let lo = Infinity, hi = -Infinity;
  const look = (a, b) => { for (let i = Math.max(0, Math.round((a - s.start_min) / s.step_min)); i < s.values.length && s.start_min + i * s.step_min <= b; i++) { if (res?.strays?.includes(i)) continue; if (s.values[i] < lo) lo = s.values[i]; if (s.values[i] > hi) hi = s.values[i]; } };
  look(Math.max(x0, I.from_min ?? -Infinity), Math.min(x1, I.to_min ?? Infinity));
  if (!(hi > lo)) look(x0, x1);
  if (!(hi > lo)) { lo = Number.isFinite(lo) ? lo : 0; hi = lo + 1; }
  // A flat trace should look flat, not like magnified noise.
  const room = Math.max(hi - lo, (res?.noise ?? 0) * 60);
  return { y0: lo - room * 0.05, y1: lo + room * 1.12 };
}
let viewIn = null, whole = null;
export const home = () => { S.view = S.runs.length ? fullView() : null; viewIn = countsIn(); whole = S.view && [S.view.x0, S.view.x1]; };
export function zoomed() { if (!S.view) return false; const a = fullView(), v = S.view, off = (p, q, w) => Math.abs(p - q) > w * 1e-6; return off(a.x0, v.x0, a.x1 - a.x0) || off(a.x1, v.x1, a.x1 - a.x0) || (S.mode === 'One' && (off(a.y0, v.y0, a.y1 - a.y0) || off(a.y1, v.y1, a.y1 - a.y0))); }
export function zoomTo(p) {
  const w = (p.width_half_min ?? 0.1) * 9, low = Math.min(...p.baseline);
  S.view = { x0: p.retention_min - w / 2, x1: p.retention_min + w / 2, y0: low - p.height * 0.08, y1: low + p.height * 1.16 };
}
/** Another run. The whole of it when the last one was shown whole, or when it is over before the stretch being looked at. Otherwise the same stretch of time, at its own height. */
export const refit = () => {
  if (viewIn !== countsIn()) return home();
  if (S.mode !== 'One' || !S.view) return;
  const { x0, x1 } = S.view, s = now().signal;
  if ((x0 === whole?.[0] && x1 === whole[1]) || x0 >= endOf(s) || x1 <= s.start_min) home(); else S.view = { ...S.view, ...heightFor(s, x0, x1, result()) };
};

// Painting --------------------------------------------------------------

let geometry = null;
export let mapRow = null;
export function paint() {
  if (!S.runs.length) { const art = $('#art'); if (art) sketch(art); return; }
  const chart = $('#chart'), map = $('#map'), mini = $('#mini');
  if (chart) { const { ctx, w, h } = fitCanvas(chart); geometry = S.mode === 'One' ? drawRun(ctx, w, h, single()) : drawMany(ctx, w, h, many()); }
  if (map) mapRow = drawMap(map, { rows: S.runs.map((r) => ({ id: r.id, signal: r.signal, floor: r.floor, other: countsIn(r) !== countsIn() ? countsIn(r) : null, top: Math.max(0, ...(result(r)?.peaks ?? []).map((p) => p.height)) })), view: S.view, right: S.mode === 'Stacked' ? besideStack(map.clientWidth) : undefined, current: now().id, marks: (countsIn() === methodIn() ? S.method.compounds : []).map((c, i) => ({ t: c.retention_min, colour: colourAt(i) })) }).row;
  const c = mini ? compoundAt(result(), S.peak) : -1;
  if (c >= 0) { const { ctx, w, h } = fitCanvas(mini); drawCurve(ctx, w, h / 0.76, { curve: S.out.curves[c], colour: colourAt(c), names: curveNames(S.out.curves[c]), unknowns: unknownsFor(c, now().id).filter((u) => u.on) }); }
  for (const box of all('canvas[data-curve]')) { const i = +box.dataset.curve, { ctx, w, h } = fitCanvas(box); box.spots = drawCurve(ctx, w, h, { curve: S.out.curves[i], colour: colourAt(i), names: curveNames(S.out.curves[i]), unknowns: unknownsFor(i) }); }
}
/** What a calibration plot counts across and up. */
export function curveNames(curve) {
  const K = S.method.calibration, r = S.runs.find((x) => x.id === curve.points[0]?.run) ?? now(), word = K.height ? 'Height' : 'Area';
  return [`Amount${K.unit ? ` (${K.unit})` : ''}`, K.internal ? `${word}, divided by ${K.internal}` : `${word}${K.height ? heightHead(r) : areaHead(r)}`];
}
export const single = (forPaper = false, r = now(), view = S.view) => {
  const res = result(r), I = countsIn(r) === methodIn() ? S.method.integration : {}, live = !forPaper && r === now();
  return { signal: r.signal, view, peaks: res.peaks, selected: live ? S.peak : null, hover: live ? S.hover : null, draft: live ? S.draft : null, trial: live ? trialNow() : null, from: I.from_min, to: I.to_min, marks: r.run.marks, forPaper, theirs: S.theirs ? r.signal.vendor : null,
    colour: (k) => { const c = compoundAt(res, k); return c < 0 ? null : colourAt(c, forPaper); }, names: (k) => res.amounts[compoundAt(res, k)]?.compound };
};
const several = (list, view, more) => ({ list: list.map((r) => ({ id: r.id, signal: r.signal, floor: r.floor, name: nameOf(r) })), view, units: [...new Set(list.map((r) => r.signal.units).filter(Boolean))].join(', '), ...more });
const many = (forPaper = false) => several(compared(), S.view, { stacked: S.mode === 'Stacked', current: now().id, forPaper, near: forPaper ? null : nearest, hover: forPaper ? null : S.hover, draft: forPaper ? null : S.draft });
/** The whole of some runs, one above the other, for paper. */
export const stackOf = (list) => several(list, wholeOf(list), { stacked: true, forPaper: true });
/** Where the samples lie on a curve. A curve is read before the dilution is worked in, so that is taken out again. */
export const unknownsFor = (c, id) => S.runs.filter((r) => r.role === 'unknown' || r.role === 'check').map((r) => ({ x: result(r).amounts[c]?.amount / (r.dilution ?? 1), on: r.id === id })).filter((u) => u.x > 0);

// At most once per frame: 1 paints the charts, 2 brings the whole page up to date.
let queued = 0, nearest = null;
const later = (much) => { const was = queued; queued = Math.max(queued, much); if (!was) requestAnimationFrame(() => { const q = queued; queued = 0; if (q > 1) render(); else paint(); }); };
export const repaint = () => later(1);
/** Several runs are drawn, and one of them is pointed at in the list. */
export const pointAt = (id) => { if (S.mode !== 'One' && S.tab === 'Review' && nearest !== id) { nearest = id; repaint(); } };
const soon = () => later(2);

// Pointer ---------------------------------------------------------------

const NEAR = 13;
export function bindChart(canvas) {
  if (!canvas || canvas.bound) return;
  canvas.bound = true;
  let drag = null;
  const spot = (e) => { const b = canvas.getBoundingClientRect(); return { px: e.clientX - b.left, py: e.clientY - b.top }; };
  const inRun = (t) => { const s = now().signal; return Math.max(s.start_min, Math.min(endOf(s), t)); };
  const handle = ({ px, py }) => { const p = S.mode === 'One' && result()?.peaks[S.peak]; return p ? [['start_min', p.start_min, p.baseline[0]], ['end_min', p.end_min, p.baseline[1]]].find(([, t, v]) => Math.hypot(geometry.x(t) - px, geometry.y(v) - py) < NEAR)?.[0] : null; };
  const inside = (t, span) => { const list = result().peaks; let best = null; list.forEach((p, k) => { if (p.retention_min >= span.start_min && p.retention_min <= span.end_min && (best == null || Math.abs(p.retention_min - t) < Math.abs(list[best].retention_min - t))) best = k; }); return best; };

  canvas.addEventListener('pointerdown', (e) => {
    if (!geometry || e.button) return;
    const at = spot(e), t = geometry.t(at.px), edge = !S.tool && handle(at);
    canvas.setPointerCapture(e.pointerId); canvas.focus({ preventScroll: true });
    if (S.tool === 'Split') { S.tool = null; change('Split peak', `${now().run.file} at ${t.toFixed(3)} ${countsIn()}`, () => now().edits.push({ kind: 'split', at_min: t })); return; }
    if (S.tool === 'Draw') { drag = { kind: 'draw', a: inRun(t) }; S.draft = { a: drag.a, b: drag.a, line: true }; return; }
    if (edge) { const p = result().peaks[S.peak]; drag = { kind: 'edge', edge, span: { start_min: p.start_min, end_min: p.end_min }, before: snapshot(), apex: p.retention_min }; return; }
    drag = { kind: e.shiftKey ? 'pan' : 'zoom', ...at, t, v: geometry.v(at.py), view: { ...S.view } };
  });
  canvas.addEventListener('pointermove', (e) => {
    if (!geometry || !S.view) return;
    const at = spot(e), t = geometry.t(at.px);
    S.hover = t;
    if (!drag) canvas.style.cursor = !S.tool && handle(at) ? 'ew-resize' : 'crosshair';
    else if (drag.kind === 'pan') {
      const v = drag.view, d = ((drag.px - at.px) / geometry.iw) * (v.x1 - v.x0), u = ((at.py - drag.py) / geometry.ih) * (v.y1 - v.y0);
      S.view = { x0: v.x0 + d, x1: v.x1 + d, y0: v.y0 + u, y1: v.y1 + u }; soon();
    } else if (drag.kind === 'edge') {
      const span = drag.span, gap = now().signal.step_min * 5;
      span[drag.edge] = drag.edge === 'start_min' ? Math.min(inRun(t), span.end_min - gap) : Math.max(inRun(t), span.start_min + gap);
      restore(drag.before); now().edits.push({ kind: 'set', ...span }); drag.moved = true;
      compute(); S.peak = inside(drag.apex, span); soon();
    } else if (drag.kind === 'draw') S.draft = { a: drag.a, b: inRun(t), line: true };
    else if (Math.abs(at.px - drag.px) > 3) S.draft = { a: drag.t, b: t, ...(S.mode === 'One' && Math.abs(at.py - drag.py) > 40 ? { v0: drag.v, v1: geometry.v(at.py) } : {}) };
    // Over several runs, the trace under the pointer says whose it is.
    nearest = S.mode === 'One' || drag ? null : geometry.near(at.px, at.py);
    const r = S.runs.find((x) => x.id === nearest) ?? now(), s = r.signal, out = $('#read');
    if (out) out.textContent = t < s.start_min || t > endOf(s) ? '' : `${t.toFixed(3)} ${countsIn()}   ${fixed(valueAt(s, t), 3)} ${s.units}${S.mode === 'One' ? '' : `   ${nameOf(r)}`}`;
    showTip(!drag && !S.tool && e.pointerType !== 'touch' && S.mode === 'One' ? { t, ...at, w: canvas.clientWidth, h: canvas.clientHeight } : null);
    repaint();
  });
  canvas.addEventListener('pointerup', (e) => {
    const d = drag, at = spot(e), t = geometry?.t(at.px), draft = S.draft; drag = null; S.draft = null;
    if (!d || !geometry) return;
    if (d.kind === 'edge') {
      if (!d.moved) return;
      keep(d.before, 'Move baseline', `${now().run.file}, ${d.span.start_min.toFixed(3)} to ${d.span.end_min.toFixed(3)} ${countsIn()}`); render(); return;
    }
    if (d.kind === 'draw') {
      const [a, b] = [Math.min(d.a, inRun(t)), Math.max(d.a, inRun(t))]; S.tool = null;
      if (b - a < now().signal.step_min * 5) { render(); toast('Drag from the start of a peak to its end'); return; }
      change('Draw baseline', `${now().run.file}, ${a.toFixed(3)} to ${b.toFixed(3)} ${countsIn()}`, () => now().edits.push({ kind: 'set', start_min: a, end_min: b }));
      S.peak = inside((a + b) / 2, { start_min: a, end_min: b }); render(); return;
    }
    if (d.kind === 'zoom' && Math.abs(at.px - d.px) > 6) {
      const x0 = Math.min(d.t, t), x1 = Math.max(d.t, t);
      if (S.mode !== 'One') S.view = { ...S.view, x0, x1 };
      else S.view = { x0, x1, ...(draft?.v0 != null ? { y0: Math.min(draft.v0, draft.v1), y1: Math.max(draft.v0, draft.v1) } : heightFor(now().signal, x0, x1, result())) };
    } else if (d.kind === 'zoom' && S.mode === 'One') { const k = result().peaks.findIndex((p) => t >= p.start_min && t <= p.end_min); S.peak = k < 0 ? null : k; const c = compoundAt(result(), S.peak); if (c >= 0) S.last = c; } else if (d.kind === 'zoom') { const id = geometry.near(at.px, at.py); if (id != null) { pick(id); return; } }
    render();
  });
  canvas.addEventListener('pointercancel', () => { if (drag?.moved) { restore(drag.before); compute(); } drag = null; S.draft = null; render(); });
  canvas.addEventListener('pointerleave', () => { S.hover = nearest = null; const out = $('#read'); if (out) out.textContent = ''; showTip(null); repaint(); });
  canvas.addEventListener('dblclick', (e) => { const p = S.mode === 'One' && !zoomed() && result().peaks[S.peak], t = geometry.t(spot(e).px); if (p && t >= p.start_min && t <= p.end_min) zoomTo(p); else home(); render(); });
  canvas.addEventListener('wheel', (e) => {
    if (!geometry || !S.view) return;
    e.preventDefault();
    const { px, py } = spot(e), k = Math.exp(Math.max(-60, Math.min(60, e.deltaY || e.deltaX)) * 0.006), v = S.view;
    if (e.altKey) { const u = geometry.v(py); S.view = { ...v, y0: u - (u - v.y0) * k, y1: u + (v.y1 - u) * k }; } else { const t = geometry.t(px), x0 = t - (t - v.x0) * k, x1 = t + (v.x1 - t) * k; if (x1 - x0 > now().signal.step_min * 12) S.view = { ...v, x0, x1 }; }
    soon();
  }, { passive: false });
}

// Figures ---------------------------------------------------------------

const WIDE = 960, HIGH = 460;
const draw = (pen) => (S.tab === 'Review' && S.mode !== 'One' ? drawMany(pen, WIDE, HIGH, many(true)) : drawRun(pen, WIDE, HIGH, single(true)));
const figureName = () => (S.mode === 'One' ? nameOf(now()) : `${S.name}, ${S.mode.toLowerCase()}`);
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

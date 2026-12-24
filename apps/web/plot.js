// Drawing. Every chart uses the same few pen calls, so one function can paint the screen or write
// a vector file.
import { short } from './names.js';

// Neighbours in these lists stay apart for colour-blind readers, on white and on the dark card.
// Compounds always carry their name too, so a ninth may start the list again.
export const COLOURS = {
  light: ['#D1495B', '#0F82B8', '#B8397F', '#C2841A', '#0E9A93', '#B9591B', '#7A5BB4', '#2F9A62'],
  dark: ['#E4657A', '#2F96C9', '#D45C9C', '#C9912E', '#1FA79F', '#D9793A', '#9A7DDB', '#3FA872'],
};
export const colourAt = (i, forPaper) => COLOURS[!forPaper && document.documentElement.dataset.theme === 'dark' ? 'dark' : 'light'][i % 8];
export const ink = (name) => getComputedStyle(document.documentElement).getPropertyValue(`--${name}`).trim();

export function ticks(lo, hi, count) {
  const raw = (hi - lo) / Math.max(count, 1);
  if (!(raw > 0)) return [lo];
  const unit = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * unit).find((s) => s >= raw * 0.999);
  const out = [];
  for (let k = Math.ceil(lo / step - 1e-9); k * step <= hi + step * 1e-9; k++) out.push(k ? Number((k * step).toPrecision(12)) : 0);
  return out;
}

/** The numbers beside an axis, all with as many decimals as their step needs. */
export function axisText(list) {
  const step = list.length > 1 ? Math.abs(list[1] - list[0]) : Math.abs(list[0]) || 1;
  if (step < 1e-5 || step >= 1e7) return list.map((v) => (v ? v.toExponential(1) : '0'));
  let places = 0; while (places < 7 && Math.abs(Math.round(step * 10 ** places) / 10 ** places - step) > step * 1e-6) places++;
  return list.map((v) => v.toLocaleString('en-US', { minimumFractionDigits: places, maximumFractionDigits: places }));
}

export function fitCanvas(canvas) {
  const box = canvas.getBoundingClientRect(), ratio = window.devicePixelRatio || 1;
  const w = Math.max(1, Math.round(box.width * ratio)), h = Math.max(1, Math.round(box.height * ratio));
  if (canvas.width !== w || canvas.height !== h) Object.assign(canvas, { width: w, height: h });
  const ctx = canvas.getContext('2d');
  ctx.setTransform(ratio, 0, 0, ratio, 0, 0); ctx.clearRect(0, 0, box.width, box.height);
  return { ctx, w: box.width, h: box.height };
}

// The part of the canvas pen we use, written out as SVG.
let clips = 0;
export class SvgPen {
  constructor(w, h) { Object.assign(this, { w, h, out: [], d: '', fillStyle: '#000', strokeStyle: '#000', lineWidth: 1, globalAlpha: 1, font: '11px sans-serif', textAlign: 'left', textBaseline: 'alphabetic', dash: [], open: 0, stack: [] }); }
  beginPath() { this.d = ''; }
  moveTo(x, y) { this.d += `M${x.toFixed(2)} ${y.toFixed(2)}`; }
  lineTo(x, y) { this.d += `${this.d ? 'L' : 'M'}${x.toFixed(2)} ${y.toFixed(2)}`; }
  closePath() { this.d += 'Z'; }
  rect(x, y, w, h) { this.d += `M${x} ${y}h${w}v${h}h${-w}Z`; }
  arc(x, y, r) { this.d += `M${(x - r).toFixed(2)} ${y.toFixed(2)}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0`; }
  setLineDash(d) { this.dash = d; }
  esc(s) { return String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]); }
  stroke() { this.out.push(`<path d="${this.d}" fill="none" stroke="${this.strokeStyle}" stroke-width="${this.lineWidth}" stroke-opacity="${this.globalAlpha}" stroke-linejoin="round"${this.dash.length ? ` stroke-dasharray="${this.dash}"` : ''}/>`); }
  fill() { this.out.push(`<path d="${this.d}" fill="${this.fillStyle}" fill-opacity="${this.globalAlpha}"/>`); }
  fillRect(x, y, w, h) { this.out.push(`<rect x="${x.toFixed(2)}" y="${y.toFixed(2)}" width="${Math.max(0, w).toFixed(2)}" height="${Math.max(0, h).toFixed(2)}" fill="${this.fillStyle}" fill-opacity="${this.globalAlpha}"/>`); }
  // Letters get an outline in the background colour, so a line passing behind leaves them readable.
  strokeText(t, x, y) { this.letters(t, x, y, `fill="none" stroke="${this.strokeStyle}" stroke-width="${this.lineWidth}" stroke-linejoin="round"`); }
  fillText(t, x, y) { this.letters(t, x, y, `fill="${this.fillStyle}" fill-opacity="${this.globalAlpha}"`); }
  letters(t, x, y, paint) {
    const [, weight, px] = this.font.match(/(?:(\d{3}) )?([\d.]+)px/) || [];
    const base = { middle: 'central', top: 'hanging' }[this.textBaseline] || 'auto';
    this.out.push(`<text x="${x.toFixed(2)}" y="${y.toFixed(2)}" ${paint} font-family="Helvetica, Arial, sans-serif" font-size="${px}" font-weight="${weight || 400}" text-anchor="${{ center: 'middle', right: 'end' }[this.textAlign] || 'start'}" dominant-baseline="${base}">${this.esc(t)}</text>`);
  }
  measureText(t) { return { width: String(t).length * 6.1 }; }
  save() { this.stack.push(this.open); }
  restore() { const n = this.stack.pop() ?? 0; while (this.open > n) { this.out.push('</g>'); this.open--; } }
  // Several drawings can share a page, so each clip gets a number of its own.
  clip() { clips++; this.open++; this.out.push(`<clipPath id="clip${clips}"><path d="${this.d}"/></clipPath><g clip-path="url(#clip${clips})">`); }
  toString() { return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${this.w} ${this.h}" width="${this.w}" height="${this.h}"><rect width="100%" height="100%" fill="#fff"/>${this.out.join('')}</svg>`; }
}

export const FONT = '-apple-system, "Segoe UI", system-ui, sans-serif';
const PAD = { l: 58, r: 14, t: 30, b: 34 };
/** Room for run names beside stacked traces. A narrow chart has none to spare, so there they stand on the traces. */
export const besideStack = (w) => (w < 620 ? PAD.r : 150);
export function frame(w, h, view, pad = PAD) {
  const iw = w - pad.l - pad.r, ih = h - pad.t - pad.b;
  return {
    pad, w, h, iw, ih,
    x: (t) => pad.l + ((t - view.x0) / (view.x1 - view.x0)) * iw,
    y: (v) => pad.t + ih - ((v - view.y0) / (view.y1 - view.y0)) * ih,
    t: (px) => view.x0 + ((px - pad.l) / iw) * (view.x1 - view.x0),
    v: (py) => view.y0 + ((pad.t + ih - py) / ih) * (view.y1 - view.y0),
  };
}
export const valueAt = (s, t) => { const x = Math.max(0, Math.min(s.values.length - 1, (t - s.start_min) / s.step_min)), i = Math.min(Math.floor(x), s.values.length - 2); return s.values[i] + (s.values[i + 1] - s.values[i]) * (x - i); };

// Keeps the lowest and highest point in each pixel column, so spikes never vanish.
function tracePath(ctx, f, s, a, b, high = f.y) {
  const n = s.values.length;
  const i0 = Math.max(0, Math.floor((a - s.start_min) / s.step_min)), i1 = Math.min(n - 1, Math.ceil((b - s.start_min) / s.step_min));
  const per = Math.max(1, Math.floor((i1 - i0) / (f.iw * 1.5)));
  let first = true;
  const go = (i) => { const x = f.x(s.start_min + i * s.step_min), y = high(s.values[i]); if (first) ctx.moveTo(x, y); else ctx.lineTo(x, y); first = false; };
  for (let i = i0; i <= i1; i += per) {
    if (per === 1) { go(i); continue; }
    let lo = i, hi = i;
    for (let j = i; j < Math.min(i + per, i1 + 1); j++) { if (s.values[j] < s.values[lo]) lo = j; if (s.values[j] > s.values[hi]) hi = j; }
    go(Math.min(lo, hi)); if (lo !== hi) go(Math.max(lo, hi));
  }
}

/** The largest round height that fits into so many pixels: 1, 2 or 5 and noughts. */
export function roundHeight(perUnit, room) {
  const most = room / perUnit, unit = 10 ** Math.floor(Math.log10(most));
  return Number(([5, 2, 1].find((m) => m * unit <= most * (1 + 1e-9)) * unit).toPrecision(12));
}
/** Traces that were moved up have no heights to read off an axis. A bar of a round height says how tall they are. */
function scaleBar(ctx, f, c, perUnit, room, units) {
  if (!(perUnit > 0) || !Number.isFinite(perUnit)) return;
  const tall = roundHeight(perUnit, room), high = tall * perUnit, x = f.pad.l - 10.5, y1 = f.pad.t + f.ih, y0 = y1 - high;
  ctx.strokeStyle = c.ink; ctx.lineWidth = 1.5; ctx.beginPath(); ctx.moveTo(x - 3, y0); ctx.lineTo(x + 3, y0); ctx.moveTo(x, y0); ctx.lineTo(x, y1); ctx.moveTo(x - 3, y1); ctx.lineTo(x + 3, y1); ctx.stroke();
  ctx.fillStyle = c.ink; ctx.font = `11px ${FONT}`; ctx.textAlign = 'right'; ctx.textBaseline = 'middle';
  const text = tall < 1e-4 || tall >= 1e6 ? tall.toExponential(0) : tall.toLocaleString('en-US', { maximumFractionDigits: 6 }), mid = (y0 + y1) / 2;
  ctx.fillText(text, x - 7, units ? mid - 7 : mid); if (units) ctx.fillText(units, x - 7, mid + 7);
}

/** `loose` leaves out the heights: no numbers and no lines across. */
function axes(ctx, f, view, c, units, along, loose = false) {
  ctx.font = `11px ${FONT}`; ctx.lineWidth = 1;
  const yt = loose ? [] : ticks(view.y0, view.y1, f.ih / 48), xt = ticks(view.x0, view.x1, f.iw / 78), base = f.pad.t + f.ih;
  ctx.textAlign = 'right'; ctx.textBaseline = 'middle';
  const texts = axisText(yt);
  yt.forEach((v, i) => {
    const y = Math.round(f.y(v)) + 0.5;
    ctx.strokeStyle = c.grid; ctx.beginPath(); ctx.moveTo(f.pad.l, y); ctx.lineTo(f.pad.l + f.iw, y); ctx.stroke();
    ctx.fillStyle = c.soft; ctx.fillText(texts[i], f.pad.l - 8, y);
  });
  ctx.textAlign = 'center'; ctx.textBaseline = 'top';
  ctx.strokeStyle = c.axis; ctx.beginPath(); ctx.moveTo(f.pad.l, base + 0.5); ctx.lineTo(f.pad.l + f.iw, base + 0.5);
  for (const v of xt) { const x = Math.round(f.x(v)) + 0.5; ctx.moveTo(x, base); ctx.lineTo(x, base + 4); }
  ctx.stroke();
  ctx.fillStyle = c.soft; axisText(xt).forEach((t, i) => ctx.fillText(t, f.x(xt[i]), base + 8));
  ctx.textAlign = 'left'; if (!loose) ctx.fillText(units, 10, 10);
  ctx.textAlign = 'right'; ctx.fillText(along ?? 'minutes', f.pad.l + f.iw, base + 20);
}

export function colours(forPaper) {
  if (forPaper) return { ink: '#14181B', soft: '#4F5A60', axis: '#8A959B', grid: '#ECEFF0', plain: '#8C979D', card: '#FFFFFF', focus: '#1D4ED8', wash: '#F4F6F6', bad: '#B42318' };
  return Object.fromEntries(['ink', 'soft', 'axis', 'grid', 'plain', 'card', 'focus', 'wash', 'bad'].map((k) => [k, ink(k)]));
}

/** Where a peak's baseline runs, as time and level. Straight, or following a bend. */
export const under = (p) => p.baseline_curve ?? [[p.start_min, p.baseline[0]], [p.end_min, p.baseline[1]]];
const levelAt = (line, t) => { let k = 1; while (k < line.length - 1 && line[k][0] < t) k++; const [a, b] = [line[k - 1], line[k]]; return a[1] + ((b[1] - a[1]) * (t - a[0])) / (b[0] - a[0] || 1); };

export function drawRun(ctx, w, h, o) {
  const { signal, view, peaks, names, colour, selected, from, to, hover, forPaper, draft, theirs, trial } = o;
  const c = colours(forPaper), f = frame(w, h, view);
  axes(ctx, f, view, c, signal.units, signal.axis);
  ctx.save(); ctx.beginPath(); ctx.rect(f.pad.l, f.pad.t, f.iw, f.ih); ctx.clip();
  const shade = (a, b, text) => {
    if (a == null || b == null || Math.min(b, view.x1) <= Math.max(a, view.x0)) return;
    const x = f.x(Math.max(a, view.x0)), wide = f.x(Math.min(b, view.x1)) - x;
    ctx.fillStyle = c.wash; ctx.globalAlpha = 1; ctx.fillRect(x, f.pad.t, wide, f.ih);
    if (wide > 84) { ctx.fillStyle = c.soft; ctx.font = `11px ${FONT}`; ctx.textAlign = 'left'; ctx.textBaseline = 'top'; ctx.fillText(text, x + 8, f.pad.t + 20); }
  };
  if (from != null) shade(view.x0, from, 'Not integrated');
  if (to != null) shade(to, view.x1, 'Not integrated');
  for (const g of signal.gaps ?? []) shade(g[0], g[1], 'No points here');
  const line = (points) => { ctx.beginPath(); points.forEach(([t, v], i) => (i ? ctx.lineTo(f.x(t), f.y(v)) : ctx.moveTo(f.x(t), f.y(v)))); };
  peaks.forEach((p, k) => {
    if (p.end_min < view.x0 || p.start_min > view.x1) return;
    const on = k === selected, col = colour(k) || c.plain, base = under(p);
    // A fitted peak is drawn as its own curve, so overlapping ones show where they share the trace.
    let shape = p.outline;
    if (!shape) {
      const i0 = Math.max(0, Math.round((p.start_min - signal.start_min) / signal.step_min)), i1 = Math.min(signal.values.length - 1, Math.round((p.end_min - signal.start_min) / signal.step_min));
      shape = []; for (let i = i0; i <= i1; i++) shape.push([signal.start_min + i * signal.step_min, signal.values[i]]);
      shape = [base[0], ...shape, ...[...base].reverse()];
    }
    line(shape); ctx.closePath(); ctx.fillStyle = col; ctx.globalAlpha = (on ? 0.5 : colour(k) ? 0.3 : 0.18) + (!forPaper && hover >= p.start_min && hover <= p.end_min && hover != null ? 0.16 : 0); ctx.fill(); ctx.globalAlpha = 1;
    ctx.strokeStyle = col; ctx.lineWidth = on ? 2 : 1.2;
    line(p.outline ?? base); ctx.stroke();
    if (p.outline) return;
    // A drop line stands wherever a peak was cut from its neighbour.
    ctx.lineWidth = 1;
    for (const [side, t] of [[p.kind[0], p.start_min], [p.kind[1], p.end_min]]) if (side === 'V') { line([[t, levelAt(base, t)], [t, valueAt(signal, t)]]); ctx.stroke(); }
  });
  if (theirs) { ctx.setLineDash([5, 4]); ctx.strokeStyle = c.focus; ctx.lineWidth = 1.6; for (const p of theirs) if (p.baseline) { line(p.baseline); ctx.stroke(); } ctx.setLineDash([]); }
  ctx.beginPath(); tracePath(ctx, f, signal, view.x0, view.x1); ctx.strokeStyle = c.ink; ctx.lineWidth = 1.35; ctx.stroke();
  if (trial) {
    // Another way to measure the selected peak, in place of the one in use.
    ctx.strokeStyle = c.focus; ctx.lineWidth = 2;
    line(trial.outline ?? trial.baseline); ctx.stroke();
    if (!trial.outline) for (const t of trial.cuts ?? []) { line([[t, levelAt(trial.baseline, t)], [t, valueAt(signal, t)]]); ctx.stroke(); }
  }
  events(ctx, f, c, view, o.marks);
  if (draft) {
    const [a, b] = [Math.min(draft.a, draft.b), Math.max(draft.a, draft.b)], tall = draft.v0 != null;
    ctx.fillStyle = c.focus; ctx.globalAlpha = 0.12; ctx.fillRect(f.x(a), tall ? f.y(Math.max(draft.v0, draft.v1)) : f.pad.t, f.x(b) - f.x(a), tall ? Math.abs(f.y(draft.v0) - f.y(draft.v1)) : f.ih); ctx.globalAlpha = 1;
    if (draft.line) { line([[draft.a, valueAt(signal, draft.a)], [draft.b, valueAt(signal, draft.b)]]); ctx.strokeStyle = c.focus; ctx.lineWidth = 2; ctx.stroke(); }
  }
  const s = peaks[selected];
  if (s && !forPaper) {
    // Where a second peak seems to hide in the side of this one.
    for (const t of s.shoulders ?? []) { const x = f.x(t), y = f.y(valueAt(signal, t)); ctx.beginPath(); ctx.moveTo(x, y - 6); ctx.lineTo(x + 4.5, y - 14); ctx.lineTo(x - 4.5, y - 14); ctx.closePath(); ctx.fillStyle = c.bad; ctx.fill(); }
    for (const [t, v] of [[s.start_min, s.baseline[0]], [s.end_min, s.baseline[1]]]) { ctx.beginPath(); ctx.arc(f.x(t), f.y(v), 5.5, 0, Math.PI * 2); ctx.fillStyle = c.card; ctx.fill(); ctx.strokeStyle = c.focus; ctx.lineWidth = 2; ctx.stroke(); }
  }
  ctx.restore();
  // Names sit above their peaks. The selected one, then named ones, then the tallest claim space first.
  const taken = [];
  ctx.textAlign = 'center'; ctx.textBaseline = 'alphabetic';
  // How much of a label would lie on a taller neighbour's side, from 0 to 1.
  const covered = (mid, half, y) => { let n = 0; for (let k = -4; k <= 4; k++) { const t = f.t(mid + (k / 4) * (half - 4)); if (t >= view.x0 && t <= view.x1 && f.y(valueAt(signal, t)) < y + 2) n++; } return n / 9; };
  const order = peaks.map((p, k) => k).sort((a, b) => (b === selected) - (a === selected) || !!names(b) - !!names(a) || peaks[b].height - peaks[a].height);
  for (const k of order) {
    const p = peaks[k], x = f.x(p.retention_min), named = !!names(k), text = names(k) || p.retention_min.toFixed(2);
    if (x < f.pad.l || x > f.pad.l + f.iw) continue;
    ctx.font = `${named ? 600 : 400} 11px ${FONT}`;
    const half = ctx.measureText(text).width / 2 + 5, top = Math.max(f.pad.t - 6, Math.min(f.y(valueAt(signal, p.retention_min)) - 8, f.pad.t + f.ih - 8));
    // A name that finds no room straight above its peak goes beside it or higher up, but not to where another peak is nearer. A time is left out: the table has it.
    let best = null; const astray = (mid) => peaks.some((q, j) => j !== k && Math.abs(f.x(q.retention_min) - mid) < Math.abs(x - mid));
    for (const up of named ? [0, 13, 26, 39, 52] : [0]) for (const side of named ? [0, 1, -1] : [0]) {
      const mid = Math.min(Math.max(x + side * (half - 9), f.pad.l + half), f.pad.l + f.iw - half), y = top - up;
      if (y < 10 || taken.some((q) => Math.abs(q.x - mid) < q.half + half && Math.abs(q.y - y) < 13)) continue;
      const lost = astray(mid), cost = covered(mid, half, y) * 10 + up / 13 + (side ? 0.6 : 0) + (lost ? 8 : 0);
      if (!best || cost < best.cost) best = { cost, x: mid, y, half, lost };
    }
    if (!best || (!named && k !== selected && best.cost > 4)) continue;
    // With no better place a thin line leads from the name to its own peak.
    if (named && best.lost) { ctx.strokeStyle = c.axis; ctx.lineWidth = 1; ctx.beginPath(); ctx.moveTo(x, f.y(valueAt(signal, p.retention_min)) - 2); ctx.lineTo(Math.min(Math.max(x, best.x - half + 5), best.x + half - 5), best.y + 3); ctx.stroke(); }
    taken.push(best); ctx.strokeStyle = c.card; ctx.lineWidth = 3; ctx.lineJoin = 'round'; ctx.strokeText(text, best.x, best.y);
    ctx.fillStyle = named ? c.ink : c.soft; ctx.fillText(text, best.x, best.y);
  }
  cross(ctx, f, c, view, hover);
  return f;
}
/** What the instrument did along the way: a line where the sample went in, and a tick for every fraction with its name where there is room. */
function events(ctx, f, c, view, marks) {
  const seen = (marks ?? []).filter((m) => m.at >= view.x0 && m.at <= view.x1), base = f.pad.t + f.ih, x = (m) => Math.round(f.x(m.at)) + 0.5;
  ctx.font = `10px ${FONT}`; ctx.textAlign = 'left'; ctx.textBaseline = 'alphabetic'; ctx.lineWidth = 1;
  const put = (text, at, y) => {
    if (at + ctx.measureText(text).width > f.pad.l + f.iw) return false;
    ctx.strokeStyle = c.card; ctx.lineWidth = 3; ctx.strokeText(text, at, y); ctx.fillStyle = c.soft; ctx.fillText(text, at, y); ctx.lineWidth = 1; return true;
  };
  for (const m of seen.filter((e) => e.kind === 'injection')) {
    ctx.strokeStyle = c.axis; ctx.setLineDash([2, 3]); ctx.beginPath(); ctx.moveTo(x(m), f.pad.t); ctx.lineTo(x(m), base); ctx.stroke(); ctx.setLineDash([]);
    if (!put('Injection', x(m) + 4, f.pad.t + 9)) put('Injection', x(m) - 4 - ctx.measureText('Injection').width, f.pad.t + 9);
  }
  const cuts = seen.filter((e) => e.kind !== 'injection'); let free = -Infinity;
  ctx.strokeStyle = c.axis; ctx.beginPath(); for (const m of cuts) { ctx.moveTo(x(m), base); ctx.lineTo(x(m), base - 4); } ctx.stroke();
  for (const m of cuts) if (x(m) >= free && put(m.text, x(m), base - 6)) free = x(m) + ctx.measureText(m.text).width + 8;
}
function cross(ctx, f, c, view, hover) {
  if (hover == null || hover < view.x0 || hover > view.x1) return;
  const x = f.x(hover); ctx.strokeStyle = c.axis; ctx.lineWidth = 1; ctx.setLineDash([3, 3]);
  ctx.beginPath(); ctx.moveTo(x, f.pad.t); ctx.lineTo(x, f.pad.t + f.ih); ctx.stroke(); ctx.setLineDash([]);
}

export function drawMany(ctx, w, h, o) {
  const { list, view, stacked, current, forPaper, hover, draft } = o, n = list.length, room = besideStack(w), onTop = stacked && room < 100;
  // The run being looked at is in ink and the others stand back in grey. Colours belong to compounds.
  const few = n <= 8, c = colours(forPaper), f = frame(w, h, view, { ...PAD, r: stacked ? room : PAD.r });
  const alone = !list.some((r) => r.id === current), near = o.near === current ? null : o.near;
  const tint = (r) => (r.id === near ? c.focus : alone || r.id === current ? c.ink : c.plain), rank = (r) => (r.id === current ? 2 : r.id === near ? 1 : 0);
  axes(ctx, f, view, c, o.units, list[0]?.signal.axis, stacked);
  // In a stack every run stands on its own line and all have one scale. The more runs, the more they overlap.
  const share = Math.max(0.34, 1 / Math.max(1, n)), perUnit = (f.ih / (view.y1 - view.y0)) * (stacked ? share : 1), apart = stacked && n > 1 ? (f.ih * (1 - share)) / (n - 1) : 0;
  const line = (i) => f.pad.t + f.ih - 3 - apart * (n - 1 - i), y = (r, i) => (stacked ? (v) => line(i) - (v - r.floor) * perUnit : (v) => f.y(v - r.floor));
  ctx.save(); ctx.beginPath(); ctx.rect(f.pad.l, 4, f.iw, f.pad.t + f.ih - 4); ctx.clip();
  list.map((r, i) => ({ r, i })).sort((a, b) => rank(a.r) - rank(b.r)).forEach(({ r, i }) => {
    const on = rank(r) > 0;
    ctx.beginPath(); tracePath(ctx, f, r.signal, view.x0, view.x1, y(r, i));
    ctx.strokeStyle = tint(r); ctx.globalAlpha = few || on || stacked ? 1 : 0.7; ctx.lineWidth = on ? 1.8 : 1.2; ctx.stroke(); ctx.globalAlpha = 1;
  });
  if (draft) { ctx.fillStyle = c.focus; ctx.globalAlpha = 0.12; ctx.fillRect(f.x(Math.min(draft.a, draft.b)), f.pad.t, Math.abs(f.x(draft.b) - f.x(draft.a)), f.ih); ctx.globalAlpha = 1; }
  ctx.restore();
  if (stacked) scaleBar(ctx, f, c, perUnit, Math.min(110, Math.max(24, f.ih * share * 0.9)), o.units);
  ctx.font = `11px ${FONT}`; ctx.textBaseline = 'middle'; ctx.textAlign = 'left';
  const cut = (t, k) => (t.length > k ? `${t.slice(0, k - 1)}…` : t);
  if (stacked) {
    const every = Math.max(1, Math.ceil(13 / (apart || 13)));
    list.forEach((r, i) => {
      if (i % every && r.id !== current && r.id !== near) return;
      const on = r.id === current, at = onTop ? line(i) - 7 : line(i), x = onTop ? f.pad.l + 4 : f.pad.l + f.iw + 8; ctx.font = `${on ? 600 : 400} 11px ${FONT}`;
      const text = cut(r.name, few ? 19 : 21); if (onTop) { ctx.strokeStyle = c.card; ctx.lineWidth = 3; ctx.lineJoin = 'round'; ctx.strokeText(text, x, at); }
      ctx.fillStyle = on ? c.ink : r.id === near ? c.focus : c.soft; ctx.fillText(text, x, at);
    });
  } else if (few) {
    // The names stand where they hide the least of the traces, on the right if that is as good as elsewhere.
    ctx.font = `600 11px ${FONT}`; const wide = Math.max(...list.map((q) => ctx.measureText(cut(q.name, 34)).width)) + 14, floor = f.pad.t + 12 + n * 17 - 8;
    const hidden = (x0) => { let k = 0; for (let px = x0 - 8; px <= x0 + wide + 8; px += 2) if (list.some((r, i) => y(r, i)(valueAt(r.signal, f.t(px))) < floor)) k++; return k; };
    let left = f.pad.l + f.iw - 16 - wide, least = hidden(left);
    for (let px = left - 4; least && px >= f.pad.l + 8; px -= 4) { const k = hidden(px); if (k < least) { least = k; left = px; } }
    list.forEach((r, i) => {
      const at = f.pad.t + 12 + i * 17, text = cut(r.name, 34), x = left + 14; ctx.font = `${r.id === current ? 600 : 400} 11px ${FONT}`;
      ctx.fillStyle = tint(r); ctx.fillRect(x - 14, at - 1.5, 10, 3); ctx.strokeStyle = c.card; ctx.lineWidth = 3; ctx.lineJoin = 'round'; ctx.strokeText(text, x, at); ctx.fillStyle = r.id === current ? c.ink : r.id === near ? c.focus : c.soft; ctx.fillText(text, x, at);
    });
  }
  cross(ctx, f, c, view, hover);
  // The run whose trace passes closest to a point on the screen.
  f.near = (px, py) => {
    let best = null, least = 24;
    list.forEach((r, i) => { const d = Math.abs(y(r, i)(valueAt(r.signal, f.t(px))) - py); if (d < least) { least = d; best = r.id; } });
    return best;
  };
  return f;
}

// One row per injection, darker where more came off the column.
export function drawMap(canvas, o) {
  const { ctx, w, h } = fitCanvas(canvas), { rows, view, current, marks } = o, c = colours();
  const x0 = PAD.l, iw = w - PAD.l - (o.right ?? PAD.r), top = 14, rh = (h - top) / Math.max(1, rows.length), tall = rh > 3 ? rh - 1 : rh;
  const rgb = c.ink.match(/\w\w/g).map((v) => parseInt(v, 16)), cols = Math.max(1, Math.floor(iw));
  const img = new ImageData(cols, rows.length), peak = Math.max(1e-9, ...rows.map((r) => r.top));
  rows.forEach((r, j) => {
    const s = r.signal;
    if (r.other) return;
    for (let k = 0; k < cols; k++) {
      const a = Math.floor((view.x0 + (k / cols) * (view.x1 - view.x0) - s.start_min) / s.step_min);
      const b = Math.max(a + 1, Math.floor((view.x0 + ((k + 1) / cols) * (view.x1 - view.x0) - s.start_min) / s.step_min));
      let m = -Infinity;
      for (let i = Math.max(0, a); i < Math.min(b, s.values.length); i++) if (s.values[i] > m) m = s.values[i];
      img.data.set([...rgb, 255 * Math.min(1, Math.sqrt(Math.max(0, Math.min(1, (m - r.floor) / peak))) * 1.15)], (j * cols + k) * 4);
    }
  });
  const small = new OffscreenCanvas(cols, rows.length); small.getContext('2d').putImageData(img, 0, 0);
  ctx.imageSmoothingEnabled = false;
  rows.forEach((r, j) => {
    const on = r.id === current;
    ctx.fillStyle = on ? c.wash : c.card; ctx.fillRect(x0, top + j * rh, iw, tall);
    ctx.drawImage(small, 0, j, cols, 1, x0, top + j * rh, iw, tall);
    if (r.other && rh > 9) { ctx.fillStyle = c.soft; ctx.font = `10px ${FONT}`; ctx.textAlign = 'left'; ctx.textBaseline = 'middle'; ctx.fillText(`counted in ${r.other}`, x0 + 6, top + (j + 0.5) * rh); }
    if (on) { ctx.fillStyle = c.focus; ctx.fillRect(x0 - 6, top + j * rh, 3, Math.max(3, tall)); }
    if (rh > 9) { ctx.fillStyle = on ? c.focus : c.soft; ctx.font = `${on ? 600 : 400} 10px ${FONT}`; ctx.textAlign = 'right'; ctx.textBaseline = 'middle'; ctx.fillText(String(j + 1), x0 - 12, top + (j + 0.5) * rh); }
  });
  for (const m of marks) {
    const x = x0 + ((m.t - view.x0) / (view.x1 - view.x0)) * iw;
    if (x < x0 || x > x0 + iw) continue;
    ctx.fillStyle = m.colour; ctx.beginPath(); ctx.moveTo(x - 4.5, 3); ctx.lineTo(x + 4.5, 3); ctx.lineTo(x, 11); ctx.closePath(); ctx.fill();
  }
  return { row: (y) => Math.min(rows.length - 1, Math.max(0, Math.floor((y - top) / rh))) };
}

export function drawCurve(ctx, w, h, o) {
  const { curve, colour, unknowns, forPaper, names = [] } = o, c = colours(forPaper), pts = curve.points;
  if (!pts.length) return null;
  const fit = curve.fit, split = h * (names[0] ? 0.76 : 0.72), out = (p) => p.skipped || p.zero;
  const xm = Math.max(...pts.map((p) => p.amount), ...unknowns.map((u) => u.x)) * 1.07 || 1;
  const at = (x) => (fit ? fit.coefficients[0] + fit.coefficients[1] * x + fit.coefficients[2] * x * x : 0);
  const ym = Math.max(...pts.map((p) => p.response), at(xm)) * 1.05 || 1;
  const pad = { l: 58, r: 12, t: names[1] ? 24 : 12, b: names[0] ? 36 : 20 }, f = frame(w, split, { x0: 0, x1: xm, y0: 0, y1: ym }, pad);
  ctx.font = `10.5px ${FONT}`; ctx.lineWidth = 1;
  const yt = ticks(0, ym, 4), xt = ticks(0, xm, Math.max(3, Math.min(5, f.iw / 60)));
  ctx.textAlign = 'right'; ctx.textBaseline = 'middle';
  axisText(yt).forEach((t, i) => { const y = f.y(yt[i]); ctx.strokeStyle = c.grid; ctx.beginPath(); ctx.moveTo(pad.l, y); ctx.lineTo(pad.l + f.iw, y); ctx.stroke(); ctx.fillStyle = c.soft; ctx.fillText(t, pad.l - 7, y); });
  ctx.textAlign = 'center'; ctx.textBaseline = 'top'; ctx.fillStyle = c.soft;
  axisText(xt).forEach((t, i) => ctx.fillText(t, Math.min(f.x(xt[i]), w - 4 - ctx.measureText(t).width / 2), pad.t + f.ih + 5));
  // What the axes count, in words: across at the end of its axis, up above it.
  if (names[0]) { ctx.textAlign = 'right'; ctx.fillText(names[0], pad.l + f.iw, pad.t + f.ih + 20); }
  if (names[1]) { ctx.textAlign = 'left'; ctx.fillText(names[1], 4, 4); }
  if (fit) {
    ctx.beginPath(); for (let i = 0; i <= 60; i++) { const x = (xm * i) / 60; if (i) ctx.lineTo(f.x(x), f.y(at(x))); else ctx.moveTo(f.x(x), f.y(at(x))); }
    ctx.strokeStyle = colour; ctx.lineWidth = 2; ctx.stroke();
    for (const u of unknowns) {
      const x = f.x(u.x), y = f.y(at(u.x));
      if (u.on) { ctx.setLineDash([3, 3]); ctx.strokeStyle = c.focus; ctx.lineWidth = 1.2; ctx.beginPath(); ctx.moveTo(x, pad.t + f.ih); ctx.lineTo(x, y); ctx.lineTo(pad.l, y); ctx.stroke(); ctx.setLineDash([]); }
      ctx.beginPath(); ctx.arc(x, y, u.on ? 4.5 : 3, 0, Math.PI * 2); ctx.fillStyle = u.on ? c.focus : c.card; ctx.fill(); ctx.strokeStyle = u.on ? c.focus : c.soft; ctx.lineWidth = 1.3; ctx.stroke();
    }
  }
  const spots = pts.map((p) => {
    const x = f.x(p.amount), y = f.y(p.response);
    ctx.beginPath(); ctx.arc(x, y, 4.5, 0, Math.PI * 2); ctx.fillStyle = out(p) ? c.card : colour; ctx.fill(); ctx.strokeStyle = colour; ctx.lineWidth = 1.5; ctx.stroke();
    return { x, y, p };
  });
  if (fit) {
    const top = split + 14, hh = h - top - 8, mid = top + hh / 2, big = Math.max(5, ...pts.filter((p) => !out(p)).map((p) => Math.abs(p.error_percent ?? 0))) * 1.1;
    ctx.strokeStyle = c.axis; ctx.lineWidth = 1; ctx.beginPath(); ctx.moveTo(pad.l, mid); ctx.lineTo(pad.l + f.iw, mid); ctx.stroke();
    ctx.fillStyle = c.soft; ctx.textAlign = 'right'; ctx.textBaseline = 'middle'; ctx.fillText(`±${short(big, 2)}%`, pad.l - 7, mid);
    for (const p of pts) if (p.error_percent != null) { const y = mid - (Math.max(-big, Math.min(big, p.error_percent)) / big) * (hh / 2); ctx.beginPath(); ctx.moveTo(f.x(p.amount), mid); ctx.lineTo(f.x(p.amount), y); ctx.strokeStyle = colour; ctx.globalAlpha = out(p) ? 0.3 : 1; ctx.lineWidth = 3; ctx.stroke(); ctx.globalAlpha = 1; }
  }
  return spots;
}

// Drawing. Every chart uses the same few pen calls, so one function can paint the screen or write
// a vector file.
import { blood, bloodDraws } from './blood.js';

// Neighbours in these lists stay apart for colour-blind readers, on white and on the dark card.
// Compounds always carry their name too, so a ninth may start the list again.
export const COLOURS = {
  light: ['#D1495B', '#0F82B8', '#B8397F', '#C2841A', '#0E9A93', '#B9591B', '#7A5BB4', '#2F9A62'],
  dark: ['#E4657A', '#2F96C9', '#D45C9C', '#C9912E', '#1FA79F', '#D9793A', '#9A7DDB', '#3FA872'],
};
export const colourAt = (i, forPaper) => COLOURS[!forPaper && document.documentElement.dataset.theme === 'dark' ? 'dark' : 'light'][i % 8];
export const ink = (name) => getComputedStyle(document.documentElement).getPropertyValue(`--${name}`).trim();

/** Round numbers for an axis, and the numbers beside it, all with as many decimals as their step needs. */
export const ticks = (lo, hi, count) => blood('ticks', lo, hi, count), axisText = (list) => blood('axisText', list);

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
  // Blood keeps the widths of this pen apart from those of a canvas.
  get penKind() { return 'svg'; }
  save() { this.stack.push(this.open); }
  restore() { const n = this.stack.pop() ?? 0; while (this.open > n) { this.out.push('</g>'); this.open--; } }
  // Several drawings can share a page, so each clip gets a number of its own.
  clip() { clips++; this.open++; this.out.push(`<clipPath id="clip${clips}"><path d="${this.d}"/></clipPath><g clip-path="url(#clip${clips})">`); }
  toString() { return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${this.w} ${this.h}" width="${this.w}" height="${this.h}"><rect width="100%" height="100%" fill="#fff"/>${this.out.join('')}</svg>`; }
}

export const FONT = '-apple-system, "Segoe UI", system-ui, sans-serif';
export function colours(forPaper) {
  if (forPaper) return { ink: '#14181B', soft: '#4F5A60', axis: '#8A959B', grid: '#ECEFF0', plain: '#8C979D', card: '#FFFFFF', focus: '#1D4ED8', wash: '#F4F6F6', bad: '#B42318' };
  return Object.fromEntries(['ink', 'soft', 'axis', 'grid', 'plain', 'card', 'focus', 'wash', 'bad'].map((k) => [k, ink(k)]));
}

/** What Blood holds already: `signal` says where one is in the engine, `peaks` where a list stands in its answer, and nothing for others, which are sent. chart.js knows. */
export const HELD = { signal: () => null, peaks: () => null };
export const signalSent = (s) => HELD.signal(s) ?? [s.units, s.axis, s.start_min, s.step_min, s.values, s.gaps];
export const viewSent = (v) => [v.x0, v.x1, v.y0, v.y1];
const runsSent = (list) => list.map((r) => [signalSent(r.signal), r.floor, r.name]), placeIn = (list, id) => { const k = id == null ? -1 : list.findIndex((r) => r.id === id); return k < 0 ? null : k; };

export const valueAt = (s, t) => blood('valueAt', signalSent(s), t);

/** One run with its peaks. Blood draws it, and the two below (apps/page/plot_first.blood). What they give back says where the pointer finds things: the place of the picture and what is in view. */
export function drawRun(ctx, w, h, o) {
  const each = (f) => o.peaks.map((_, k) => f(k));
  const placed = bloodDraws(ctx, 'run', w, h, signalSent(o.signal), HELD.peaks(o.peaks) ?? o.peaks, viewSent(o.view), [o.selected, o.from, o.to, o.hover], o.forPaper, each(o.colour), each(o.names), o.draft, o.theirs, o.trial, o.marks, Object.values(colours(o.forPaper)));
  return { frame: placed, view: o.view };
}
/** Many runs, over each other or stacked. `near` says which one passes closest to a point. */
export function drawMany(ctx, w, h, o) {
  const asked = [w, h, viewSent(o.view), runsSent(o.list), o.stacked];
  const placed = bloodDraws(ctx, 'runs', ...asked, placeIn(o.list, o.current), o.near === o.current ? null : placeIn(o.list, o.near), o.hover, o.draft, Object.values(colours(o.forPaper)));
  return { frame: placed, view: o.view, near: (px, py) => o.list[blood('plotNear', ...asked, px, py)]?.id ?? null };
}
/** One row per injection, darker where more came off the column. `beside` is how wide the chart above is where names stand beside its stack. */
export function drawMap(canvas, o) {
  const { ctx, w, h } = fitCanvas(canvas), { rows } = o;
  const high = bloodDraws(ctx, 'map', w, h, rows.map((r) => [signalSent(r.signal), r.floor, r.other, r.top]), viewSent(o.view), placeIn(rows, o.current), o.marks.map((m) => [m.t, m.colour]), o.beside, Object.values(colours()));
  return { row: (y) => Math.min(rows.length - 1, Math.max(0, Math.floor((y - 14) / high))) };
}

/** One calibration: its points, the line, where the samples fall, and how far each standard lies from the line. Blood draws it (apps/page/curve.blood); here its points get back what they stand for, for the pointer. */
export const drawCurve = (ctx, w, h, o) => bloodDraws(ctx, 'curve', w, h, { curve: o.curve, colour: o.colour, unknowns: o.unknowns, names: o.names ?? [], inks: colours(o.forPaper) })?.map(([x, y], i) => ({ x, y, p: o.curve.points[i] })) ?? null;

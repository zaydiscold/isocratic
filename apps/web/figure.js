// A figure for a journal: true size in millimetres, letters in points, and nothing that a drawing
// program would have to undo. Everything is laid out in points, 72 to the inch.
import { button, el, morph, overlay, segments, select, toast } from './view.js';
import { SvgPen, axisText, colourAt, valueAt } from './plot.js';
import { readNumber, plain } from './names.js';
import { S, compared, compoundAt, countsIn, nameOf, now, result, saveText } from './work.js';

const POINT = 72 / 25.4, LETTERS = 'Helvetica, Arial, sans-serif';
const DASHES = [[], [5, 2], [1.2, 1.6], [6, 1.8, 1.2, 1.8], [9, 2.5], [3, 1.5], [6, 1.6, 1.2, 1.6, 1.2, 1.6], [1.2, 3.2]];
const GREYS = ['#000000', '#000000', '#000000', '#000000', '#6B6B6B', '#6B6B6B', '#6B6B6B', '#6B6B6B'];
const SMALLEST = 20, LARGEST = 400;

// Drawing ---------------------------------------------------------------

/** The vector pen, with letters measured as they will be set and no hints that Illustrator ignores. */
class FigurePen extends SvgPen {
  constructor(w, h) { super(w, h); this.ruler = document.createElement('canvas').getContext('2d'); }
  measureText(t) { this.ruler.font = this.font; return this.ruler.measureText(t); }
  letters(t, x, y, paint) {
    const [, weight, size] = this.font.match(/(?:(\d{3}) )?([\d.]+)px/) || [];
    this.out.push(`<text x="${x.toFixed(2)}" y="${y.toFixed(2)}"${this.turned ? ` transform="rotate(-90 ${x.toFixed(2)} ${y.toFixed(2)})"` : ''} ${paint} font-family="${LETTERS}" font-size="${size}"${weight ? ` font-weight="${weight}"` : ''} text-anchor="${{ center: 'middle', right: 'end' }[this.textAlign] || 'start'}">${this.esc(t)}</text>`);
  }
}
/** Writes on the canvas or the vector pen. Letters always stand on their baseline, which every program agrees on. */
function write(pen, text, x, y, { size, align = 'left', bold = false, turned = false }) {
  pen.font = `${bold ? '700 ' : ''}${size}px ${LETTERS}`; pen.textAlign = align; pen.textBaseline = 'alphabetic';
  if (pen instanceof FigurePen) { pen.turned = turned; pen.fillText(text, x, y); pen.turned = false; return; }
  pen.save(); pen.translate(x, y); if (turned) pen.rotate(-Math.PI / 2); pen.fillText(text, 0, 0); pen.restore();
}
const wideOf = (pen, text, size, bold) => { pen.font = `${bold ? '700 ' : ''}${size}px ${LETTERS}`; return pen.measureText(text).width; };

/** The trace between two times. Two points for every 600th of an inch, so no spike is lost and the file stays small. */
function pointsOf(s, x0, x1, wide) {
  const at = (i) => s.start_min + i * s.step_min, last = s.values.length - 1, a = Math.max(x0, at(0)), b = Math.min(x1, at(last)), out = [];
  if (!(b > a)) return out;
  const i0 = Math.ceil((a - s.start_min) / s.step_min - 1e-9), i1 = Math.min(last, Math.floor((b - s.start_min) / s.step_min + 1e-9)), per = Math.max(1, Math.floor((i1 - i0) / (wide * 8)));
  out.push([a, valueAt(s, a)]);
  for (let i = i0; i <= i1; i += per) {
    let lo = i, hi = i; for (let j = i; j < Math.min(i + per, i1 + 1); j++) { if (s.values[j] < s.values[lo]) lo = j; if (s.values[j] > s.values[hi]) hi = j; }
    out.push([at(Math.min(lo, hi)), s.values[Math.min(lo, hi)]]); if (lo !== hi) out.push([at(Math.max(lo, hi)), s.values[Math.max(lo, hi)]]);
  }
  out.push([b, valueAt(s, b)]);
  return out;
}
/** What the runs go along. */
const alongName = (r) => (countsIn(r) === 'min' ? 'Time (min)' : `Volume (${countsIn(r)})`);
/** What the axis measures. Only a unit that says so makes it absorbance. */
export const axisName = (units) => (/^m?AU$/i.test(units) ? `Absorbance (${units})` : units ? `Signal (${units})` : 'Signal');

/** The peaks that get a label, with what it says. Numbers run from left to right. */
export function labelled(o) {
  const r = o.runs[0]; if (!r || o.which === 'none') return [];
  const res = result(r), name = (k) => res.amounts[compoundAt(res, k)]?.compound;
  const some = res.peaks.map((p, k) => ({ p, k, name: name(k) })).filter((x) => x.p.retention_min >= o.x0 && x.p.retention_min <= o.x1 && (o.which === 'all' || (o.which === 'named' ? x.name : o.picked.has(x.k))));
  return some.map((x, i) => ({ ...x, text: o.how === 'number' ? String(i + 1) : o.how === 'time' ? x.p.retention_min.toFixed(2) : x.name ?? x.p.retention_min.toFixed(2) }));
}

/** Draws the whole figure. `o` holds sizes in points. Gives back what did not fit. */
export function drawFigure(pen, w, h, o) {
  const F = o.font, line = o.line, thin = o.thin, tick = F * 0.45, one = o.runs.length === 1, black = '#000000', said = { left: 0 };
  const stacked = o.layout === 'stacked' && !one, colour = (i) => (o.black ? GREYS[i % 8] : one ? black : colourAt(i, true));
  const floorOf = (r) => (one ? 0 : r.floor), inside = o.runs.map((r) => pointsOf(r.signal, o.x0, o.x1, w)).map((p, i) => p.map(([t, v]) => [t, v - floorOf(o.runs[i])]));
  // The heights in view.
  let lo = Infinity, hi = -Infinity, tall = 0;
  inside.forEach((p) => { let a = Infinity, b = -Infinity; for (const [, v] of p) { if (v < a) a = v; if (v > b) b = v; } if (b > a) tall = Math.max(tall, b - Math.max(a, Math.min(0, b))); if (a < lo) lo = a; if (b > hi) hi = b; });
  if (!(hi > lo)) { lo = Number.isFinite(lo) ? lo : 0; hi = lo + 1; }
  tall = tall || hi - lo;
  const step = one ? 0 : tall * (o.apart / 100), lift = (i) => step * (o.runs.length - 1 - i), shifted = step > 0;
  // A trace moved up has no true height any more, so a bar stands in for the axis.
  const units = o.runs[0]?.signal.units ?? '', labels = labelled(o);
  const legend = !stacked && !one;
  // Space above for the key, then for the labels.
  const keys = []; let rows = 0;
  if (legend) { let x = 0, room = w - F * 2; o.runs.forEach((r, i) => { const text = cutTo(pen, nameOf(r), F, w * 0.6), wide = wideOf(pen, text, F) + F * 3.6; if (x && x + wide > room) { x = 0; rows++; } keys.push({ x, row: rows, text, i }); x += wide; }); rows++; }
  const top = F * 0.6 + rows * F * 1.35, foot = F * 3.3, y0 = h - foot, room = y0 - top;
  // Times a little below zero are only the detector starting.
  const place = (head) => {
    const low = Math.min(...inside.map((p, i) => p.reduce((m, q) => Math.min(m, q[1]), Infinity) + lift(i)).filter(Number.isFinite), hi), high = Math.max(...inside.map((p, i) => p.reduce((m, q) => Math.max(m, q[1]), -Infinity) + lift(i)).filter(Number.isFinite), lo), pad = (high - low) * 0.02 || 1;
    const v0 = low - pad, v1 = high + pad, tallness = Math.max(F, room - head);
    return { v0, v1, y: (v) => y0 - ((v - v0) / (v1 - v0)) * tallness, value: (py) => v0 + ((y0 - py) / tallness) * (v1 - v0) };
  };
  // Just enough space above for the label that reaches highest, and never more than half of it all.
  const spare = (need) => { const s0 = place(0); return Math.min(room / 2, Math.max(F * 0.3, ...labels.map((l) => { const part = (apex(l) - s0.v0) / (s0.v1 - s0.v0); return part > 0 ? room - (room - need(l) - F * 0.6) / part : 0; }))); };
  const first = o.runs[0], up = lift(0), apex = (l) => valueAt(first.signal, l.p.retention_min) - floorOf(first) + up;
  let head = spare(() => F), s = place(head), left = 0, yt = [], texts = [];
  const settle = () => {
    s = place(head); yt = shifted ? [] : evenTicks(s.v0, s.value(top), Math.max(2, room / (F * 4.2))).filter((v) => s.y(v) >= top - 0.01); texts = axisText(yt);
    left = shifted ? F * 2.4 : F * 1.9 + tick + F * 0.35 + Math.max(0, ...texts.map((t) => wideOf(pen, t, F)));
  };
  settle();
  const right = () => w - Math.max(F * 0.7, 2), X = (t) => left + ((t - o.x0) / (o.x1 - o.x0)) * (right() - left);
  // Labels lie flat where all of them fit, and stand upright where they do not.
  const over = (x, half) => { let m = -Infinity; inside.forEach((p, i) => { for (const [t, v] of p) { const px = X(t); if (px < x - half) continue; if (px > x + half) break; if (v + lift(i) > m) m = v + lift(i); } }); return m; };
  const bold = o.how === 'number';
  const lay = (turned) => {
    const list = labels.map((l) => { const wide = wideOf(pen, l.text, F, bold), half = (turned ? F * 0.95 : wide + F * 0.5) / 2; return { ...l, wide, half, at: X(l.p.retention_min), x: 0 }; });
    let shown = list;
    // The smallest peaks go without when there is no room for all.
    while (shown.reduce((n, l) => n + 2 * l.half, 0) > right() - left && shown.length) { const least = shown.reduce((a, b) => (a.p.height < b.p.height ? a : b)); shown = shown.filter((l) => l !== least); }
    said.left = list.length - shown.length;
    let edge = left + F * 0.15; for (const l of shown) { l.x = Math.max(l.at, edge + l.half); edge = l.x + l.half; }
    edge = right(); for (const l of [...shown].reverse()) { l.x = Math.min(l.x, edge - l.half); edge = l.x - l.half; }
    for (const l of shown) l.y = s.y(Math.max(apex(l), over(l.x, l.half))) - F * 0.45;
    return shown;
  };
  let turned = false, put = lay(false);
  if (labels.length && (said.left || put.some((l) => Math.abs(l.x - l.at) > F * 0.8 || s.y(apex(l)) - l.y > F * 1.6))) {
    turned = o.how !== 'number';
    if (turned) { head = spare((l) => wideOf(pen, l.text, F, bold)); settle(); }
    put = lay(turned);
  }
  pen.lineJoin = 'round';
  const path = (p, dy) => { pen.beginPath(); p.forEach(([t, v], i) => (i ? pen.lineTo(X(t), s.y(v + dy)) : pen.moveTo(X(t), s.y(v + dy)))); };
  if (o.shade) o.runs.forEach((r, i) => {
    if (legend && i) return;
    const res = result(r), dy = lift(i) - floorOf(r), wanted = i ? null : new Set(labels.map((l) => l.k));
    res.peaks.forEach((p, k) => {
      const a = Math.max(p.start_min, o.x0), b = Math.min(p.end_min, o.x1), c = compoundAt(res, k);
      if (!(b > a) || (o.which !== 'none' && wanted && !wanted.has(k)) || (i && c < 0)) return;
      const base = p.baseline_curve ?? [[p.start_min, p.baseline[0]], [p.end_min, p.baseline[1]]], level = (t) => { let j = 1; while (j < base.length - 1 && base[j][0] < t) j++; const [q, z] = [base[j - 1], base[j]]; return q[1] + ((z[1] - q[1]) * (t - q[0])) / (z[0] - q[0] || 1); };
      const shape = p.outline ? p.outline.filter(([t]) => t >= a && t <= b) : [...pointsOf(r.signal, a, b, w), ...[b, ...base.map((q) => q[0]).filter((t) => t > a && t < b).reverse(), a].map((t) => [t, level(t)])];
      if (shape.length < 3) return;
      path(shape, dy); pen.closePath(); pen.fillStyle = o.black || c < 0 ? '#D9DCDE' : colourAt(c, true); pen.globalAlpha = o.black || c < 0 ? 1 : 0.35; pen.fill(); pen.globalAlpha = 1;
    });
  });
  // The last run first, so the one with the labels lies on top.
  for (let i = o.runs.length - 1; i >= 0; i--) { if (!inside[i].length) continue; path(inside[i], lift(i)); pen.strokeStyle = colour(i); pen.lineWidth = line; pen.setLineDash(o.black && legend ? DASHES[i % 8].map((d) => d * Math.max(0.6, line)) : []); pen.stroke(); }
  pen.setLineDash([]);
  // Axes: two plain lines with ticks outside, as journals print them.
  pen.strokeStyle = black; pen.fillStyle = black; pen.lineWidth = thin; pen.beginPath();
  pen.moveTo(left, shifted ? y0 : top); pen.lineTo(left, y0); pen.lineTo(right(), y0);
  if (shifted) { pen.beginPath(); pen.moveTo(left, y0); pen.lineTo(right(), y0); }
  const xt = evenTicks(o.x0, o.x1, Math.max(2, (right() - left) / (F * 5)));
  for (const t of xt) { pen.moveTo(X(t), y0); pen.lineTo(X(t), y0 + tick); }
  for (const v of yt) { pen.moveTo(left - tick, s.y(v)); pen.lineTo(left, s.y(v)); }
  pen.stroke();
  axisText(xt).forEach((t, i) => write(pen, t, Math.min(X(xt[i]), w - wideOf(pen, t, F) / 2 - 0.5), y0 + tick + F * 1.05, { size: F, align: 'center' }));
  texts.forEach((t, i) => write(pen, t, left - tick - F * 0.35, s.y(yt[i]) + F * 0.36, { size: F, align: 'right' }));
  write(pen, alongName(first), (left + right()) / 2, h - F * 0.55, { size: F, align: 'center' });
  if (!shifted) write(pen, axisName(units), F * 1.05, (top + y0) / 2, { size: F, align: 'center', turned: true });
  else {
    // A bar of a round height, about a quarter of the tallest peak.
    const goal = tall * 0.4, unit = 10 ** Math.floor(Math.log10(goal)), bar = [5, 2, 1].map((m) => m * unit).find((v) => v <= goal) ?? unit, bx = left - F * 0.7, mid = (top + y0) / 2, half = (s.y(0) - s.y(bar)) / 2;
    pen.lineWidth = Math.max(thin, 0.75) * 1.3; pen.beginPath(); pen.moveTo(bx, mid - half); pen.lineTo(bx, mid + half); pen.stroke();
    write(pen, `${plain(bar)}${units ? ` ${units}` : ''}`, bx - F * 0.45, mid, { size: F, align: 'center', turned: true });
  }
  for (const l of put) {
    pen.fillStyle = black;
    // A thin line leads back where the label had to move.
    if (Math.abs(l.x - l.at) > F * 0.55) { pen.strokeStyle = black; pen.lineWidth = Math.min(thin, 0.35); pen.beginPath(); pen.moveTo(l.at, s.y(apex(l)) - F * 0.12); pen.lineTo(l.x, l.y + F * 0.12); pen.stroke(); }
    if (turned) write(pen, l.text, l.x + F * 0.34, l.y - F * 0.1, { size: F, turned: true }); else write(pen, l.text, l.x, l.y - F * 0.05, { size: F, align: 'center', bold });
  }
  if (stacked) {
    // Names stand on their own trace, on the side where it leaves more room.
    const names = o.runs.map((r) => cutTo(pen, nameOf(r), F, (right() - left) * 0.42)), side = (atRight) => o.runs.map((r, i) => { const wide = wideOf(pen, names[i], F), a = atRight ? right() - wide : left + F * 0.4, p = inside[i].filter(([t]) => X(t) >= a && X(t) <= a + wide); return Math.max(p.reduce((m, q) => Math.max(m, q[1]), -Infinity), ...(i ? [] : put.filter((l) => l.x + l.half > a && l.x - l.half < a + wide).map((l) => s.value(l.y - (turned ? l.wide : F) - F * 0.2) - up))); });
    const [l, r] = [side(false), side(true)], atRight = Math.max(...r) <= Math.max(...l), use = atRight ? r : l;
    names.forEach((t, i) => { if (!inside[i].length) return; pen.fillStyle = colour(i); write(pen, t, atRight ? right() : left + F * 0.4, s.y((Number.isFinite(use[i]) ? use[i] : 0) + lift(i)) - F * 0.4, { size: F, align: atRight ? 'right' : 'left' }); });
  }
  for (const k of keys) {
    const x = left + k.x, y = F * 0.6 + k.row * F * 1.35 + F * 0.75;
    pen.beginPath(); pen.moveTo(x, y - F * 0.32); pen.lineTo(x + F * 2.4, y - F * 0.32); pen.strokeStyle = colour(k.i); pen.lineWidth = Math.max(line, 0.75); pen.setLineDash(o.black ? DASHES[k.i % 8].map((d) => d * Math.max(0.6, line)) : []); pen.stroke(); pen.setLineDash([]);
    pen.fillStyle = black; write(pen, k.text, x + F * 2.8, y, { size: F });
  }
  return said;
}
function cutTo(pen, text, size, room) { let t = text; while (t.length > 2 && wideOf(pen, t, size) > room) t = `${t.replace(/…$/, '').slice(0, -1)}…`; return t; }

/** Round steps of 1, 2 or 5, about as many as asked for. */
function evenTicks(lo, hi, count) {
  const raw = (hi - lo) / Math.max(1, count), unit = 10 ** Math.floor(Math.log10(raw)), step = [1, 2, 5, 10].map((m) => m * unit).reduce((a, b) => (Math.abs(Math.log(b / raw)) < Math.abs(Math.log(a / raw)) ? b : a)), out = [];
  for (let k = Math.ceil(lo / step - 1e-9); k * step <= hi + step * 1e-9; k++) out.push(k ? Number((k * step).toPrecision(12)) : 0);
  return out;
}

// Files -----------------------------------------------------------------

export function figureSvg(o) {
  const w = o.wide * POINT, h = o.high * POINT, pen = new FigurePen(w, h), said = drawFigure(pen, w, h, o);
  // The size in millimetres, and a drawing in points, so 8 point letters are 8 points in any program.
  return { said, text: `<svg xmlns="http://www.w3.org/2000/svg" width="${plain(o.wide)}mm" height="${plain(o.high)}mm" viewBox="0 0 ${w.toFixed(3)} ${h.toFixed(3)}"><rect width="100%" height="100%" fill="#fff"/>${pen.out.join('')}</svg>` };
}
let crcs;
function crc(bytes) {
  crcs ??= Uint32Array.from({ length: 256 }, (_, n) => { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; return c; });
  let c = 0xffffffff; for (const b of bytes) c = crcs[(c ^ b) & 255] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0;
}
/** Writes the size on paper into a PNG, right behind its first block. Without it, programs guess 72 or 96 dots an inch. */
export function withDots(png, dpi) {
  const block = new Uint8Array(21), v = new DataView(block.buffer), per = Math.round(dpi / 0.0254);
  v.setUint32(0, 9); block.set([112, 72, 89, 115], 4); v.setUint32(8, per); v.setUint32(12, per); block[16] = 1; v.setUint32(17, crc(block.subarray(4, 17)));
  const out = new Uint8Array(png.length + 21); out.set(png.subarray(0, 33)); out.set(block, 33); out.set(png.subarray(33), 54); return out;
}
async function figurePng(o, dpi) {
  const k = dpi / 72, box = Object.assign(document.createElement('canvas'), { width: Math.round((o.wide / 25.4) * dpi), height: Math.round((o.high / 25.4) * dpi) }), pen = box.getContext('2d');
  pen.fillStyle = '#fff'; pen.fillRect(0, 0, box.width, box.height); pen.scale(k, k); drawFigure(pen, o.wide * POINT, o.high * POINT, o);
  const blob = await new Promise((done) => box.toBlob(done, 'image/png'));
  if (!blob) throw new Error('This window cannot draw a picture that large. Choose 300 dots per inch, or save the SVG');
  return withDots(new Uint8Array(await blob.arrayBuffer()), dpi);
}

// The dialog --------------------------------------------------------------

const USUAL = { wide: 85, high: null, font: 8, line: 0.75, thin: 0.5, layout: 'stacked', apart: null, which: 'named', how: 'name', black: true, shade: true, dpi: 600 };
export function figure() {
  if (document.querySelector('.veil') || !S.runs.length) return;
  let last = {}; try { last = JSON.parse(localStorage.getItem('isocratic-figure') ?? '{}'); } catch { /* the usual ones will do */ }
  const set = { ...USUAL }; for (const k of Object.keys(USUAL)) if (typeof last[k] === typeof USUAL[k] && last[k] != null) set[k] = last[k];
  const start = S.mode === 'One' ? [now()] : compared(), v = S.view;
  const it = { runs: new Set((start.length > 8 ? start.slice(0, 8) : start).map((r) => r.id)), x0: v.x0, x1: v.x1, picked: new Set(S.peak == null ? [] : [S.peak]) };
  if (!S.method.compounds.length && set.which === 'named') { set.which = 'all'; if (set.how === 'name') set.how = 'time'; }
  if (set.which === 'picked') set.which = 'named';
  // Minutes and millilitres have no axis in common.
  const alike = S.runs.filter((r) => countsIn(r) === countsIn(start[0])), chosen = () => alike.filter((r) => it.runs.has(r.id)), counted = countsIn(start[0]), countedLong = counted === 'min' ? 'minutes' : counted;
  // A run at a time is wider than tall. Each further one in a stack adds a little.
  const usualHigh = () => { const n = chosen().length; return Math.round(Math.min(230, set.wide * (set.wide > 120 ? 0.42 : 0.68) + (set.layout === 'stacked' ? Math.max(0, n - 1) * (set.wide > 120 ? 12 : 9) : 0))); };
  // Far enough apart that no trace crosses the one above it.
  const usualApart = () => {
    const runs = chosen(); if (set.layout !== 'stacked' || runs.length < 2) return 0;
    const N = 600, rows = runs.map((r) => { const s = r.signal, end = s.start_min + s.step_min * (s.values.length - 1); return Array.from({ length: N }, (_, i) => { const a = it.x0 + ((it.x1 - it.x0) * i) / N, b = a + (it.x1 - it.x0) / N; let m = -Infinity; if (a >= s.start_min && b <= end) for (let j = Math.floor((a - s.start_min) / s.step_min); j <= Math.ceil((b - s.start_min) / s.step_min); j++) m = Math.max(m, s.values[j] ?? -Infinity); return Number.isFinite(m) ? m - r.floor : 0; }); });
    const tall = Math.max(1e-9, ...rows.flat()), need = Math.max(...rows.slice(1).map((low, i) => Math.max(...low.map((v, k) => v - rows[i][k]))));
    return Math.round(Math.max(45, Math.min(115, (100 * need) / tall + 8)));
  };
  const current = () => { const runs = chosen(); return { ...set, runs, picked: it.picked, x0: it.x0, x1: it.x1, high: set.high ?? usualHigh(), apart: set.apart ?? usualApart() }; };
  const number = (text, value, lo, hi, put, more = {}) => el('label', { className: 'pair' }, el('span', {}, text), el('input', { value: value == null ? '' : plain(value), 'aria-label': more.long ?? text, placeholder: more.hint ?? '', inputMode: 'decimal', autocomplete: 'off', onchange: (e) => {
    const t = e.target.value.trim(), n = t === '' && more.hint ? null : readNumber(t);
    if (n == null ? !(t === '' && more.hint) : !(n >= lo && n <= hi)) toast(`${more.long ?? text} goes from ${plain(lo)} to ${plain(hi)}`); else put(n);
    draw();
  } }), more.unit && el('small', {}, more.unit));
  const tickBox = (text, on, put, more = {}) => el('label', { className: 'tick' }, el('input', { type: 'checkbox', checked: on, onchange: (e) => { put(e.target.checked); draw(); }, ...more }), text);
  const group = (title, ...kids) => el('fieldset', {}, el('legend', {}, title), kids);
  const put = (k) => (n) => { set[k] = n; draw(); }, keep = (k) => (n) => { set[k] = n; };
  const ends = () => { const list = chosen(); return [Math.min(...list.map((r) => r.signal.start_min)), Math.max(...list.map((r) => r.signal.start_min + r.signal.step_min * (r.signal.values.length - 1)))]; };

  const controls = () => {
    const runs = chosen(), [a, b] = ends(), many = runs.length > 1, res = result(runs[0]), size = [85, 174].includes(set.wide) ? set.wide : 0;
    return el('div', { className: 'controls' },
      group('Size', segments('Width', [[85, '1 column', '85 mm'], [174, '2 columns', '174 mm'], [0, 'Other']], custom ? 0 : size, (n) => { custom = !n; if (n) set.wide = n; draw(); }),
        el('div', { className: 'pairs' }, number('Wide', set.wide, SMALLEST, LARGEST, (n) => { set.wide = n; }, { unit: 'mm', long: 'Width in millimetres' }), number('High', set.high, SMALLEST, LARGEST, keep('high'), { unit: 'mm', hint: String(usualHigh()), long: 'Height in millimetres' }))),
      group('Runs', el('div', { className: 'pickruns' }, alike.map((r) => tickBox(nameOf(r), it.runs.has(r.id), (on) => { if (on) it.runs.add(r.id); else if (it.runs.size > 1) it.runs.delete(r.id); else toast('A figure needs at least one run'); it.picked.clear(); }))),
        many && segments('Layout', [['stacked', 'Stacked'], ['overlaid', 'Overlaid']], set.layout, (n) => { set.layout = n; set.apart = null; draw(); }),
        many && number('Apart', set.apart, 0, 300, keep('apart'), { unit: '% of the tallest', hint: String(usualApart()), long: 'Distance between runs in percent of the tallest peak' })),
      group(alongName(start[0]), el('div', { className: 'pairs' }, number('From', +it.x0.toFixed(3), -1e4, it.x1 - 1e-3, (n) => { it.x0 = n; }, { long: `From, in ${countedLong}` }), number('To', +it.x1.toFixed(3), it.x0 + 1e-3, 1e5, (n) => { it.x1 = n; }, { long: `To, in ${countedLong}` })),
        (Math.abs(it.x0 - a) > 1e-3 || Math.abs(it.x1 - b) > 1e-3) && el('button', { type: 'button', className: 'link', onclick: () => { [it.x0, it.x1] = ends(); draw(); } }, 'Whole run')),
      group(many ? `Peak labels, on ${nameOf(runs[0])}` : 'Peak labels', el('div', { className: 'pairs' }, select('Which peaks', [['named', 'Named peaks'], ['all', 'Every peak'], ['picked', 'Pick them'], ['none', 'None']], set.which, put('which')), set.which !== 'none' && select('Label with', [['name', 'Name'], ['time', 'Time'], ['number', 'Number']], set.how, put('how'))),
        set.which === 'picked' && el('div', { className: 'pickruns' }, res.peaks.map((p, k) => tickBox(`${p.retention_min.toFixed(2)} ${counted}${res.amounts[compoundAt(res, k)] ? `, ${res.amounts[compoundAt(res, k)].compound}` : ''}`, it.picked.has(k), (on) => { if (on) it.picked.add(k); else it.picked.delete(k); })))),
      group('Look', el('div', { className: 'pairs' }, number('Letters', set.font, 4, 24, keep('font'), { unit: 'pt', long: 'Letters in points' }), number('Trace', set.line, 0.1, 5, keep('line'), { unit: 'pt', long: 'Trace in points' }), number('Axes', set.thin, 0.1, 5, keep('thin'), { unit: 'pt', long: 'Axes in points' })),
        tickBox('Safe in black and white', set.black, keep('black')), tickBox('Shade the peaks', set.shade, keep('shade'))));
  };
  let custom = ![85, 174].includes(set.wide), svg = '';
  const preview = () => {
    const o = current(), made = figureSvg(o), names = labelled(o); svg = made.text;
    const sheet = el('div', { className: 'sheet', role: 'img', 'aria-label': `Preview of the figure, ${plain(o.wide)} by ${plain(o.high)} millimetres` }); sheet.innerHTML = svg;
    const shape = sheet.firstChild; shape.removeAttribute('width'); shape.removeAttribute('height'); shape.style.maxWidth = `min(100%, ${o.wide * 9}px)`; shape.style.aspectRatio = `${o.wide} / ${o.high}`;
    const key = o.how === 'number' && names.length ? names.map((l) => `${l.text}, ${l.name ?? `${l.p.retention_min.toFixed(2)} ${counted}`}`).join('; ') : '';
    const dashes = o.black && o.layout === 'overlaid' && o.runs.length > 4 && !(o.apart > 0), units = new Set(o.runs.map((r) => r.signal.units)).size > 1;
    return el('div', { className: 'view' }, sheet, el('p', { className: 'soft small' }, `${plain(o.wide)} by ${plain(o.high)} mm on paper.`, o.high !== set.high && ' Height follows the width until you set it.'),
      key && el('p', { className: 'small' }, el('b', {}, 'For the caption: '), `${key}.`),
      made.said.left > 0 && el('p', { className: 'note' }, `${made.said.left} ${made.said.left > 1 ? 'labels' : 'label'} found no room. Numbers take less, and so does a wider figure.`),
      dashes && el('p', { className: 'note' }, 'More than four runs on top of each other are hard to tell apart in black. Stack them, or use colour.'), units && el('p', { className: 'note' }, 'These runs have different units, so their heights cannot be compared.'),
      set.font < 6 && el('p', { className: 'note' }, 'Many journals ask for letters of at least 6 points.'));
  };
  const name = () => `${it.runs.size === 1 ? nameOf(chosen()[0]) : S.name}, figure`;
  const act = () => el('div', { className: 'row act' }, button('Save SVG', () => saveText(`${name()}.svg`, svg, 'image/svg+xml'), { className: 'btn solid', title: 'Lines and letters stay lines and letters, for Illustrator, Inkscape or Affinity' }),
    button('Save PNG', async () => { try { await saveText(`${name()}.png`, await figurePng(current(), set.dpi), 'image/png'); } catch (e) { toast(e.message); } }), select('Dots per inch', [[300, '300 dpi'], [600, '600 dpi']], set.dpi, put('dpi'), { className: 'auto' }), el('div', { className: 'grow' }), button('Close', () => close(), { className: 'btn quiet' }));
  const page = () => el('div', { className: 'box figure', role: 'dialog', 'aria-label': 'Figure for a journal' }, el('header', {}, el('h2', {}, 'Figure for a journal')), el('div', { className: 'parts' }, preview(), controls()), act());
  const box = page();
  const draw = () => { localStorage.setItem('isocratic-figure', JSON.stringify(set)); morph(box, page()); };
  const close = overlay(box);
  box.querySelector('.pickruns input:checked')?.closest('label').scrollIntoView({ block: 'nearest' });
}

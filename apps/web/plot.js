// Drawing. Every chart uses the same few pen calls, so one function can
// paint the screen or write a vector file.

export const PALETTE = ['#D1495B', '#2E86AB', '#E09F3E', '#4C9F70', '#7B5EA7', '#C06C2B', '#3AA6A0', '#A23B72', '#6B8E23', '#5C6B8A'];

export function ink(name) {
  return getComputedStyle(document.documentElement).getPropertyValue(`--${name}`).trim();
}

export function ticks(lo, hi, count) {
  const raw = (hi - lo) / Math.max(count, 1);
  if (!(raw > 0)) return [lo];
  const unit = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * unit).find((s) => s >= raw * 0.999);
  const out = [];
  for (let v = Math.ceil(lo / step - 1e-9) * step; v <= hi + step * 1e-9; v += step) out.push(Math.abs(v) < step * 1e-6 ? 0 : v);
  return out;
}

export function label(v, step) {
  const places = Math.max(0, Math.min(4, Math.ceil(-Math.log10(step || 1) + 0.001)));
  return v.toLocaleString('en-US', { minimumFractionDigits: 0, maximumFractionDigits: places });
}

export function fitCanvas(canvas) {
  const box = canvas.getBoundingClientRect();
  const ratio = window.devicePixelRatio || 1;
  const w = Math.max(1, Math.round(box.width * ratio));
  const h = Math.max(1, Math.round(box.height * ratio));
  if (canvas.width !== w || canvas.height !== h) Object.assign(canvas, { width: w, height: h });
  const ctx = canvas.getContext('2d');
  ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
  ctx.clearRect(0, 0, box.width, box.height);
  return { ctx, w: box.width, h: box.height };
}

// The part of the canvas pen we use, written out as SVG.
export class SvgPen {
  constructor(w, h) { Object.assign(this, { w, h, out: [], d: '', fillStyle: '#000', strokeStyle: '#000', lineWidth: 1, globalAlpha: 1, font: '11px sans-serif', textAlign: 'left', textBaseline: 'alphabetic', dash: [], clips: 0, open: 0, stack: [] }); }
  beginPath() { this.d = ''; }
  moveTo(x, y) { this.d += `M${x.toFixed(2)} ${y.toFixed(2)}`; }
  lineTo(x, y) { this.d += `L${x.toFixed(2)} ${y.toFixed(2)}`; }
  closePath() { this.d += 'Z'; }
  rect(x, y, w, h) { this.d += `M${x} ${y}h${w}v${h}h${-w}Z`; }
  arc(x, y, r) { this.d += `M${x - r} ${y}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0`; }
  setLineDash(d) { this.dash = d; }
  esc(s) { return String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]); }
  stroke() { this.out.push(`<path d="${this.d}" fill="none" stroke="${this.strokeStyle}" stroke-width="${this.lineWidth}" stroke-opacity="${this.globalAlpha}" stroke-linejoin="round"${this.dash.length ? ` stroke-dasharray="${this.dash}"` : ''}/>`); }
  fill() { this.out.push(`<path d="${this.d}" fill="${this.fillStyle}" fill-opacity="${this.globalAlpha}"/>`); }
  fillRect(x, y, w, h) { this.out.push(`<rect x="${x}" y="${y}" width="${Math.max(0, w)}" height="${Math.max(0, h)}" fill="${this.fillStyle}" fill-opacity="${this.globalAlpha}"/>`); }
  fillText(t, x, y) {
    const [, weight, size] = this.font.match(/(?:(\d{3}) )?([\d.]+)px/) || [];
    const base = { middle: 'central', top: 'hanging' }[this.textBaseline] || 'auto';
    this.out.push(`<text x="${x.toFixed(2)}" y="${y.toFixed(2)}" fill="${this.fillStyle}" fill-opacity="${this.globalAlpha}" font-family="Helvetica, Arial, sans-serif" font-size="${size}" font-weight="${weight || 400}" text-anchor="${{ center: 'middle', right: 'end' }[this.textAlign] || 'start'}" dominant-baseline="${base}">${this.esc(t)}</text>`);
  }
  measureText(t) { return { width: String(t).length * 6.1 }; }
  save() { this.stack.push(this.open); }
  restore() { const n = this.stack.pop() ?? 0; while (this.open > n) { this.out.push('</g>'); this.open--; } }
  clip() { this.clips++; this.open++; this.out.push(`<clipPath id="c${this.clips}"><path d="${this.d}"/></clipPath><g clip-path="url(#c${this.clips})">`); }
  toString() { return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${this.w} ${this.h}" width="${this.w}" height="${this.h}"><rect width="100%" height="100%" fill="#fff"/>${this.out.join('')}</svg>`; }
}

export const FONT = '-apple-system, "Segoe UI", system-ui, sans-serif';
const PAD = { l: 54, r: 14, t: 30, b: 34 };
// Room for run names beside stacked traces.
export const NAMES = 150;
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

// Keeps the lowest and highest point in each pixel column, so spikes never vanish.
function tracePath(ctx, f, s, a, b, shift = 0, scale = 1, up = 0) {
  const n = s.values.length;
  const i0 = Math.max(0, Math.floor((a - s.start_min) / s.step_min));
  const i1 = Math.min(n - 1, Math.ceil((b - s.start_min) / s.step_min));
  const per = Math.max(1, Math.floor((i1 - i0) / (f.iw * 1.5)));
  let first = true;
  const go = (i) => {
    const x = f.x(s.start_min + i * s.step_min), y = f.y((s.values[i] - shift) * scale + up);
    if (first) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    first = false;
  };
  for (let i = i0; i <= i1; i += per) {
    if (per === 1) { go(i); continue; }
    let lo = i, hi = i;
    for (let j = i; j < Math.min(i + per, i1 + 1); j++) { if (s.values[j] < s.values[lo]) lo = j; if (s.values[j] > s.values[hi]) hi = j; }
    go(Math.min(lo, hi)); if (lo !== hi) go(Math.max(lo, hi));
  }
}

function axes(ctx, f, view, c, units) {
  ctx.font = `11px ${FONT}`; ctx.lineWidth = 1;
  const yt = ticks(view.y0, view.y1, f.ih / 48), xt = ticks(view.x0, view.x1, f.iw / 78);
  ctx.textAlign = 'right'; ctx.textBaseline = 'middle';
  for (const v of yt) {
    const y = Math.round(f.y(v)) + 0.5;
    ctx.strokeStyle = c.grid; ctx.beginPath(); ctx.moveTo(f.pad.l, y); ctx.lineTo(f.pad.l + f.iw, y); ctx.stroke();
    ctx.fillStyle = c.soft; ctx.fillText(label(v, yt[1] - yt[0]), f.pad.l - 8, y);
  }
  ctx.textAlign = 'center'; ctx.textBaseline = 'top';
  const base = f.pad.t + f.ih;
  ctx.strokeStyle = c.axis; ctx.beginPath(); ctx.moveTo(f.pad.l, base + 0.5); ctx.lineTo(f.pad.l + f.iw, base + 0.5);
  for (const v of xt) { const x = Math.round(f.x(v)) + 0.5; ctx.moveTo(x, base); ctx.lineTo(x, base + 4); }
  ctx.stroke();
  ctx.fillStyle = c.soft;
  for (const v of xt) ctx.fillText(label(v, xt[1] - xt[0]), f.x(v), base + 8);
  ctx.textAlign = 'left'; ctx.fillText(units, 10, 10);
  ctx.textAlign = 'right'; ctx.fillText('minutes', f.pad.l + f.iw, base + 20);
}

export function colours(forPaper) {
  if (forPaper) return { ink: '#14181B', soft: '#5B666C', axis: '#8A959B', grid: '#ECEFF0', plain: '#9AA6AC', card: '#FFFFFF', focus: '#1D4ED8', wash: '#F4F6F6', bad: '#B42318' };
  return Object.fromEntries(['ink', 'soft', 'axis', 'grid', 'plain', 'card', 'focus', 'wash', 'bad'].map((k) => [k, ink(k)]));
}

export function drawRun(ctx, w, h, o) {
  const { signal, view, peaks, names, colour, selected, from, to, hover, forPaper, draft } = o;
  const c = colours(forPaper), f = frame(w, h, view);
  axes(ctx, f, view, c, signal.units);
  ctx.save(); ctx.beginPath(); ctx.rect(f.pad.l, f.pad.t, f.iw, f.ih); ctx.clip();
  for (const [a, b] of [[view.x0, from], [to, view.x1]]) {
    if (a == null || b == null || b <= a) continue;
    ctx.fillStyle = c.wash; ctx.globalAlpha = 1; ctx.fillRect(f.x(a), f.pad.t, f.x(b) - f.x(a), f.ih);
    if (f.x(b) - f.x(a) > 84) { ctx.fillStyle = c.soft; ctx.font = `11px ${FONT}`; ctx.textAlign = 'left'; ctx.textBaseline = 'top'; ctx.fillText('Not integrated', f.x(a) + 8, f.pad.t + 8); }
  }
  peaks.forEach((p, k) => {
    const on = k === selected, col = colour(k) || c.plain;
    const base = (t) => p.baseline[0] + ((p.baseline[1] - p.baseline[0]) * (t - p.start_min)) / (p.end_min - p.start_min || 1);
    ctx.beginPath();
    if (p.outline) {
      // A fitted peak is drawn as its own curve, so overlapping ones show where they share the trace.
      p.outline.forEach(([t, v]) => ctx.lineTo(f.x(t), f.y(v))); ctx.closePath();
      ctx.fillStyle = col; ctx.globalAlpha = on ? 0.5 : colour(k) ? 0.3 : 0.2; ctx.fill(); ctx.globalAlpha = 1;
      ctx.beginPath(); p.outline.forEach(([t, v]) => ctx.lineTo(f.x(t), f.y(v))); ctx.strokeStyle = col; ctx.lineWidth = on ? 2 : 1.2; ctx.stroke();
      return;
    }
    ctx.moveTo(f.x(p.start_min), f.y(p.baseline[0]));
    const i0 = Math.round((p.start_min - signal.start_min) / signal.step_min), i1 = Math.round((p.end_min - signal.start_min) / signal.step_min);
    for (let i = i0; i <= i1; i++) { const t = signal.start_min + i * signal.step_min; ctx.lineTo(f.x(t), f.y(signal.values[i])); }
    ctx.lineTo(f.x(p.end_min), f.y(p.baseline[1])); ctx.closePath();
    ctx.fillStyle = col; ctx.globalAlpha = on ? 0.55 : colour(k) ? 0.3 : 0.16; ctx.fill(); ctx.globalAlpha = 1;
    ctx.beginPath(); ctx.moveTo(f.x(p.start_min), f.y(base(p.start_min))); ctx.lineTo(f.x(p.end_min), f.y(base(p.end_min)));
    ctx.strokeStyle = col; ctx.lineWidth = on ? 2 : 1.2; ctx.stroke();
    if (p.kind[1] === 'V') { ctx.beginPath(); ctx.moveTo(f.x(p.end_min), f.y(base(p.end_min))); ctx.lineTo(f.x(p.end_min), f.y(signal.values[i1])); ctx.lineWidth = 1; ctx.stroke(); }
  });
  ctx.beginPath(); tracePath(ctx, f, signal, view.x0, view.x1);
  ctx.strokeStyle = c.ink; ctx.lineWidth = 1.35; ctx.stroke();
  if (draft) {
    ctx.fillStyle = c.focus; ctx.globalAlpha = 0.12; ctx.fillRect(f.x(Math.min(...draft)), f.pad.t, Math.abs(f.x(draft[1]) - f.x(draft[0])), f.ih); ctx.globalAlpha = 1;
  }
  const s = peaks[selected];
  if (s && !forPaper) for (const [t, v] of [[s.start_min, s.baseline[0]], [s.end_min, s.baseline[1]]]) {
    ctx.beginPath(); ctx.arc(f.x(t), f.y(v), 5.5, 0, Math.PI * 2); ctx.fillStyle = c.card; ctx.fill(); ctx.strokeStyle = c.focus; ctx.lineWidth = 2; ctx.stroke();
  }
  ctx.restore();
  // Names sit above their peaks. The tallest peaks claim space first.
  const taken = [];
  ctx.textAlign = 'center'; ctx.textBaseline = 'alphabetic';
  const order = peaks.map((p, k) => k).sort((a, b) => (b === selected) - (a === selected) || !!names(b) - !!names(a) || peaks[b].height - peaks[a].height);
  for (const k of order) {
    const p = peaks[k], x = f.x(p.retention_min), text = names(k) || p.retention_min.toFixed(2);
    if (x < f.pad.l || x > f.pad.l + f.iw) continue;
    ctx.font = `${names(k) ? 600 : 400} 11px ${FONT}`;
    const half = ctx.measureText(text).width / 2 + 5;
    const mid = Math.min(Math.max(x, f.pad.l + half), f.pad.l + f.iw - half);
    const y = Math.max(f.pad.t - 6, Math.min(f.y(signal.values[Math.round((p.retention_min - signal.start_min) / signal.step_min)] ?? 0) - 8, f.pad.t + f.ih - 8));
    if (taken.some((q) => Math.abs(q.x - mid) < q.half + half && Math.abs(q.y - y) < 14)) continue;
    taken.push({ x: mid, y, half });
    ctx.fillStyle = names(k) ? c.ink : c.soft; ctx.fillText(text, mid, y);
  }
  if (hover != null && hover >= view.x0 && hover <= view.x1) {
    const x = f.x(hover); ctx.strokeStyle = c.axis; ctx.lineWidth = 1; ctx.setLineDash([3, 3]);
    ctx.beginPath(); ctx.moveTo(x, f.pad.t); ctx.lineTo(x, f.pad.t + f.ih); ctx.stroke(); ctx.setLineDash([]);
  }
  return f;
}

export function drawMany(ctx, w, h, o) {
  const { list, view, stacked, current, forPaper } = o;
  const c = colours(forPaper), f = frame(w, h, view, { ...PAD, r: stacked ? NAMES : PAD.r });
  axes(ctx, f, view, c, o.units);
  ctx.save(); ctx.beginPath(); ctx.rect(f.pad.l, 4, f.iw, f.pad.t + f.ih - 4); ctx.clip();
  const gap = stacked ? ((view.y1 - view.y0) * 0.72) / Math.max(1, list.length - 1) : 0;
  const squeeze = stacked ? 0.34 : 1;
  list.map((r, i) => ({ r, i })).sort((a, b) => (a.r.id === current) - (b.r.id === current)).forEach(({ r, i }) => {
    ctx.beginPath(); tracePath(ctx, f, r.signal, view.x0, view.x1, r.floor, squeeze, gap * (list.length - 1 - i));
    const on = r.id === current;
    ctx.strokeStyle = on ? c.focus : c.ink; ctx.globalAlpha = on ? 1 : stacked ? 0.72 : 0.32; ctx.lineWidth = on ? 1.8 : 1.1; ctx.stroke(); ctx.globalAlpha = 1;
  });
  ctx.restore();
  if (stacked) {
    ctx.font = `11px ${FONT}`; ctx.textAlign = 'left'; ctx.textBaseline = 'middle';
    const every = Math.max(1, Math.ceil(13 / Math.abs(f.y(gap) - f.y(0) || 1)));
    list.forEach((r, i) => { if (i % every && r.id !== current) return; ctx.fillStyle = r.id === current ? c.focus : c.soft; const t = r.name.length > 21 ? `${r.name.slice(0, 20)}…` : r.name; ctx.fillText(t, f.pad.l + f.iw + 8, f.y(gap * (list.length - 1 - i))); });
  }
  return f;
}

// One row per injection, darker where more came off the column.
export function drawMap(canvas, o) {
  const { ctx, w, h } = fitCanvas(canvas);
  const { rows, view, current, marks } = o, c = colours();
  const x0 = PAD.l, iw = w - PAD.l - (o.right ?? PAD.r), top = 14, rh = (h - top) / Math.max(1, rows.length);
  const rgb = c.ink.match(/\w\w/g).map((v) => parseInt(v, 16));
  const cols = Math.max(1, Math.floor(iw));
  const img = new ImageData(cols, rows.length);
  const peak = Math.max(1e-9, ...rows.map((r) => r.top));
  rows.forEach((r, j) => {
    const s = r.signal;
    for (let k = 0; k < cols; k++) {
      const a = Math.floor((view.x0 + (k / cols) * (view.x1 - view.x0) - s.start_min) / s.step_min);
      const b = Math.max(a + 1, Math.floor((view.x0 + ((k + 1) / cols) * (view.x1 - view.x0) - s.start_min) / s.step_min));
      let m = -Infinity;
      for (let i = Math.max(0, a); i < Math.min(b, s.values.length); i++) if (s.values[i] > m) m = s.values[i];
      const v = Math.sqrt(Math.max(0, Math.min(1, (m - r.floor) / peak)));
      img.data.set([...rgb, 255 * Math.min(1, v * 1.15)], (j * cols + k) * 4);
    }
  });
  const small = new OffscreenCanvas(cols, rows.length); small.getContext('2d').putImageData(img, 0, 0);
  ctx.imageSmoothingEnabled = false;
  rows.forEach((r, j) => {
    ctx.fillStyle = r.id === current ? c.wash : c.card; ctx.fillRect(x0, top + j * rh, iw, rh - 1);
    ctx.drawImage(small, 0, j, cols, 1, x0, top + j * rh, iw, rh - 1);
    if (r.id === current) { ctx.fillStyle = c.focus; ctx.fillRect(x0 - 6, top + j * rh, 3, rh - 1); }
    if (rh > 9) { ctx.fillStyle = r.id === current ? c.focus : c.soft; ctx.font = `${r.id === current ? 600 : 400} 10px ${FONT}`; ctx.textAlign = 'right'; ctx.textBaseline = 'middle'; ctx.fillText(String(j + 1), x0 - 12, top + (j + 0.5) * rh); }
  });
  for (const m of marks) {
    const x = x0 + ((m.t - view.x0) / (view.x1 - view.x0)) * iw;
    if (x < x0 || x > x0 + iw) continue;
    ctx.fillStyle = m.colour; ctx.beginPath(); ctx.moveTo(x - 4.5, 3); ctx.lineTo(x + 4.5, 3); ctx.lineTo(x, 11); ctx.closePath(); ctx.fill();
  }
  return { row: (y) => Math.min(rows.length - 1, Math.max(0, Math.floor((y - top) / rh))) };
}

export function drawCurve(ctx, w, h, o) {
  const { curve, colour, unit, unknowns, forPaper, small } = o, c = colours(forPaper), pts = curve.points;
  if (!pts.length) return null;
  const fit = curve.fit, split = small ? h : h * 0.72;
  const xm = Math.max(...pts.map((p) => p.amount), ...unknowns.map((u) => u.x)) * 1.07;
  const at = (x) => (fit ? fit.coefficients[0] + fit.coefficients[1] * x + fit.coefficients[2] * x * x : 0);
  const ym = Math.max(...pts.map((p) => p.response), at(xm)) * 1.05;
  const view = { x0: 0, x1: xm || 1, y0: 0, y1: ym || 1 }, pad = small ? { l: 6, r: 6, t: 6, b: 6 } : { l: 52, r: 12, t: 12, b: 20 };
  const f = frame(w, split, view, pad);
  if (!small) {
    ctx.font = `10.5px ${FONT}`; ctx.lineWidth = 1; const yt = ticks(0, ym, 4), xt = ticks(0, xm, 5);
    ctx.textAlign = 'right'; ctx.textBaseline = 'middle';
    for (const v of yt) { ctx.strokeStyle = c.grid; ctx.beginPath(); ctx.moveTo(pad.l, f.y(v)); ctx.lineTo(pad.l + f.iw, f.y(v)); ctx.stroke(); ctx.fillStyle = c.soft; ctx.fillText(label(v, yt[1] - yt[0]), pad.l - 7, f.y(v)); }
    ctx.textAlign = 'center'; ctx.textBaseline = 'top';
    for (const v of xt) { ctx.fillStyle = c.soft; ctx.fillText(label(v, xt[1] - xt[0]) + (v === xt.at(-1) ? ` ${unit}` : ''), f.x(v), pad.t + f.ih + 5); }
  }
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
    ctx.beginPath(); ctx.arc(x, y, small ? 2.5 : 4.5, 0, Math.PI * 2); ctx.fillStyle = p.skipped ? c.card : colour; ctx.fill(); ctx.strokeStyle = colour; ctx.lineWidth = 1.5; ctx.stroke();
    return { x, y, p };
  });
  if (!small && fit) {
    const top = split + 14, hh = h - top - 8, mid = top + hh / 2, big = Math.max(5, ...pts.filter((p) => !p.skipped).map((p) => Math.abs(p.error_percent ?? 0))) * 1.1;
    ctx.strokeStyle = c.axis; ctx.lineWidth = 1; ctx.beginPath(); ctx.moveTo(pad.l, mid); ctx.lineTo(pad.l + f.iw, mid); ctx.stroke();
    ctx.fillStyle = c.soft; ctx.textAlign = 'right'; ctx.textBaseline = 'middle'; ctx.fillText(`±${big.toFixed(0)}%`, pad.l - 7, mid);
    for (const p of pts) if (p.error_percent != null) { const y = mid - (Math.max(-big, Math.min(big, p.error_percent)) / big) * (hh / 2); ctx.beginPath(); ctx.moveTo(f.x(p.amount), mid); ctx.lineTo(f.x(p.amount), y); ctx.strokeStyle = colour; ctx.globalAlpha = p.skipped ? 0.3 : 1; ctx.lineWidth = 3; ctx.stroke(); ctx.globalAlpha = 1; }
  }
  return spots;
}

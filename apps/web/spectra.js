// Diode-array spectra: the whole run as a map of time and wavelength, the trace at one wavelength
// above it, the spectrum at one moment beside it, and whether each peak keeps one spectrum.
import { call } from './engine.js';
import { fixed, short } from './names.js';
import { $, button, el, menu, say, select, toast } from './view.js';
import { FONT, SvgPen, axisText, colours, fitCanvas, ticks, valueAt } from './plot.js';
import { S, change, compoundAt, nameOf, now, result, saveText, setTrace, show } from './work.js';
import { render } from './app.js';

// What is being looked at. None of it changes a result, so none of it is saved.
const Look = { run: null, nm: null, width: 4, view: null, t: null, wave: null, blank: 'auto', alone: null, drag: null, seen: null };
const within = (v, a, b) => Math.min(b, Math.max(a, v));
const nmText = (v) => String(+v.toFixed(2));
const bandText = (b) => `${nmText(b.nm)} nm, ${nmText(b.width)} nm wide`;

// Traces out of the spectra ---------------------------------------------

/** Gives a run the wavelengths it should have beside its own signals, and only those. */
export function fitBands(r) {
  const want = JSON.stringify(r.bands ?? []);
  if (!r.run.spectra || want === (r.fitted ?? '[]')) return;
  const { first, signals } = call('bands', { run: r.run.id, bands: r.bands });
  r.run.signals = [...r.run.signals.slice(0, first), ...signals.map((s) => ({ ...s, vendor: [] }))];
  if (r.floors) for (const k of Object.keys(r.floors)) if (+k >= first) delete r.floors[k];
  r.fitted = want;
}
const ownSignals = (r) => r.run.signals.length - (r.bands?.length ?? 0);
/** The wavelength of a column. Some detectors have their diodes at uneven steps and list each one. */
const nmOf = (s, j) => s.nms?.[j] ?? Math.round((s.start_nm + s.step_nm * j) * 1e6) / 1e6;
/** The column nearest to a wavelength. */
const columnOf = (s, nm) => { const n = s.wavelengths ?? s.values.length; let j = within(Math.round((nm - s.start_nm) / s.step_nm), 0, n - 1); if (s.nms) { while (j > 0 && Math.abs(s.nms[j - 1] - nm) < Math.abs(s.nms[j] - nm)) j--; while (j < n - 1 && Math.abs(s.nms[j + 1] - nm) < Math.abs(s.nms[j] - nm)) j++; } return j; };
const spanOf = (r) => { const s = r.run.spectra; return [s.start_nm, nmOf(s, s.wavelengths - 1)]; };
const sameBand = (a, b) => a.nm === b.nm && a.width === b.width;
const bandOf = (r) => r.run.signals[r.trace]?.band;

/** Makes the trace at one wavelength an ordinary signal of every run that recorded it, and measures there. */
function measureAt(band) {
  const list = S.runs.filter((r) => r.run.spectra && band.nm >= spanOf(r)[0] && band.nm <= spanOf(r)[1]);
  const done = change('Measure at wavelength', bandText(band), () => {
    for (const r of list) {
      let k = r.bands.findIndex((b) => sameBand(b, band));
      if (k < 0) { k = r.bands.length; r.bands = [...r.bands, band]; fitBands(r); }
      setTrace(r, ownSignals(r) + k);
    }
  });
  if (!done) return;
  const rest = S.runs.length - list.length;
  toast(rest ? `Measured at ${nmText(band.nm)} nm in ${list.length} runs. ${rest} without spectra stay on their own signal` : `Every page now uses ${bandText(band)}`);
}
function dropBand(band) {
  change('Remove wavelength', bandText(band), () => {
    for (const r of S.runs) {
      const k = r.bands.findIndex((b) => sameBand(b, band)), at = ownSignals(r) + k;
      if (k < 0) continue;
      if (r.trace === at) setTrace(r, 0);
      r.kept = Object.fromEntries(Object.entries(r.kept).filter(([i]) => +i !== at).map(([i, v]) => [+i > at ? +i - 1 : i, v]));
      if (r.trace > at) r.trace--;
      r.bands = r.bands.filter((_, i) => i !== k);
      show(r);
    }
  });
}

// What the engine says --------------------------------------------------

const spectraKept = new Map();
/** The same question is only asked once. Holds the latest hundred. */
function askSpectra(op, params) {
  const key = op + JSON.stringify(params);
  if (!spectraKept.has(key)) { if (spectraKept.size > 100) spectraKept.delete(spectraKept.keys().next().value); spectraKept.set(key, call(op, params)); }
  return spectraKept.get(key);
}
const fits = (a, b) => a !== b && b.run.spectra && ['start_nm', 'step_nm', 'wavelengths', 'nms'].every((k) => String(a.run.spectra[k]) === String(b.run.spectra[k]));
const blanksFor = (r) => S.runs.filter((q) => fits(r, q));
/** The run taken away from this one: the chosen one, or else the first marked as a blank. */
function blankOf(r) {
  const list = blanksFor(r);
  return (Look.blank === 'auto' ? r.role !== 'blank' && list.find((q) => q.role === 'blank') : list.find((q) => q.id === Look.blank)) || null;
}
const evenOf = (r) => askSpectra('evenness', { run: r.id, blank: blankOf(r)?.id ?? null, peaks: result(r).peaks.map(({ start_min, retention_min, end_min }) => ({ start_min, retention_min, end_min })) });
const extent = (r) => askSpectra('highest', { run: r.id, blank: blankOf(r)?.id ?? null });
const traceAt = (r, nm) => askSpectra('band', { run: r.id, nm, width: Look.width });
const peakUnder = (e, t) => e.peaks.find((p) => t >= p.start_min && t <= p.end_min);
function spectrumAt(r, e, t) {
  const p = peakUnder(e, t);
  return call('spectrum', { run: r.id, blank: blankOf(r)?.id ?? null, at_min: t, between: p ? p.background_min : null });
}
const chosenPeak = (e) => (S.peak != null ? e.peaks.find((p) => p.peak === S.peak) : e.peaks.find((p) => p.peak == null && p.at_min === Look.alone));
const peakName = (p) => (p.peak != null && result().amounts[compoundAt(result(), p.peak)]?.compound) || null;

/** The wavelength to start from: the one being measured, one named in the signal, or the strongest. */
function firstWavelength(r) {
  const [a, b] = spanOf(r), said = r.signal.name.match(/(?:sig=\s*)?(\d{3}(?:\.\d+)?)(?:\s*nm|\s*,)/i), nm = bandOf(r)?.nm ?? (said ? +said[1] : null);
  return snap(r, nm >= a && nm <= b ? nm : extent(r).highest_nm);
}
const snap = (r, nm) => +nmOf(r.run.spectra, columnOf(r.run.spectra, nm)).toFixed(4);

/** Settles what to look at after a change of run. */
function settleLook(r) {
  const x = extent(r), full = [x.from_min, x.to_min];
  if (Look.run !== r.id) {
    const same = Look.full && Math.abs(Look.full[0] - full[0]) < 0.05 && Math.abs(Look.full[1] - full[1]) < 0.05;
    Look.run = r.id; Look.t = Look.wave = null; if (!same) { Look.view = null; }
    if (Look.nm == null || Look.nm < spanOf(r)[0] || Look.nm > spanOf(r)[1]) Look.nm = firstWavelength(r); else Look.nm = snap(r, Look.nm);
  }
  Look.full = full; Look.view ??= [...full];
  // Measuring at another wavelength, or undoing that, moves the line along.
  const band = bandOf(r), key = band && JSON.stringify(band);
  if (key !== Look.seen) { Look.seen = key; if (band) { Look.nm = snap(r, band.nm); Look.width = band.width; } }
}

// Colour ----------------------------------------------------------------

// Hue says which wavelength, lightness says how much. Both ramps were checked for colour-blind readers
// in the design report.
const HUE_AT = [0, 0.2, 0.4, 0.58, 0.76, 1], HUE = [300, 268, 235, 182, 138, 96], FULLNESS = [0.17, 0.17, 0.13, 0.12, 0.15, 0.17], HUES_FROM = 240, HUES_TO = 410;
function screen(L, C, h) {
  const a = (h * Math.PI) / 180;
  // Gives up colourfulness before leaving what a screen can show.
  for (; ; C *= 0.95) {
    const A = C * Math.cos(a), B = C * Math.sin(a), l = (L + 0.3963377774 * A + 0.2158037573 * B) ** 3, m = (L - 0.1055613458 * A - 0.0638541728 * B) ** 3, s = (L - 0.0894841775 * A - 1.291485548 * B) ** 3;
    const v = [4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s, -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s];
    if (C < 0.002 || v.every((x) => x > -0.001 && x < 1.001)) return v.map((x) => { const y = within(x, 0, 1); return Math.round(255 * (y <= 0.0031308 ? 12.92 * y : 1.055 * y ** (1 / 2.4) - 0.055)); });
  }
}
const along = (x, X, Y) => { let i = 1; while (i < X.length - 1 && x > X[i]) i++; return Y[i - 1] + (Y[i] - Y[i - 1]) * within((x - X[i - 1]) / (X[i] - X[i - 1]), 0, 1); };
const place = (nm) => within((nm - HUES_FROM) / (HUES_TO - HUES_FROM), 0, 1);
let ramp;
const waveColour = (nm) => `rgb(${(ramp ??= Array.from({ length: 256 }, (_, i) => { const x = i / 255; return screen(0.33 + 0.55 * x, along(x, HUE_AT, FULLNESS), along(x, HUE_AT, HUE)).join(','); }))[Math.round(place(nm) * 255)]})`;
const STEPS = 128, HUES = 64, shades = {};
/** Every shade the map can take: for each of 64 hues, from nothing (the colour of the card) to the most. */
function shadesFor(dark) {
  if (shades[dark]) return shades[dark];
  const out = new Uint32Array(HUES * STEPS), word = ([r, g, b]) => (255 << 24) | (b << 16) | (g << 8) | r, L0 = dark ? 0.22 : 1, L1 = dark ? 0.93 : 0.3, none = word(dark ? [22, 28, 32] : [255, 255, 255]);
  for (let h = 0; h < HUES; h++) for (let k = 0; k < STEPS; k++) { const v = k / (STEPS - 1); out[h * STEPS + k] = k ? word(screen(L0 + (L1 - L0) * v, 0.19 * Math.sin(Math.PI * Math.min(1, v * 0.86 + 0.03)), along(h / (HUES - 1), HUE_AT, HUE))) : none; }
  return (shades[dark] = out);
}
/** How dark an amount looks, 0 to 1. Even steps for small amounts, ever closer ones for large. */
const depth = (v, most, soft) => within(Math.asinh(Math.max(0, v - soft / 4) / soft) / Math.asinh(most / soft), 0, 1);
const softFor = (most, noise) => Math.max(most / 160, 10 * (noise ?? 0), 1e-9);

const paintings = new Map();
/** The map as a bitmap: asked of the engine and coloured once, then only copied. */
function painting(r, view, w, h, dark) {
  const blank = blankOf(r)?.id ?? null, key = JSON.stringify([r.id, blank, view, w, h, dark]);
  const kept = paintings.get(key); if (kept) return kept;
  const p = call('picture', { run: r.id, blank, width: w, height: h, from_min: view[0], to_min: view[1], level: true });
  const full = view[0] === Look.full[0] && view[1] === Look.full[1];
  const most = full ? p.highest : painting(r, Look.full, 400, 200, dark).most, soft = softFor(most, evenOf(r).noise);
  const cells = atob(p.cells), unit = (p.highest - p.lowest) / 65535, table = shadesFor(dark), box = Object.assign(document.createElement('canvas'), { width: w, height: h }), pen = box.getContext('2d'), img = pen.createImageData(w, h), px = new Uint32Array(img.data.buffer);
  const deep = new Uint8Array(65536); for (let i = 0; i < 65536; i++) deep[i] = Math.round(depth(p.lowest + i * unit, most, soft) * (STEPS - 1));
  for (let j = 0, i = 0; j < h; j++) { const row = Math.round(place(p.to_nm - ((j + 0.5) / h) * (p.to_nm - p.from_nm)) * (HUES - 1)) * STEPS; for (let k = 0; k < w; k++, i++) px[i] = table[row + deep[cells.charCodeAt(2 * i) | (cells.charCodeAt(2 * i + 1) << 8)]]; }
  pen.putImageData(img, 0, 0);
  const made = { box, view, most, soft };
  if (paintings.size > 12) paintings.delete(paintings.keys().next().value);
  paintings.set(key, made);
  return made;
}

// Drawing ---------------------------------------------------------------

/** Paints trace, map and spectrum. Returns where things landed, for the pointer. */
function drawSpectra(ctx, w, h, o) {
  const { r, e, view, nm, map, dark, chosen, trace, spectrum, forPaper } = o, c = colours(forPaper), sp = r.run.spectra, wide = w > 620;
  const L = wide ? 58 : 44, T = 30, sw = wide ? within(w * 0.17, 120, 190) : 0, gap = wide ? 18 : 0, iw = w - L - (wide ? sw + gap + 16 : 12), B = wide ? 32 : 190, room = h - T - B - 18;
  const th = Math.round(room * 0.42), mt = T + th + 18, mh = room - th, [lo, hi] = spanOf(r), [v0, v1] = view;
  const X = (t) => L + ((t - v0) / (v1 - v0)) * iw, Y = (n) => mt + mh - ((n - lo) / (hi - lo)) * mh;
  const s = trace, last = s.values.length - 1, at = (t) => within(Math.round((t - s.start_min) / s.step_min), 0, last), i0 = at(v0), i1 = at(v1);
  let top = -Infinity, low = Infinity; for (let i = i0; i <= i1; i++) { top = Math.max(top, s.values[i]); low = Math.min(low, s.values[i]); }
  if (!(top - low > 0)) top = low + 1;
  const y0 = low - (top - low) * 0.03, y1 = top + (top - low) * 0.14, V = (v) => T + th - ((v - y0) / (y1 - y0)) * th;
  const f = { L, T, th, iw, mt, mh, X, Y, V, lo, hi, view, wide, sx: L + iw + gap, sw, h, t: (px) => v0 + ((px - L) / iw) * (v1 - v0), nm: (py) => lo + ((mt + mh - py) / mh) * (hi - lo) };
  const font = (weight, size = 11) => { ctx.font = `${weight} ${size}px ${FONT}`; }, words = (text, x, y, align = 'left', base = 'alphabetic', colour = c.soft) => { ctx.textAlign = align; ctx.textBaseline = base; ctx.fillStyle = colour; ctx.fillText(text, x, y); };
  const line = (...points) => { ctx.beginPath(); points.forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y))); ctx.stroke(); };

  // The trace at the chosen wavelength, each peak in the colour of the light it absorbs.
  ctx.lineWidth = 1; ctx.lineJoin = 'round'; font(400);
  const yt = ticks(y0, y1, th / 46); axisText(yt).forEach((t, i) => { const y = Math.round(V(yt[i])) + 0.5; ctx.strokeStyle = c.grid; line([L, y], [L + iw, y]); words(t, L - 9, y, 'right', 'middle'); });
  words(wide ? `${s.units} at ${bandText({ nm, width: Look.width })}, ${r.demo != null ? 'example spectra' : 'as recorded'}` : `${s.units} at ${nmText(nm)} nm`, L, 16);
  ctx.save(); ctx.beginPath(); ctx.rect(L, 4, iw, h - B - 4); ctx.clip();
  const course = (a, b, y) => { const from = at(a), to = at(b), per = Math.max(1, Math.floor((to - from) / (iw * 1.5))); for (let i = from; i <= to; i += per) { let q = i, z = i; for (let j = i; j < Math.min(i + per, to + 1); j++) { if (s.values[j] < s.values[q]) q = j; if (s.values[j] > s.values[z]) z = j; } for (const k of q === z ? [q] : [Math.min(q, z), Math.max(q, z)]) ctx.lineTo(X(s.start_min + k * s.step_min), y(s.values[k])); } };
  const showing = e.peaks.filter((p) => p.end_min > v0 && p.start_min < v1);
  for (const p of showing) {
    const [a, b] = p.background_min, va = valueAt(s, a), vb = valueAt(s, b), base = (t) => va + ((vb - va) * (t - a)) / (b - a || 1), xa = X(p.start_min), xb = X(p.end_min);
    ctx.beginPath(); ctx.moveTo(xa, V(base(p.start_min))); course(p.start_min, p.end_min, V); ctx.lineTo(xb, V(base(p.end_min))); ctx.closePath();
    ctx.fillStyle = blend(ctx, p, xa, xb); ctx.globalAlpha = p === chosen ? 0.92 : 0.55; ctx.fill(); ctx.globalAlpha = 1;
  }
  ctx.beginPath(); course(v0, v1, V); ctx.strokeStyle = c.ink; ctx.lineWidth = 1.4; ctx.stroke();

  // The map. While zooming the last picture is stretched, until the sharp one is there.
  ctx.save(); ctx.beginPath(); ctx.rect(L, mt, iw, mh); ctx.clip();
  ctx.imageSmoothingEnabled = true; ctx.drawImage(map.box, X(map.view[0]), mt, X(map.view[1]) - X(map.view[0]), mh);
  // The middle of the absorbed light along each peak. Level: one spectrum. Bent: more than one.
  for (const p of showing) {
    if (p.word === 'Too small to say') continue;
    const on = p === chosen, q = p.centres.filter(([t]) => t >= p.front.at_min && t <= p.tail.at_min); if (q.length < 2) continue;
    for (const [ink, thick] of [[c.card, on ? 5.5 : 3.4], [c.ink, on ? 2.4 : 1.3]]) { ctx.strokeStyle = ink; ctx.lineWidth = thick; ctx.lineCap = 'round'; line(...q.map(([t, n]) => [X(t), Y(n)])); }
  }
  ctx.lineCap = 'butt'; ctx.restore();
  if (chosen) { ctx.strokeStyle = c.focus; ctx.lineWidth = 1; ctx.setLineDash([3, 3]); for (const t of [chosen.start_min, chosen.end_min]) line([X(t), T], [X(t), mt + mh]); ctx.setLineDash([]); }
  ctx.restore();

  // Names. The chosen one first, then the tallest.
  const taken = [];
  for (const p of [...showing].sort((a, b) => (b === chosen) - (a === chosen) || !!peakName(b) - !!peakName(a) || b.highest - a.highest)) {
    const text = (o.names && peakName(p)) || p.at_min.toFixed(2), on = p === chosen, x = X(p.at_min); if (x < L || x > L + iw) continue;
    font(on ? 650 : peakName(p) ? 550 : 400); const half = ctx.measureText(text).width / 2 + 5, mid = within(x, L + half, L + iw - half), y = Math.max(T + 9, V(valueAt(s, p.at_min)) - 8);
    if (taken.some((q) => Math.abs(q[0] - mid) < q[2] + half && Math.abs(q[1] - y) < 14)) continue;
    taken.push([mid, y, half]); ctx.textAlign = 'center'; ctx.textBaseline = 'alphabetic'; ctx.lineWidth = 3; ctx.strokeStyle = c.card; ctx.strokeText(text, mid, y); ctx.fillStyle = on ? c.ink : c.soft; ctx.fillText(text, mid, y);
  }

  // The wavelength axis wears its own colours, which makes it the key to the map.
  const strip = ctx.createLinearGradient(0, mt + mh, 0, mt); for (let k = 0; k <= 24; k++) strip.addColorStop(k / 24, waveColour(lo + ((hi - lo) * k) / 24));
  ctx.fillStyle = strip; ctx.fillRect(L - 6, mt, 4, mh); font(400);
  for (const t of ticks(lo, hi, mh / 44)) if (Y(t) > mt + 16) words(nmText(t), L - 11, Y(t), 'right', 'middle');
  words('nm', L - 11, mt + 4, 'right', 'middle');
  const xt = ticks(v0, v1, iw / 78); axisText(xt).forEach((t, i) => { if (X(xt[i]) < L + iw - 56) words(t, X(xt[i]), mt + mh + 8, 'center', 'top'); }); words('minutes', L + iw, mt + mh + 8, 'right', 'top');

  // The line that says which wavelength is shown above.
  ctx.strokeStyle = c.focus; ctx.lineWidth = 1.2; line([L, Y(nm)], [L + iw + (wide ? gap + sw : 0), Y(nm)]);
  if (spectrum) drawOne(ctx, f, c, spectrum, strip, { ...o, words, font, line });
  if (wide) {
    font(400); words(`Amount, ${sp.units || 'signal'}`, f.sx, T + 2);
    const kw = sw - 26, table = shadesFor(dark), hue = Math.round((HUES - 1) * 0.4) * STEPS;
    for (let q = 0; q < kw; q += 2) { const v = table[hue + Math.round((q / kw) * (STEPS - 1))]; ctx.fillStyle = `rgb(${v & 255},${(v >> 8) & 255},${(v >> 16) & 255})`; ctx.fillRect(f.sx + q, T + 9, 2.4, 9); }
    let free = -9; for (const v of [0, 0.1, 1, 10, 100, 1000]) { const x = f.sx + depth(v, map.most, map.soft) * kw; if (v <= map.most && x > free) { words(String(v), x, T + 23, v ? 'center' : 'left', 'top'); free = x + 24; } }
  }
  return f;
}
/** The spectrum beside the map, lying on its side so that both share one axis. On a phone it stands below. */
function drawOne(ctx, f, c, one, strip, { words, font, line, spanLabel }) {
  const y = one.values, m = Math.max(1e-9, ...y), n = (j) => nmOf(one, j), wide = f.wide, bt = f.mt + f.mh + 62, bh = f.h - bt - 26, tall = wide ? f.sw - 24 : bh;
  const U = (v) => within(v / m, -0.03, 1) * tall, P = (j) => (wide ? [f.sx + U(y[j]), f.Y(n(j))] : [f.L + ((n(j) - f.lo) / (f.hi - f.lo)) * f.iw, bt + bh - U(y[j])]), zero = (j) => (wide ? [f.sx, P(j)[1]] : [P(j)[0], bt + bh]);
  let paint = strip; if (!wide) { paint = ctx.createLinearGradient(f.L, 0, f.L + f.iw, 0); for (let k = 0; k <= 24; k++) paint.addColorStop(k / 24, waveColour(f.lo + ((f.hi - f.lo) * k) / 24)); }
  ctx.strokeStyle = c.axis; ctx.lineWidth = 1; line(zero(0), zero(y.length - 1));
  ctx.beginPath(); ctx.moveTo(...zero(0)); y.forEach((_, j) => ctx.lineTo(...P(j))); ctx.lineTo(...zero(y.length - 1)); ctx.closePath(); ctx.fillStyle = paint; ctx.globalAlpha = 0.75; ctx.fill(); ctx.globalAlpha = 1;
  ctx.strokeStyle = c.ink; ctx.lineWidth = 1.4; line(...y.map((_, j) => P(j)));
  const x = wide ? f.sx : f.L, from = wide ? f.mt - 32 : bt - 24; font(600, 12); words(`Spectrum at ${one.at_min.toFixed(3)} min`, x, from, 'left', 'alphabetic', c.ink);
  font(400); words(`${wide ? 'highest ' : `Highest ${''}`}${short(one.highest)} ${one.units} at ${nmText(one.highest_nm)} nm`, x, from + 15);
  if (!wide) for (const t of ticks(f.lo, f.hi, 5)) words(`${nmText(t)}`, f.L + ((t - f.lo) / (f.hi - f.lo)) * f.iw, f.h - 20, f.hi - t < (f.hi - f.lo) / 20 ? 'right' : 'center', 'top');
}
/** A fill that runs through the colours a peak absorbs from front to tail. Grey where they are only noise. */
function blend(ctx, p, xa, xb) {
  const g = ctx.createLinearGradient(xa, 0, Math.max(xa + 1, xb), 0), q = coloursOf(p);
  q.forEach((v, k) => g.addColorStop(q.length < 2 ? 0 : k / (q.length - 1), v));
  return g;
}
const GREY = 'rgb(140,151,157)';
const coloursOf = (p) => { if (p.word === 'Too small to say') return [GREY, GREY]; const every = Math.max(1, Math.floor(p.centres.length / 12)), q = p.centres.filter((_, k) => k % every === 0 || k === p.centres.length - 1).map((x) => waveColour(x[1])); return q.length > 1 ? q : [q[0], q[0]]; };

// The pen for vector files, with the two things this page needs beyond the main chart.
class SpectraPen extends SvgPen {
  createLinearGradient(x0, y0, x1, y1) {
    const id = `blend${++blends}`, stops = [], out = this.out; let told = false;
    return { addColorStop: (at, colour) => stops.push(`<stop offset="${at.toFixed(4)}" stop-color="${colour}"/>`), toString() { if (!told) { told = true; out.push(`<linearGradient id="${id}" gradientUnits="userSpaceOnUse" x1="${x0.toFixed(2)}" y1="${y0.toFixed(2)}" x2="${x1.toFixed(2)}" y2="${y1.toFixed(2)}">${stops.join('')}</linearGradient>`); } return `url(#${id})`; } };
  }
  drawImage(box, x, y, w, h) { this.out.push(`<image x="${x.toFixed(2)}" y="${y.toFixed(2)}" width="${w.toFixed(2)}" height="${h.toFixed(2)}" preserveAspectRatio="none" href="${box.toDataURL('image/png')}"/>`); }
}
let blends = 0;

// On screen -------------------------------------------------------------

const isDark = () => document.documentElement.dataset.theme === 'dark';
let still = null, stillKey = '', shape = null, mapDue = 0, sharpen = 0, lastMap = null;
const laterSpectra = () => { if (!mapDue) mapDue = requestAnimationFrame(() => { mapDue = 0; paintSpectra(); }); };
/** Everything that stays while the pointer moves is painted once and then copied. */
function paintSpectra() {
  const canvas = $('#spectra'); if (!canvas || !now()?.run.spectra) return;
  bindSpectra(canvas);
  const r = now(), e = evenOf(r), dark = isDark(), chosen = chosenPeak(e) ?? null, { ctx, w, h } = fitCanvas(canvas), ratio = canvas.width / w;
  if (w < 50 || h < 50) return;
  const cols = Math.round(within(w * 0.8, 200, 1400)), rowsHigh = Math.round(within(h * 0.5, 120, 600)), want = JSON.stringify([r.id, blankOf(r)?.id, Look.view, cols, rowsHigh, dark]);
  // A new stretch of time is only asked for once the zooming rests.
  let map = lastMap;
  if (want !== lastMap?.want) {
    const moved = lastMap && lastMap.same === JSON.stringify([r.id, blankOf(r)?.id, cols, rowsHigh, dark]);
    if (moved && Look.moving) { clearTimeout(sharpen); sharpen = setTimeout(() => { Look.moving = false; laterSpectra(); }, 90); }
    else { map = lastMap = { ...painting(r, Look.view, cols, rowsHigh, dark), want, same: JSON.stringify([r.id, blankOf(r)?.id, cols, rowsHigh, dark]) }; }
  }
  const key = JSON.stringify([map.want, Look.view, Look.nm, Look.width, chosen?.at_min, canvas.width, canvas.height, S.at, result().amounts.map((a) => a.peak)]), rest = chosen?.at_min ?? extent(r).highest_at_min, hovering = Look.t != null;
  const full = `${key}${hovering}`;
  if (full !== stillKey) {
    still ??= document.createElement('canvas'); Object.assign(still, { width: canvas.width, height: canvas.height });
    const pen = still.getContext('2d'); pen.setTransform(ratio, 0, 0, ratio, 0, 0);
    shape = drawSpectra(pen, w, h, { r, e, view: Look.view, nm: Look.nm, map, dark, chosen, names: true, trace: traceAt(r, Look.nm), spectrum: hovering ? null : spectrumAt(r, e, rest) });
    stillKey = full;
  }
  ctx.setTransform(1, 0, 0, 1, 0, 0); ctx.drawImage(still, 0, 0); ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
  const grip = $('#wave'); if (grip) { grip.style.cssText = `left:${shape.L + shape.iw - (shape.wide ? 0 : 18)}px;top:${shape.Y(Look.nm)}px`; }
  if (hovering) overSpectra(ctx, r, e);
  if (Look.drag?.box) { const c = colours(), [a, b] = Look.drag.box; ctx.fillStyle = c.focus; ctx.globalAlpha = 0.13; ctx.fillRect(Math.min(a, b), shape.T, Math.abs(b - a), shape.mt + shape.mh - shape.T); ctx.globalAlpha = 1; }
}
/** The crosshair, the spectrum under it and the trace at its wavelength. */
function overSpectra(ctx, r, e) {
  const f = shape, c = colours(), t = Look.t, x = f.X(t), wave = Look.wave, s = traceAt(r, wave ?? Look.nm);
  const line = (...points) => { ctx.beginPath(); points.forEach(([p, q], i) => (i ? ctx.lineTo(p, q) : ctx.moveTo(p, q))); ctx.stroke(); }, font = (weight, size = 11) => { ctx.font = `${weight} ${size}px ${FONT}`; }, words = (text, p, q, align = 'left', base = 'alphabetic', colour = c.soft) => { ctx.textAlign = align; ctx.textBaseline = base; ctx.fillStyle = colour; ctx.fillText(text, p, q); };
  const strip = ctx.createLinearGradient(0, f.mt + f.mh, 0, f.mt); for (let k = 0; k <= 24; k++) strip.addColorStop(k / 24, waveColour(f.lo + ((f.hi - f.lo) * k) / 24));
  drawOne(ctx, f, c, spectrumAt(r, e, t), strip, { words, font, line });
  if (wave != null && wave !== Look.nm) {
    ctx.save(); ctx.beginPath(); ctx.rect(f.L, f.T, f.iw, f.th); ctx.clip(); ctx.beginPath();
    const per = Math.max(1, Math.floor(((f.view[1] - f.view[0]) / s.step_min) / f.iw)), i0 = Math.max(0, Math.floor((f.view[0] - s.start_min) / s.step_min)), i1 = Math.min(s.values.length - 1, Math.ceil((f.view[1] - s.start_min) / s.step_min));
    for (let i = i0; i <= i1; i += per) { let z = i; for (let j = i; j < Math.min(i + per, i1 + 1); j++) if (s.values[j] > s.values[z]) z = j; ctx.lineTo(f.X(s.start_min + z * s.step_min), f.V(s.values[z])); }
    ctx.strokeStyle = waveColour(wave); ctx.lineWidth = 2; ctx.stroke(); ctx.restore();
  }
  ctx.strokeStyle = c.ink; ctx.globalAlpha = 0.5; ctx.lineWidth = 1; line([x, f.T], [x, f.mt + f.mh]);
  if (wave != null) line([f.L, f.Y(wave)], [f.L + f.iw + (f.wide ? 18 + f.sw : 0), f.Y(wave)]);
  ctx.globalAlpha = 1; font(600);
  const text = `${t.toFixed(3)} min   ${nmText(wave ?? Look.nm)} nm   ${fixed(valueAt(s, t), 2)} ${s.units}`, wideText = ctx.measureText(text).width;
  ctx.fillStyle = c.card; ctx.fillRect(f.L + f.iw - wideText - 6, 4, wideText + 8, 18); words(text, f.L + f.iw, 16, 'right', 'alphabetic', c.ink);
}

function lookAt(a, b) { const [x0, x1] = Look.full, wide = within(b - a, (x1 - x0) / 400, x1 - x0), from = within(a, x0, x1 - wide); Look.view = [from, from + wide]; }
const lookClose = () => { const [a, b] = Look.view, [x, y] = Look.full; return b - a < (y - x) * 0.999; };
function choosePeak(p) { if (p.peak != null) { S.peak = p.peak; const c = compoundAt(result(), p.peak); if (c >= 0) S.last = c; Look.alone = null; } else { S.peak = null; Look.alone = p.at_min; } Look.t = Look.wave = null; if (p.at_min < Look.view[0] || p.at_min > Look.view[1]) { const half = (Look.view[1] - Look.view[0]) / 2; lookAt(p.at_min - half, p.at_min + half); } render(); }
function closeUp(p) { const wide = p.end_min - p.start_min; lookAt(p.start_min - wide * 0.9, p.end_min + wide * 0.9); render(); }
const wholeRun = () => { Look.view = [...Look.full]; render(); };
function moveWave(nm, quiet) { const r = now(); Look.nm = snap(r, nm); laterSpectra(); if (!quiet) tellWave(); }
/** Brings the words on the page along without building it anew. */
function tellWave() { const g = $('#wave'); if (g) { g.setAttribute('aria-valuenow', Look.nm); g.setAttribute('aria-valuetext', `${nmText(Look.nm)} nm`); g.firstChild.data = nmText(Look.nm); } const box = $('#wave-box'); if (box && document.activeElement !== box) box.value = nmText(Look.nm); const b = $('#wave-use'); if (b) Object.assign(b, waveUse(now())); }
const waveUse = (r) => { const b = { nm: Look.nm, width: Look.width }, on = bandOf(r); return on && on.nm === b.nm && on.width === b.width ? { disabled: true, textContent: `Measured at ${nmText(b.nm)} nm` } : { disabled: false, textContent: `Measure at ${nmText(b.nm)} nm` }; };

function bindSpectra(canvas) {
  if (canvas.bound) return;
  canvas.bound = true;
  const spot = (e) => { const b = canvas.getBoundingClientRect(); return { x: e.clientX - b.left, y: e.clientY - b.top }; };
  const inside = (p) => p.x >= shape.L && p.x <= shape.L + shape.iw && p.y >= shape.T && p.y <= shape.mt + shape.mh, onLine = (p) => inside(p) && Math.abs(p.y - shape.Y(Look.nm)) < 5;
  const point = (p) => { Look.t = within(shape.t(p.x), ...Look.view); Look.wave = p.y >= shape.mt && p.y <= shape.mt + shape.mh ? snap(now(), shape.nm(p.y)) : null; };
  canvas.addEventListener('pointerdown', (e) => { if (e.button || !shape) return; const p = spot(e); if (!inside(p)) return; canvas.setPointerCapture(e.pointerId); canvas.focus({ preventScroll: true }); Look.drag = { ...p, line: onLine(p), touch: e.pointerType === 'touch' }; if (e.pointerType === 'touch') { point(p); laterSpectra(); } });
  canvas.addEventListener('pointermove', (e) => {
    if (!shape) return;
    const p = spot(e), d = Look.drag;
    if (d?.line) { Look.t = Look.wave = null; moveWave(shape.nm(p.y)); d.moved = true; return; }
    if (d && !d.touch && Math.abs(p.x - d.x) > 5) { d.box = [d.x, within(p.x, shape.L, shape.L + shape.iw)]; d.moved = true; }
    if (d?.touch && Math.hypot(p.x - d.x, p.y - d.y) > 8) d.moved = true;
    if (inside(p) || d) { point({ x: within(p.x, shape.L, shape.L + shape.iw), y: p.y }); canvas.style.cursor = !d && onLine(p) ? 'ns-resize' : 'crosshair'; if (onLine(p) && !d) Look.wave = null; } else { Look.t = Look.wave = null; canvas.style.cursor = 'default'; }
    laterSpectra();
  });
  canvas.addEventListener('pointerup', (e) => {
    const d = Look.drag, p = spot(e); Look.drag = null; if (!d || !shape) return;
    if (d.line && d.moved) { render(); return; }
    if (d.box) { const [a, b] = d.box.map(shape.t).sort((x, y) => x - y); lookAt(a, b); Look.t = Look.wave = null; render(); return; }
    if (d.touch && d.moved) return;
    const t = shape.t(p.x), hit = evenOf(now()).peaks.filter((q) => t >= q.start_min && t <= q.end_min).sort((a, b) => Math.abs(a.at_min - t) - Math.abs(b.at_min - t))[0];
    if (hit) choosePeak(hit); else if (p.y >= shape.mt) { moveWave(shape.nm(p.y)); render(); }
  });
  canvas.addEventListener('pointercancel', () => { Look.drag = null; Look.t = Look.wave = null; laterSpectra(); });
  canvas.addEventListener('pointerleave', () => { if (Look.drag) return; Look.t = Look.wave = null; laterSpectra(); });
  canvas.addEventListener('dblclick', (e) => { const t = shape.t(spot(e).x), hit = peakUnder(evenOf(now()), t); if (hit && !lookClose()) closeUp(hit); else wholeRun(); });
  canvas.addEventListener('wheel', (e) => {
    if (!shape) return; const p = spot(e); if (!inside(p)) return;
    e.preventDefault();
    const t = shape.t(p.x), k = Math.exp(within(e.deltaY || e.deltaX, -60, 60) * 0.006), [a, b] = Look.view; Look.moving = true;
    lookAt(t - (t - a) * k, t + (b - t) * k); laterSpectra(); clearTimeout(wheelEnd); wheelEnd = setTimeout(render, 160);
  }, { passive: false });
  canvas.addEventListener('keydown', (e) => {
    const r = now(), [a, b] = Look.view, peaks = evenOf(r).peaks, chosen = chosenPeak(evenOf(r)), side = { ArrowLeft: -1, ArrowRight: 1 }[e.key], up = { ArrowUp: 1, ArrowDown: -1 }[e.key];
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    if (side || up) {
      Look.t ??= chosen?.at_min ?? (a + b) / 2; Look.wave ??= Look.nm;
      if (side) Look.t = within(Look.t + (side * (b - a) * (e.shiftKey ? 20 : 1)) / 400, a, b); else Look.wave = snap(r, Look.wave + up * r.run.spectra.step_nm * (e.shiftKey ? 10 : 1));
      const s = traceAt(r, Look.wave); say(`${Look.t.toFixed(3)} minutes, ${nmText(Look.wave)} nanometres, ${fixed(valueAt(s, Look.t), 2)} ${s.units}`); laterSpectra();
    } else if (e.key === 'Enter') { const hit = Look.t != null && peakUnder({ peaks }, Look.t); if (hit) choosePeak(hit); else if (Look.wave != null) { Look.nm = Look.wave; Look.wave = null; render(); } }
    else if (e.key === 'Escape') { if (Look.t != null) { Look.t = Look.wave = null; laterSpectra(); } else wholeRun(); }
    else if (e.key.toLowerCase() === 'f') wholeRun();
    else if (e.key.toLowerCase() === 'z' && chosen) closeUp(chosen);
    else return;
    e.preventDefault();
  });
  canvas.addEventListener('blur', () => { Look.t = Look.wave = null; laterSpectra(); });
}
let wheelEnd = 0;
function bindGrip(g) {
  if (!g || g.bound) return;
  g.bound = true;
  const to = (e) => { const b = $('#spectra').getBoundingClientRect(); Look.t = Look.wave = null; moveWave(shape.nm(e.clientY - b.top)); };
  g.addEventListener('pointerdown', (e) => { e.preventDefault(); g.focus(); g.setPointerCapture(e.pointerId); g.held = true; });
  g.addEventListener('pointermove', (e) => { if (g.held) to(e); });
  for (const end of ['pointerup', 'pointercancel']) g.addEventListener(end, () => { if (g.held) { g.held = false; render(); } });
}
addEventListener('resize', laterSpectra);

// The page --------------------------------------------------------------

const MARK = { Even: ['good', '✓'], Uneven: ['care', '!'], Mixed: ['bad', '✕'], 'Too small to say': ['dim', '–'] };
const SAYS = { Even: 'One spectrum from front to tail', Uneven: 'The spectrum shifts more than noise explains', Mixed: 'More than one substance in this peak', 'Too small to say': 'Too small to judge' };
const tally = (list) => Object.keys(MARK).map((w) => [w, list.filter((p) => p.word === w).length]).filter((x) => x[1]).map(([w, n]) => `${n} ${w.toLowerCase()}`).join(', ');
export function spectraPage() {
  const r = now();
  if (!r.run.spectra) return [el('div', { className: 'bar' }, el('h1', {}, nameOf(r))), el('div', { className: 'page' }, el('p', { className: 'lead' }, 'This run holds no spectra. Choose another on the left.'))];
  settleLook(r);
  const e = evenOf(r), chosen = chosenPeak(e), near = lookClose(), step = r.run.spectra.step_nm, [lo, hi] = spanOf(r), blanks = blanksFor(r), used = blankOf(r), here = { nm: Look.nm, width: Look.width }, own = r.bands.some((b) => sameBand(b, here));
  queueMicrotask(() => { bindGrip($('#wave')); paintSpectra(); });
  const widths = [...new Set([step, 4, 8, 16, Look.width])].filter((v) => v >= step).sort((a, b) => a - b);
  return [
    el('div', { className: 'bar' }, el('h1', { title: r.run.file }, nameOf(r)),
      el('label', { className: 'soft', htmlFor: 'wave-box' }, 'Wavelength'),
      el('input', { id: 'wave-box', className: 'nm', value: nmText(Look.nm), inputMode: 'decimal', autocomplete: 'off', title: `${nmText(lo)} to ${nmText(hi)} nm`, onchange: (x) => { const v = parseFloat(x.target.value.replace(',', '.')); if (!(v >= lo && v <= hi)) toast(`The spectra run from ${nmText(lo)} to ${nmText(hi)} nm`); else Look.nm = snap(r, v); render(); } }),
      select('How wide', widths.map((v) => [v, `${nmText(v)} nm wide`]), Look.width, (v) => { Look.width = v; render(); }, { className: 'auto', title: 'How many nm around the wavelength are averaged' }),
      button(waveUse(r).textContent, () => measureAt({ nm: Look.nm, width: Look.width }), { id: 'wave-use', className: 'btn solid', disabled: waveUse(r).disabled, title: 'Every page then measures the trace at this wavelength, in every run with spectra' }),
      own && button('Remove it', () => dropBand(here), { className: 'btn quiet', title: `Remove the signal at ${bandText(here)}` }),
      el('span', { className: 'grow' }),
      blanks.length > 0 && el('span', { className: 'pair' }, el('label', { className: 'soft', htmlFor: 'blank-run' }, 'Subtract'),
        select('Subtract', [[null, 'no blank run'], ...blanks.map((q) => [q.id, nameOf(q)])], used?.id ?? null, (v) => { Look.blank = v; render(); }, { id: 'blank-run', className: 'auto trace', title: 'The spectra of a run without sample are taken away from the map and before judging. The trace on top stays as recorded' }))),
    el('div', { className: 'stage' }, el('canvas', { id: 'spectra', tabIndex: 0, role: 'img', 'aria-label': `Map of ${nameOf(r)}: ${r.run.spectra.times} spectra from ${nmText(lo)} to ${nmText(hi)} nm. Arrow keys move the crosshair, Enter selects the peak under it` }),
      el('div', { id: 'wave', className: 'grip', role: 'slider', tabIndex: 0, 'aria-label': 'Wavelength of the trace', 'aria-orientation': 'vertical', 'aria-valuemin': String(lo), 'aria-valuemax': String(hi), 'aria-valuenow': String(Look.nm), 'aria-valuetext': `${nmText(Look.nm)} nm`, title: 'Drag to see the trace at another wavelength', onkeydown: (x) => { const d = { ArrowUp: 1, ArrowDown: -1, ArrowRight: 1, ArrowLeft: -1, PageUp: 10, PageDown: -10 }[x.key], end = { Home: lo, End: hi }[x.key]; if (!d && end == null) return; x.preventDefault(); moveWave(end ?? Look.nm + d * step * (x.shiftKey ? 10 : 1)); } }, nmText(Look.nm)),
      el('div', { className: 'corner' }, near && el('span', { className: 'zoom' }, `${fixed(Look.view[0], 2)} to ${fixed(Look.view[1], 2)} min`), button('Show all', wholeRun, { className: near ? 'btn on' : 'btn quiet', disabled: !near, title: 'Show the whole run (F)' }), button('Figure', (x) => menu(x.currentTarget, [['Save as PNG', spectraPng, 'for slides'], ['Save as SVG', spectraSvg, 'for papers']]), { className: 'btn quiet', 'aria-haspopup': 'menu' }))),
    e.peaks.length > 0 && el('div', { className: 'peaks', role: 'group', 'aria-label': 'Peaks' }, e.peaks.map((p) => el('button', { type: 'button', 'aria-pressed': String(p === chosen), title: p.why, onclick: () => choosePeak(p), ondblclick: () => closeUp(p) }, el('i', { style: `background:linear-gradient(90deg,${coloursOf(p).join(',')})` }), el('b', {}, peakName(p) ?? `${p.at_min.toFixed(3)} min`), el('span', { className: MARK[p.word][0] }, p.word.split(' to ')[0])))),
  ];
}

/** Beside the map: what the chosen peak is said to be, why, and what that does not cover. */
export function spectraSide() {
  const r = now(); if (!r.run.spectra) return el('aside', { className: 'info' });
  settleLook(r);
  const e = evenOf(r), p = chosenPeak(e), used = blankOf(r), x = extent(r), notes = r.run.notes.filter((n) => /spectra/.test(n));
  queueMicrotask(paintProof);
  const [tone, sign] = MARK[p?.word] ?? [], limits = el('section', {}, el('h2', {}, 'What this cannot see'), el('p', { className: 'soft' }, e.cannot_see.replace('This cannot see a', 'A').replace(/\.$/, ''), '. Even is good evidence, not proof.'));
  return el('aside', { className: 'info', 'aria-label': 'Spectra of the selected peak' },
    p ? el('section', {}, el('p', { className: 'soft' }, `${peakName(p) ? `${peakName(p)}, ` : ''}${p.at_min.toFixed(3)} min`), el('h3', { className: 'verdict' }, SAYS[p.word]), el('span', { className: `mark ${tone}` }, el('span', { 'aria-hidden': 'true' }, `${sign} `), p.word),
      p.peak == null && el('p', { className: 'note' }, `The trace being measured shows no peak here. Only the spectra do.`),
      p.noise_percent != null && p.noise_percent < 50 && el('canvas', { id: 'proof-scale', className: 'scale', role: 'img', 'aria-label': `${fixed(p.mismatch_percent, 2)}% of the signal does not match the top of the peak. Noise alone would give ${fixed(p.noise_percent, 2)}%` }),
      el('p', { className: 'soft' }, p.why))
      : el('section', {}, e.peaks.length > 0 && el('h3', { className: 'verdict' }, tally(e.peaks)), el('p', { className: 'soft' }, e.peaks.length ? 'Select a peak to see its spectra at the front, the top and the tail over each other, and whether they agree.' : 'No peak stands clear of the noise in this run.')),
    p && el('section', {}, el('h2', {}, 'Front, top and tail, drawn to one height'), el('canvas', { id: 'proof', className: 'proof', role: 'img', 'aria-label': `Spectra at ${p.front.at_min.toFixed(3)}, ${p.at_min.toFixed(3)} and ${p.tail.at_min.toFixed(3)} minutes, each drawn to the same height` })),
    e.advice && el('section', {}, el('p', { className: 'note' }, e.advice)),
    limits,
    p && el('section', {}, el('h2', {}, 'How it was judged'), el('dl', { className: 'facts' }, [['Its spectrum tops at', p.tops_nm.length ? `${p.tops_nm.map(nmText).join(', ')} nm` : 'no wavelength'], ['Spectra across it', String(p.spectra)], ['Judged from', `${nmText(e.judged_nm[0])} to ${nmText(e.judged_nm[1])} nm`], ['Background line', `${p.background_min.map((v) => v.toFixed(3)).join(' to ')} min`], used && ['Taken away first', nameOf(used)]].filter(Boolean).flatMap(([k, v]) => [el('dt', {}, k), el('dd', {}, v)]))),
    el('section', {}, el('h2', {}, 'Spectra'), notes.map((n) => el('p', { className: 'note' }, n)), r.demo != null && el('p', { className: 'note' }, 'These are example spectra, like everything in the demo. Nobody measured them.'), el('dl', { className: 'facts' }, [['Taken', `${x.spectra.toLocaleString('en-US')} in ${fixed(x.to_min - x.from_min, 2)} min`], ['Wavelengths', `${x.wavelengths}, ${nmText(x.from_nm)} to ${nmText(x.to_nm)} nm`], ['Highest', `${short(x.highest, 4)} ${x.units}`, `${x.highest_at_min} min, ${nmText(x.highest_nm)} nm`], ['Noise', e.noise == null ? 'no quiet stretch' : `${short(e.noise, 3)} ${x.units}`]].flatMap(([k, v, title]) => [el('dt', {}, k), el('dd', { title }, v)]))));
}
function paintProof() {
  const r = now(), e = r?.run.spectra && evenOf(r), p = e && chosenPeak(e), c = colours(); if (!p) return;
  const tone = { Even: 'good', Uneven: 'warn', Mixed: 'bad' }[p.word], scale = $('#proof-scale'), proof = $('#proof'), set = (ctx, weight = 400) => { ctx.font = `${weight} 11px ${FONT}`; };
  if (scale) {
    const { ctx, w } = fitCanvas(scale), X = (v) => within((Math.log10(Math.max(v, 1e-3)) + 2) / 4, 0, 1) * w, y = 24; set(ctx);
    ctx.fillStyle = c.grid; ctx.fillRect(0, y - 4, w, 8); ctx.fillStyle = c.plain; ctx.globalAlpha = 0.65; ctx.fillRect(0, y - 4, X(p.noise_percent), 8); ctx.globalAlpha = 1;
    ctx.fillStyle = c.soft; ctx.textBaseline = 'alphabetic'; ctx.textAlign = 'left'; ctx.fillText('noise', 0, y - 10);
    for (const v of [0.01, 0.1, 1, 10, 100]) { ctx.textAlign = v === 0.01 ? 'left' : v === 100 ? 'right' : 'center'; ctx.fillText(`${v}%`, X(v), y + 22); }
    ctx.beginPath(); ctx.arc(within(X(p.mismatch_percent), 8, w - 8), y, 8, 0, 7); ctx.fillStyle = c.card; ctx.fill(); ctx.beginPath(); ctx.arc(within(X(p.mismatch_percent), 8, w - 8), y, 6, 0, 7); ctx.fillStyle = getComputedStyle(document.documentElement).getPropertyValue(`--${tone ?? 'plain'}`); ctx.fill();
  }
  if (!proof) return;
  const { ctx, w, h } = fitCanvas(proof), [a, b] = e.judged_nm, all = r.run.spectra, j0 = columnOf(all, a), j1 = columnOf(all, b), X = (nm) => 1 + ((nm - a) / (b - a)) * (w - 2), base = h - 20;
  set(ctx); for (const t of ticks(a, b, w / 62)) { if (X(t) > w - 34 || X(t) < 8) continue; ctx.strokeStyle = c.grid; ctx.lineWidth = 1; ctx.beginPath(); ctx.moveTo(X(t), 24); ctx.lineTo(X(t), base); ctx.stroke(); ctx.fillStyle = c.soft; ctx.textAlign = 'center'; ctx.fillText(nmText(t), X(t), h - 4); }
  ctx.textAlign = 'right'; ctx.fillStyle = c.soft; ctx.fillText('nm', w, h - 4);
  let from = 0;
  for (const [name, at, dash, ink, thick] of [['front', p.front, [6, 4], c.focus, 2], ['tail', p.tail, [1.5, 3.5], c.focus, 2.2], ['top', p.top, [], c.ink, 2]]) {
    const y = at.values.slice(j0, j1 + 1), m = Math.max(1e-9, ...y);
    ctx.setLineDash(dash); ctx.lineCap = 'round'; ctx.lineJoin = 'round'; ctx.strokeStyle = ink; ctx.lineWidth = thick; ctx.beginPath(); y.forEach((v, k) => ctx.lineTo(X(nmOf(all, j0 + k)), base - 2 - within(v / m, -0.06, 1) * (base - 34))); ctx.stroke();
    ctx.beginPath(); ctx.moveTo(from + 1, 8); ctx.lineTo(from + 22, 8); ctx.stroke(); ctx.setLineDash([]); ctx.lineCap = 'butt'; ctx.textAlign = 'left'; ctx.fillStyle = c.ink; ctx.fillText(name, from + 28, 12); from += 28 + ctx.measureText(name).width + 18;
  }
}

// Figures ---------------------------------------------------------------

const PAPER = [960, 600];
function drawPaper(pen) {
  const r = now(), e = evenOf(r), chosen = chosenPeak(e) ?? null, [w, h] = PAPER;
  return drawSpectra(pen, w, h, { r, e, view: Look.view, nm: Look.nm, map: painting(r, Look.view, 1400, 600, false), dark: false, chosen, names: true, forPaper: true, trace: traceAt(r, Look.nm), spectrum: spectrumAt(r, e, chosen?.at_min ?? extent(r).highest_at_min) });
}
const spectraName = () => `${nameOf(now())}, spectra`;
function spectraSvg() { const pen = new SpectraPen(...PAPER); drawPaper(pen); return saveText(`${spectraName()}.svg`, pen.toString(), 'image/svg+xml'); }
async function spectraPng() {
  const [w, h] = PAPER, box = Object.assign(document.createElement('canvas'), { width: w * 3, height: h * 3 }), ctx = box.getContext('2d');
  ctx.fillStyle = '#fff'; ctx.fillRect(0, 0, box.width, box.height); ctx.scale(3, 3); drawPaper(ctx);
  const file = await new Promise((done) => box.toBlob(done, 'image/png'));
  return saveText(`${spectraName()}.png`, new Uint8Array(await file.arrayBuffer()), 'image/png');
}

// The picture on the empty first page, and how it comes to be when the app opens.
// It is a true one. Across is time, down is the way through the column. In a solvent that stays the same
// every compound moves at its own steady speed, so its way is a straight line. One dark band goes in at
// the top left, parts into colours, and each colour reaches the detector where its peak stands. A band
// spreads with the root of its way, so later peaks are lower and broader.
import { colourAt, fitCanvas, ink } from './plot.js';

const LASTS = 1500, SETTLES = 250, LIT = 0.32, FAINT = 0.09;
// When each compound comes out, how wide it is by then, and how high its peak stands. All between 0 and 1.
const BANDS = [[0.2, 0.0098, 0.93], [0.335, 0.0136, 0.7], [0.405, 0.0157, 0.4], [0.62, 0.0222, 0.5], [0.83, 0.0287, 0.25]];
const DEAD = 0.1; // What the column does not hold comes out here: a small dip and rise.

/** A peak that falls a little slower than it rose. */
const elution = (t, [c, s, a]) => { const u = (t - c) / s; return a * (u < 0 ? Math.exp(-0.5 * u * u) : 0.88 * Math.exp(-0.5 * (u / 1.08) ** 2) + 0.12 * Math.exp(-0.5 * (u / 2) ** 2)); };
/** The breath of a resting detector, in pixels: the same each time. */
const breath = (x) => 0.32 * Math.sin(x * 0.71) * Math.sin(x * 0.113 + 1) + 0.24 * Math.sin(x * 1.93 + 2) + 0.3 * Math.sin(x * 0.021);
const deadTime = (t) => { const u = (t - DEAD) / 0.0045; return 0.05 * u * Math.exp(-0.5 * u * u); };

// `began` and `last` are times, `frame` a frame asked for, `near` the peak under the pointer, `glow` and `ways` how far each is lit.
const ART = { shape: null, began: 0, over: false, frame: 0, last: 0, ways: 0, near: -1, glow: BANDS.map(() => 0), canvas: null, waited: false };
const calm = () => matchMedia('(prefers-reduced-motion: reduce)').matches;

/** Every line of the picture for one size. They are worked out once, and a frame only shows more of them. */
function shapeOf(w, h) {
  if (ART.shape?.w === w && ART.shape.h === h) return ART.shape;
  const base = h - Math.max(8, Math.ceil(0.04 * h)), high = base - 10, x0 = Math.round(0.02 * w), wide = w - x0 - 7, x = (t) => x0 + t * wide, t = (px) => (px - x0) / wide;
  const fills = BANDS.map((b) => { const p = new Path2D(); p.moveTo(0, base); for (let px = 0; px <= w; px++) p.lineTo(px, base - high * elution(t(px), b)); p.lineTo(w, base); p.closePath(); return p; });
  const trace = new Path2D(), at = (px) => base - high * (BANDS.reduce((v, b) => v + elution(t(px), b), 0) + deadTime(t(px))) - breath(px);
  for (let px = 0; px <= w; px += 0.5) trace.lineTo(px, at(px));
  // The way of a band from the top left to its peak. Its width grows with the root of the way behind it. Eight
  // of them, one inside the other, make it dense in the middle and thin at the edge.
  const steps = Array.from({ length: 41 }, (_, i) => (i / 40) ** 2), back = [...steps].reverse();
  const paths = BANDS.map(([c, s]) => [2.6, 2.25, 1.95, 1.68, 1.42, 1.16, 0.88, 0.55].map((d) => { const p = new Path2D(), side = (d) => (k) => p.lineTo(x(c * k + d * s * Math.sqrt(k)), base - high * (1 - k)); steps.forEach(side(d)); back.forEach(side(-d)); p.closePath(); return p; }));
  return (ART.shape = { w, h, base, high, x, t, fills, trace, at, paths });
}

/** Draws the picture as it is at `now` of its own time, 1 when the run is over. `lit` is how much the ways show. */
function drawArt(art, now, lit) {
  const { ctx, w, h } = fitCanvas(art), s = shapeOf(w, h), dark = document.documentElement.dataset.theme === 'dark', pen = s.x(now), mix = dark ? 'screen' : 'multiply', card = ink('card');
  if (now < 1) { ctx.fillStyle = ink('line'); ctx.fillRect(pen, s.base - 0.5, w - pen, 1); }
  ctx.save(); ctx.beginPath(); ctx.rect(0, 0, now < 1 ? pen : w, h); ctx.clip();
  ctx.globalCompositeOperation = mix;
  s.paths.forEach((nest, i) => { ctx.globalAlpha = Math.max(lit, LIT * ART.glow[i], LIT * ART.ways) * 0.3; ctx.fillStyle = colourAt(i); for (const p of nest) ctx.fill(p); });
  // The peaks stand in front of the ways.
  ctx.globalCompositeOperation = 'source-over'; ctx.globalAlpha = 0.86; ctx.fillStyle = card; for (const p of s.fills) ctx.fill(p);
  ctx.globalCompositeOperation = mix;
  s.fills.forEach((p, i) => { ctx.globalAlpha = (dark ? 0.6 : 0.46) + 0.3 * ART.glow[i]; ctx.fillStyle = colourAt(i); ctx.fill(p); });
  ctx.restore();
  if (now < 1 || lit > FAINT) drawColumn(ctx, s, now, now < 1 ? 1 : (lit - FAINT) / (LIT - FAINT), mix, card);
  ctx.save(); ctx.beginPath(); ctx.rect(0, 0, now < 1 ? pen : w, h); ctx.clip(); ctx.strokeStyle = ink('ink'); ctx.lineWidth = 1.8; ctx.lineJoin = 'round'; ctx.stroke(s.trace); ctx.restore();
  if (now < 1) { ctx.fillStyle = ink('ink'); ctx.beginPath(); ctx.arc(pen, s.at(pen), 3, 0, 7); ctx.fill(); }
}

/** The column, with the bands where they are by now. */
function drawColumn(ctx, s, now, fade, mix, card) {
  const pen = s.x(now), top = s.base - s.high; ctx.save();
  ctx.globalAlpha = fade; ctx.fillStyle = card; ctx.strokeStyle = ink('axis'); ctx.lineWidth = 1; ctx.beginPath(); ctx.roundRect(pen - 5, top - 6, 10, s.high + 6, 5); ctx.fill(); ctx.stroke();
  if (now < 1) {
    ctx.beginPath(); ctx.roundRect(pen - 3.5, top - 4.5, 7, s.high + 3, 3.5); ctx.clip(); ctx.globalCompositeOperation = mix;
    BANDS.forEach(([c, width], i) => { const k = now / c, tall = Math.max(3.5, (1.7 * width * s.high * Math.sqrt(k)) / c); if (k < 1.2) { ctx.globalAlpha = 0.9; ctx.fillStyle = colourAt(i); ctx.fillRect(pen - 5, top + k * s.high - tall, 10, 2 * tall); } });
  }
  ctx.restore();
}

function stepArt(time) {
  ART.frame = 0; const art = document.querySelector('#art'); if (!art) { endOpening(); return; }
  // It begins with the first frame that anybody can see: a window may still be hidden when its page is ready.
  if (!ART.began) { ART.began = time; if (!ART.over) document.documentElement.classList.add('opening'); }
  const since = time - (ART.last || time), by = Math.min(50, since) / 110; ART.last = time;
  // A computer that is still busy starting the app may hold one frame for long. That once, the picture waits too.
  if (since > 100 && !ART.waited) { ART.waited = true; ART.began += since - 17; }
  // What the pointer asks for comes and goes softly.
  const want = document.body.classList.contains('drop') ? 1 : 0, soft = calm() ? 1 : 1 - Math.exp(-by); let moving = false;
  const toward = (v, to) => { const n = v + (to - v) * soft; if (Math.abs(to - n) < 0.01) return to; moving = true; return n; };
  ART.ways = toward(ART.ways, want); ART.glow = ART.glow.map((g, i) => toward(g, i === ART.near ? 1 : 0));
  const gone = ART.over ? Infinity : time - ART.began;
  if (gone >= LASTS + SETTLES) endOpening();
  drawArt(art, Math.min(1, gone / LASTS), ART.over ? FAINT : LIT - (LIT - FAINT) * Math.max(0, (gone - LASTS) / SETTLES));
  if (!ART.over || moving) wakeArt(); else ART.last = 0;
}
const wakeArt = () => { ART.frame ||= requestAnimationFrame(stepArt); };

/** Ends the opening at once. The first touch of the person does this, and goes on to do what it was meant to. */
function endOpening() { if (ART.over) return; ART.over = true; document.documentElement.classList.remove('opening'); for (const e of TOUCH) removeEventListener(e, endOpening, true); wakeArt(); }
const TOUCH = ['pointerdown', 'keydown', 'wheel', 'dragenter'];

/** Paints the picture. The first time it plays, once for as long as the app is open. */
export function sketch(art) {
  if (!ART.over && !ART.began && !ART.frame) {
    if (calm() || location.hash === '#demo') ART.over = true;
    else for (const e of TOUCH) addEventListener(e, endOpening, { capture: true, passive: true });
  }
  if (ART.canvas !== art) {
    ART.canvas = art; ART.near = -1; ART.glow = BANDS.map(() => 0);
    art.addEventListener('pointermove', (e) => { const box = art.getBoundingClientRect(), t = shapeOf(box.width, box.height).t(e.clientX - box.left), tall = BANDS.map((b) => elution(t, b)), i = tall.indexOf(Math.max(...tall)), now = tall[i] > 0.02 ? i : -1; if (now !== ART.near) { ART.near = now; wakeArt(); } });
    art.addEventListener('pointerleave', () => { ART.near = -1; wakeArt(); });
  }
  if (ART.over) drawArt(art, 1, FAINT); else wakeArt();
}
// A file held over the page: the picture shows the way in.
for (const e of ['dragover', 'dragleave', 'drop']) addEventListener(e, () => { if (document.querySelector('#art')) wakeArt(); });

/** The picture as a run that can be played: hold.js asks for it. */
export function score(art) {
  const box = art.getBoundingClientRect(), s = shapeOf(box.width, box.height), N = 1500, values = Array.from({ length: N + 1 }, (_, i) => BANDS.reduce((v, b) => v + elution(i / N, b), 0));
  return {
    title: 'Five peaks', signal: { start_min: 0, step_min: 1 / N, values }, view: { x0: 0, x1: 1, y0: 0, y1: 1 }, colour: (i) => colourAt(i),
    peaks: BANDS.map(([c, w, h]) => ({ retention_min: c, start_min: c - 4 * w, end_min: c + 5 * w, height: h, width_half_min: 2.355 * w, baseline: [0, 0] })),
    place: { pad: { l: s.x(0), t: s.base - s.high, b: 0 }, iw: s.x(1) - s.x(0), ih: s.high, x: s.x, t: s.t, y: (v) => s.base - v * s.high },
  };
}

// Diode-array spectra: the whole run as a map of time and wavelength, the trace at one wavelength
// above it, the spectrum at one moment beside it, and whether each peak keeps one spectrum.
// What is shown, said and done is decided in Blood (apps/page/spectra*.blood). Here is what only a
// browser has: events, timers, canvases, the points of a picture, and files to save.
import { blood, bloodDraws } from './blood.js';
import { call } from './engine.js';
import { $, el, grow, menu, say, toast } from './view.js';
import { SvgPen, colours, fitCanvas, ink } from './plot.js';
import { S, change, now, saveText, setTrace, show } from './work.js';
import { render } from './app.js';
import { askRuns } from './acts.js';

/** Gives a run the wavelengths it should have beside its own signals, and only those. Every opened file comes through here, before the tools are there. */
export function fitBands(r) {
  const want = JSON.stringify(r.bands ?? []);
  if (!r.run.spectra || want === (r.fitted ?? '[]')) return;
  const { first, signals } = call('bands', { run: r.run.id, bands: r.bands });
  r.run.signals = [...r.run.signals.slice(0, first), ...signals.map((s) => ({ ...s, vendor: [] }))];
  if (r.floors) for (const k of Object.keys(r.floors)) if (+k >= first) delete r.floors[k];
  r.fitted = want;
}

// Asking Blood ----------------------------------------------------------

// What is being looked at. None of it changes a result, so none of it is saved. Blood reads it and says what it is next.
let Look = { run: null, nm: null, width: 4, view: null, t: null, wave: null, blank: 'auto', alone: null, drag: null, seen: null, full: null, moving: false };
// What Blood is shown of the runs for these screens, once for each state.
let shownFor, showing = 0;
export const spectraMark = () => { if (shownFor !== S.out) { shownFor = S.out; showing++; } return showing; };
const spectraFacts = (r) => ({ file: r.run.file, spectra: r.run.spectra ?? null, demo: r.demo ?? null, bands: r.bands ?? [], trace: r.trace, own: r.run.signals.length - (r.bands?.length ?? 0), band: r.signal.band ?? null, said: r.signal.name, kept: r.kept, notes: r.run.notes.filter((n) => /spectra/.test(n)), edits: r.edits, reference: r.reference ?? null, acquired: r.run.acquired ?? null, floor: r.floor });
const showsRuns = () => askRuns('deed', 'spectraSee', [{ mark: spectraMark(), runs: S.runs.map(spectraFacts) }], null);
/** Puts a question until it is answered. Blood reads the engine's answers where they stand and names those it misses, or wants to see the runs. `page` builds the page behind the question anew where its answer went with an engine that stopped. */
export function untilKnown(question, page) {
  for (let round = 0; round < 9; round++) {
    const said = question();
    if (!said?.needs) return said;
    for (const [op, params] of said.needs) if (op === 'page') page(); else if (op) call(op, params); else showsRuns();
  }
  throw new Error('The spectra of this run could not be read');
}
/** Has Blood settle what a page that compares runs looks at, and build it. What the engine refuses is told to Blood, which says it on the page. `memo` is what only the building needs. */
export function builtWith(name, look, memo) {
  for (let round = 0, failed = []; round < 9; round++) {
    const said = askRuns(name, spectraMark(), look, { ...memo, failed });
    Object.assign(memo, said.memo); if (!said.needs) return said;
    for (const [op, params] of said.needs) if (!op) showsRuns(); else try { call(op, params); } catch (e) { failed.push([params, e.message]); }
  }
  throw new Error('These runs could not be compared');
}
const asksSpectra = (what, ...more) => untilKnown(() => askRuns(`spectra${what}`, spectraMark(), Look, ...more));

/** Has Blood say what a use of the page does, and does it. Nothing comes back where there is nothing to do. */
export function spectraUses(what, ...more) {
  if (what === 'Figure') { menu($('.stage .corner').lastChild, [['Save as PNG', spectraPng, 'for slides'], ['Save as SVG', spectraSvg, 'for papers']]); return null; }
  const a = asksSpectra(what, shape, ...more); if (!a) return null;
  Look = a.look;
  if ('peak' in a) { S.peak = a.peak; if (a.last != null) S.last = a.last; }
  if (a.say) say(a.say);
  if (a.tell) tellWave(a.tell);
  if (a.later) laterSpectra();
  if (a.change) { if (change(a.change, a.detail, () => a.steps.forEach(stepBands)) && a.toast) toast(a.toast); } else if (a.toast) toast(a.toast);
  if (a.render) render();
  return a;
}
/** One run gets a signal out of its spectra, or loses one. */
function stepBands({ run, to, leave, ...kept }) {
  const r = S.runs[run]; if (leave) setTrace(r, 0);
  Object.assign(r, kept);
  if (to == null) show(r); else { fitBands(r); setTrace(r, to); }
}
/** Brings the words on the page along without building it anew. */
function tellWave({ nm, text, use, off }) { const g = $('#wave'); if (g) { g.setAttribute('aria-valuenow', nm); g.setAttribute('aria-valuetext', `${text} nm`); g.firstChild.data = text; } const box = $('#wave-box'); if (box && document.activeElement !== box) box.value = text; const b = $('#wave-use'); if (b) Object.assign(b, { disabled: off, textContent: use }); }

// Pictures and pens -----------------------------------------------------

const shades = {}, paintings = new Map();
/** The map as a bitmap: asked of the engine and coloured once, then only copied. Blood says which shade begins where. */
function painting(picture, view, dark) {
  const key = JSON.stringify([picture, view, dark]), kept = paintings.get(key); if (kept) return kept;
  const w = picture.width, h = picture.height, p = call('picture', { ...picture, from_min: view[0], to_min: view[1], level: true });
  const most = view[0] === Look.full[0] && view[1] === Look.full[1] ? p.highest : painting({ ...picture, width: 400, height: 200 }, Look.full, dark).most, { soft, steps, rows } = asksSpectra('Tints', p.lowest, p.highest, most, p.from_nm, p.to_nm, h);
  const cells = atob(p.cells), table = (shades[dark] ??= Uint32Array.from(blood('spectraShades', dark))), box = Object.assign(document.createElement('canvas'), { width: w, height: h }), pen = box.getContext('2d'), img = pen.createImageData(w, h), px = new Uint32Array(img.data.buffer);
  const deep = new Uint8Array(65536); steps.forEach((from, k) => deep.fill(k, from));
  for (let j = 0, i = 0; j < h; j++) for (let k = 0, row = rows[j]; k < w; k++, i++) px[i] = table[row + deep[cells.charCodeAt(2 * i) | (cells.charCodeAt(2 * i + 1) << 8)]];
  pen.putImageData(img, 0, 0);
  const made = { box, view, most, soft };
  if (paintings.size > 12) paintings.delete(paintings.keys().next().value);
  paintings.set(key, made);
  return made;
}

/** Lets a pen fill with what Blood writes as JSON: a line and the colours along it, or an empty list for the picture of the map. */
function blending(ctx, box, draw) {
  const blends = new Map(), own = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(ctx), 'fillStyle'), filled = ctx.fillRect;
  let held = ctx.fillStyle, picture = false;
  const blend = (text) => { const [x0, y0, x1, y1, ...stops] = JSON.parse(text), g = ctx.createLinearGradient(x0, y0, x1, y1); stops.forEach(([at, colour]) => g.addColorStop(at, colour)); blends.set(text, g); return g; };
  Object.defineProperty(ctx, 'fillStyle', { configurable: true, get: () => held, set: (v) => { picture = v === '[]'; if (picture) return; held = v[0] === '[' ? blends.get(v) ?? blend(v) : v; own?.set.call(ctx, held); } });
  ctx.fillRect = (x, y, w, h) => { if (!picture) return filled.call(ctx, x, y, w, h); ctx.imageSmoothingEnabled = true; return ctx.drawImage(box, x, y, w, h); };
  try { return draw(); } finally { delete ctx.fillRect; delete ctx.fillStyle; ctx.fillStyle = held; }
}
const drawsSpectra = (ctx, what, w, h, inks, more, box) => blending(ctx, box, () => untilKnown(() => bloodDraws(ctx, `spectra${what}`, spectraMark(), Look, w, h, inks, more)));
export const spectraInks = (dark, forPaper) => ({ ...colours(forPaper), good: ink('good'), warn: ink('warn'), dark });

/** The pen for vector files, with the two things this page needs beyond the main chart. */
class SpectraPen extends SvgPen {
  createLinearGradient(x0, y0, x1, y1) {
    const id = `blend${++blends}`, stops = [], out = this.out; let told = false;
    return { addColorStop: (at, colour) => stops.push(`<stop offset="${at.toFixed(4)}" stop-color="${colour}"/>`), toString() { if (!told) { told = true; out.push(`<linearGradient id="${id}" gradientUnits="userSpaceOnUse" x1="${x0.toFixed(2)}" y1="${y0.toFixed(2)}" x2="${x1.toFixed(2)}" y2="${y1.toFixed(2)}">${stops.join('')}</linearGradient>`); } return `url(#${id})`; } };
  }
  drawImage(box, x, y, w, h) { this.out.push(`<image x="${x.toFixed(2)}" y="${y.toFixed(2)}" width="${w.toFixed(2)}" height="${h.toFixed(2)}" preserveAspectRatio="none" href="${box.toDataURL('image/png')}"/>`); }
}
let blends = 0;

// On screen -------------------------------------------------------------

let still = null, stillKey = '', shape = null, mapDue = 0, sharpen = 0, lastMap = null, wheelEnd = 0;
const laterSpectra = () => { if (!mapDue) mapDue = requestAnimationFrame(() => { mapDue = 0; paintSpectra(); }); };
/** Everything that stays while the pointer moves is painted once and then copied. */
function paintSpectra() {
  const canvas = $('#spectra'); if (!canvas || !now()?.run.spectra) return;
  bindSpectra(canvas);
  const dark = document.documentElement.dataset.theme === 'dark', { ctx, w, h } = fitCanvas(canvas), ratio = canvas.width / w;
  if (w < 50 || h < 50) return;
  const board = asksSpectra('Board', w, h, dark), inks = spectraInks(dark);
  // A new stretch of time is only asked for once the zooming rests.
  if (board.want !== lastMap?.want) {
    if (Look.moving && lastMap?.same === board.same) { clearTimeout(sharpen); sharpen = setTimeout(() => { Look.moving = false; laterSpectra(); }, 90); }
    else lastMap = { ...painting(board.picture, Look.view, dark), want: board.want, same: board.same };
  }
  // The turn is in the key because the names on the map change with the method.
  const { box, view, most, soft } = lastMap, key = [lastMap.want, board.still, canvas.width, canvas.height, S.turn].join();
  if (key !== stillKey) {
    still ??= document.createElement('canvas'); Object.assign(still, { width: canvas.width, height: canvas.height });
    const pen = still.getContext('2d'); pen.setTransform(ratio, 0, 0, ratio, 0, 0);
    const made = drawsSpectra(pen, 'Map', w, h, inks, { view, most, soft }, box);
    shape = made.shape; still.grip = made.grip; stillKey = key;
  }
  ctx.setTransform(1, 0, 0, 1, 0, 0); ctx.drawImage(still, 0, 0); ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
  const grip = $('#wave'); if (grip) grip.style.cssText = still.grip;
  if (board.over) drawsSpectra(ctx, 'Over', w, h, inks, shape);
  if (board.over || Look.drag?.box) drawsSpectra(ctx, 'WordsOver', w, h, inks, shape);
}

function bindSpectra(canvas) {
  if (canvas.bound) return;
  canvas.bound = true;
  const spot = (e) => { const b = canvas.getBoundingClientRect(); return [e.clientX - b.left, e.clientY - b.top]; };
  const on = (name, does, more) => canvas.addEventListener(name, (e) => { if (shape) does(e); }, more);
  on('pointerdown', (e) => { if (!e.button && spectraUses('Down', ...spot(e), e.pointerType === 'touch')) { canvas.setPointerCapture(e.pointerId); canvas.focus({ preventScroll: true }); } });
  on('pointermove', (e) => { const { cursor } = spectraUses('Move', ...spot(e)); if (cursor) canvas.style.cursor = cursor; });
  on('pointerup', (e) => { spectraUses('Up', ...spot(e)); });
  on('pointercancel', () => { spectraUses('Out', true); });
  on('pointerleave', () => { spectraUses('Out', false, false); });
  on('blur', () => { spectraUses('Out', false, true); });
  on('dblclick', (e) => { spectraUses('Twice', ...spot(e)); });
  on('wheel', (e) => { if (!spectraUses('Wheel', ...spot(e), e.deltaY || e.deltaX)) return; e.preventDefault(); clearTimeout(wheelEnd); wheelEnd = setTimeout(render, 160); }, { passive: false });
  on('keydown', (e) => { if (!(e.metaKey || e.ctrlKey || e.altKey) && spectraUses('Key', e.key, e.shiftKey)) e.preventDefault(); });
}
function bindGrip(g) {
  if (!g || g.bound) return;
  g.bound = true;
  g.addEventListener('pointerdown', (e) => { e.preventDefault(); g.focus(); g.setPointerCapture(e.pointerId); g.held = true; });
  g.addEventListener('pointermove', (e) => { if (g.held) spectraUses('Grip', e.clientY - $('#spectra').getBoundingClientRect().top); });
  for (const end of ['pointerup', 'pointercancel']) g.addEventListener(end, () => { if (g.held) { g.held = false; render(); } });
  g.addEventListener('keydown', (e) => { if (spectraUses('GripKey', e.key, e.shiftKey)) e.preventDefault(); });
}
addEventListener('resize', laterSpectra);

// The page --------------------------------------------------------------

/** What Blood builds for the page or the side, once it has settled what to look at. */
function settledOn(what) { const { look, tree } = asksSpectra(what); Look = look; return grow(tree); }
export const spectraPage = () => extraPage(() => {
  if (!now().run.spectra) return grow(askRuns('spectraNone'));
  const made = settledOn('Page');
  queueMicrotask(() => { bindGrip($('#wave')); paintSpectra(); });
  return made;
});
/** Beside the map: what the chosen peak is said to be, why, and what that does not cover. */
export function spectraSide() {
  if (!now().run.spectra || extraPage(() => null)) return el('aside', { className: 'info' });
  queueMicrotask(paintProof);
  return settledOn('Side');
}
function paintProof() {
  if (!now()?.run.spectra) return;
  for (const [id, what] of [['#proof-scale', 'Scale'], ['#proof', 'Proof']]) { const canvas = $(id); if (canvas) { const { ctx, w, h } = fitCanvas(canvas); drawsSpectra(ctx, what, w, h, spectraInks()); } }
}

// Figures ---------------------------------------------------------------

const PAPER = [960, 600];
function drawPaper(pen) {
  const { picture } = asksSpectra('Board', ...PAPER, false), { box, view, most, soft } = painting({ ...picture, width: 1400, height: 600 }, Look.view, false);
  drawsSpectra(pen, 'Map', ...PAPER, spectraInks(false, true), { view, most, soft, paper: true }, box);
}
function spectraSvg() { const pen = new SpectraPen(...PAPER); drawPaper(pen); return saveText(`${asksSpectra('Paper')}.svg`, pen.toString(), 'image/svg+xml'); }
async function spectraPng() {
  const [w, h] = PAPER, box = Object.assign(document.createElement('canvas'), { width: w * 3, height: h * 3 }), ctx = box.getContext('2d');
  ctx.fillStyle = '#fff'; ctx.fillRect(0, 0, box.width, box.height); ctx.scale(3, 3); drawPaper(ctx);
  const file = await new Promise((done) => box.toBlob(done, 'image/png'));
  return saveText(`${asksSpectra('Paper')}.png`, new Uint8Array(await file.arrayBuffer()), 'image/png');
}

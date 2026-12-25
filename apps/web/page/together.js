// Many runs side by side: every run a strip in one picture, and colour only where one departs from the rest.
// What is compared, said and drawn is decided in Blood (apps/page/together*.blood). Here is what only a browser has:
// events, two canvases, the points of the strips, a menu and a box.
import { bloodDraws } from './blood.js';
import { $, grow, menu, morph, overlay, say } from './view.js';
import { fitCanvas } from './plot.js';
import { heightFor } from './chart.js';
import { S, change, copyTable, now, redo, result, saveTable, undo } from './work.js';
import { builtWith, spectraInks, spectraMark, untilKnown } from './spectra.js';
import { askRuns } from './acts.js';
import { go, render } from './app.js';

// What is on this page and nowhere else. Nothing here changes a result. Blood reads it and says what it is next.
let Many = { at: null, lined: true, part: 'Picture', odd: false, group: '', x: null, hover: null, drag: null, measure: 'area', every: false, problem: null, turn: 0, on: [] };
// What the answer on screen was asked with. Where the picture put things, the points of its strips, and the open box.
const manyMemo = { key: '' };
let manyShape = null, manySheet = null, manyBox = null;
const roomNow = () => [innerWidth, innerHeight];

const buildTogether = () => { const { look, tree } = builtWith('togetherPage', Many, Object.assign(manyMemo, { room: roomNow(), undo: S.past.length > 0, redo: S.next.length > 0 })); Many = look; return tree; };
export function togetherPage() { const tree = buildTogether(); requestAnimationFrame(paintTogether); return grow(tree); }

/** Has Blood say what a use of the page does, and does it. Nothing comes back where there is nothing to do. */
export function togetherUses(what, ...more) {
  const a = untilKnown(() => askRuns(`together${what}`, spectraMark(), Many, manyShape, ...more), buildTogether); if (!a) return null;
  Many = a.look;
  if ('at' in a) S.at = a.at;
  if ('turn' in a) turnedTo(a);
  if ('back' in a) (a.back ? undo : redo)();
  if (a.review) { const { at, peak, x0, x1 } = a.review; Object.assign(S, { at, mode: 'One', peak }); S.view = { x0, x1, ...heightFor(now().signal, x0, x1, result()) }; go('Review'); }
  if (a.menu) menu($(more[0] === 'link' ? '.tg-says .link' : '.bar [aria-haspopup=menu]'), a.menu.map(([text, note, ...use]) => [text, () => togetherUses(...use), note]));
  if (a.box) { const box = grow(a.box); manyBox = { box, shut: overlay(box) }; }
  if (a.tell) morph(manyBox.box, grow(a.tell));
  if (a.shut) manyBox.shut();
  if (a.change) change(a.change, a.detail, () => S.runs.forEach((r, i) => { r.reference = a.marks[i]; }));
  if (a.save) saveTable(a.save, a.named);
  if (a.copy) copyTable(a.copy);
  if (a.later) paintManySoon();
  if (a.render) render();
  return a;
}
/** Another run comes under the lens. Only what depends on it is drawn again. */
function turnedTo({ turn, side, say: words }) {
  S.at = turn;
  const was = $('#tg-side'), c = $('#together'), box = $('.page'); if (was) morph(was, grow(side));
  paintTogether(); say(words);
  const row = c && manyShape?.[6].find(([id]) => id === turn); if (!row) return;
  const a = c.getBoundingClientRect().top + row[1], b = box.getBoundingClientRect();
  if (a < b.top || a + row[2] > Math.min(b.bottom, innerHeight)) box.scrollBy(0, a - b.top - 60);
}

function paintTogether() {
  const canvas = $('#together');
  if (!canvas || S.tab !== 'Together') return;
  bindTogether(canvas);
  const { ctx, w, h } = fitCanvas(canvas), inks = spectraInks(document.documentElement.dataset.theme === 'dark'), asks = (question) => untilKnown(question, buildTogether);
  // The strips are points, which a drawing of strokes cannot hold. They come once and are then only copied.
  const s = asks(() => askRuns('togetherStrips', spectraMark(), Many, w, devicePixelRatio || 1, roomNow(), inks, manySheet?.key ?? ''));
  if (s.points != null) {
    const img = new ImageData(s.cols, s.runs), px = new Uint32Array(img.data.buffer), sheet = new OffscreenCanvas(s.cols, s.runs);
    for (let i = 0; i < px.length; i++) { const v = s.points.charCodeAt(i) - 256; px[i] = s.tints[v >> 8] | ((v & 255) << 24); }
    sheet.getContext('2d').putImageData(img, 0, 0); manySheet = { key: s.key, sheet };
  }
  ctx.imageSmoothingEnabled = false;
  for (const [i, y, high, alpha, on] of s.rows) {
    ctx.globalAlpha = alpha; ctx.drawImage(manySheet.sheet, 0, i, s.cols, 1, s.left, y, s.wide, high); ctx.globalAlpha = 1;
    if (on) { ctx.strokeStyle = inks.axis; ctx.lineWidth = 1; ctx.strokeRect(s.left - 0.5, y - 0.5, s.wide + 1, on); }
  }
  manyShape = asks(() => bloodDraws(ctx, 'togetherPicture', spectraMark(), Many, w, h, inks, roomNow()));
  const drift = $('#tg-drift'); if (!drift) return;
  const d = fitCanvas(drift); asks(() => bloodDraws(d.ctx, 'togetherDrift', spectraMark(), Many, d.w, d.h, inks));
}
let manyWaits = false;
const paintManySoon = () => { if (manyWaits) return; manyWaits = true; requestAnimationFrame(() => { manyWaits = false; paintTogether(); }); };
addEventListener('resize', () => { const c = $('#together'); if (c && S.tab === 'Together') c.style.height = `${togetherUses('Size', roomNow()).tall}px`; });

function bindTogether(canvas) {
  if (canvas.bound) return;
  canvas.bound = true;
  const uses = (what, e) => { const b = canvas.getBoundingClientRect(); return togetherUses(what, e.clientX - b.left, e.clientY - b.top, e.button); }, on = (name, does) => canvas.addEventListener(name, does);
  on('pointerdown', (e) => { if (uses('Down', e)) canvas.setPointerCapture(e.pointerId); });
  on('pointermove', (e) => { canvas.style.cursor = uses('Move', e).cursor; });
  on('pointerup', (e) => { uses('Up', e); });
  on('pointercancel', () => { togetherUses('Cancel'); });
  on('pointerleave', () => { togetherUses('Leave'); });
  on('dblclick', () => { togetherUses('Twice'); });
}
addEventListener('keydown', (e) => {
  if (S.tab !== 'Together' || !$('#together') || $('.veil') || e.metaKey || e.ctrlKey || e.altKey || !/^(BODY|CANVAS)$/.test(document.activeElement?.tagName ?? 'BODY') || !/^(Arrow|Page|Home|End|Enter|Escape)/.test(e.key)) return;
  if (togetherUses('Key', e.key)?.stop) e.preventDefault();
});

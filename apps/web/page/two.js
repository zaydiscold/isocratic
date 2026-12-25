// Two runs against each other: the reference above the line, the other run below it, and one row for every peak.
// What is compared, said and drawn is decided in Blood (apps/page/two*.blood). Here is what only a browser has:
// events, the canvas, a menu, and the example pairs the engine names.
import { bloodDraws } from './blood.js';
import { awake, call } from './engine.js';
import { $, grow, menu, say } from './view.js';
import { fitCanvas } from './plot.js';
import { S, copyTable, engineHere, openTwo, saveTable } from './work.js';
import { builtWith, spectraInks, spectraMark, untilKnown } from './spectra.js';
import { askRuns } from './acts.js';
import { render } from './app.js';

// What is on this page and nowhere else. Nothing here changes a result. Blood reads it and says what it is next.
let Duo = { a: null, b: null, over: 5, lined: true, sized: true, way: 'Mirrored', high: null, x: null, at: null, hover: null, drag: null, problem: null, all: true, pair: '' };
// What the answer on screen was asked with, and how the times of two runs lie on each other. And where the picture put things.
const duoMemo = { key: '', axis: {} };
let duoShape = null, pairList = null;
export const pairNames = () => (pairList ??= awake() ? call('two_demos') : null) ?? [];
export const openPair = (name) => { duoMemo.axis = {}; Object.assign(Duo, { a: null, b: null, x: null, at: null, high: null, over: 5 }); return openTwo(name); };
export const pairMenu = async ({ currentTarget }) => { await engineHere(); menu(currentTarget, pairNames().map((d) => [d.name, () => openPair(d.name)])); };

const buildTwo = () => { const { look, tree } = builtWith('twoPage', Duo, duoMemo); Duo = look; return tree; };
export function twoPage() { const tree = buildTwo(); requestAnimationFrame(paintTwo); return grow(tree); }

/** Has Blood say what a use of the page does, and does it. Nothing comes back where there is nothing to do. */
export function twoUses(what, ...more) {
  const a = untilKnown(() => askRuns(`two${what}`, spectraMark(), Duo, duoShape, ...more), buildTwo); if (!a) return null;
  Duo = a.look;
  if ('at' in a) S.at = a.at;
  if (a.say) say(a.say);
  if (a.save) saveTable(a.save, 'two runs compared');
  if (a.copy) copyTable(a.copy);
  if (a.later) paintTwoSoon();
  if (a.render) render();
  return a;
}

function paintTwo() {
  const canvas = $('#two');
  if (!canvas || S.tab !== 'Compare') return;
  bindTwo(canvas);
  const { ctx, w, h } = fitCanvas(canvas), inks = spectraInks(document.documentElement.dataset.theme === 'dark');
  duoShape = untilKnown(() => bloodDraws(ctx, 'twoPicture', spectraMark(), Duo, w, h, inks), buildTwo);
}
let twoWaits = false;
const paintTwoSoon = () => { if (twoWaits) return; twoWaits = true; requestAnimationFrame(() => { twoWaits = false; paintTwo(); }); };
addEventListener('resize', paintTwoSoon);

function bindTwo(canvas) {
  if (canvas.bound) return;
  canvas.bound = true;
  const place = (e) => e.clientX - canvas.getBoundingClientRect().left, on = (name, does) => canvas.addEventListener(name, does);
  on('pointerdown', (e) => { if (e.button) return; twoUses('Down', place(e)); canvas.setPointerCapture(e.pointerId); });
  on('pointermove', (e) => { twoUses('Move', place(e)); });
  on('pointerup', (e) => { twoUses('Up', place(e), e.button); });
  on('pointercancel', () => { twoUses('Out', true); });
  on('pointerleave', () => { twoUses('Out', false); });
  on('dblclick', () => { twoUses('All'); });
}
addEventListener('keydown', (e) => {
  if (S.tab !== 'Compare' || !duoShape || $('.veil') || e.metaKey || e.ctrlKey || e.altKey || !/^(BODY|CANVAS)$/.test(document.activeElement?.tagName ?? 'BODY') || !/^(Escape|Arrow)/.test(e.key)) return;
  if (twoUses('Key', e.key)?.stop) e.preventDefault();
});

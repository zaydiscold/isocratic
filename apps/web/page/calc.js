// The Calculate page. It stands in Blood (docs/inside/calculate.md): here its questions go to the engine.
import { call } from './engine.js';
import { askRuns, bloodDoes } from './acts.js';
import { bloodDraws } from './blood.js';
import { $, all, el, grow } from './view.js';
import { colourAt, colours, fitCanvas, ink } from './plot.js';
import { S, asked, nameOf, result } from './work.js';

const C = { key: '', got: null, asked: null, file: {}, charts: [], made: [] };
// What a request only names, as it is large.
const calcHeld = {
  whole: asked, marks: (r) => Object.fromEntries(result(r).amounts.filter((a) => a.peak != null).map((a) => [a.compound, a.peak])), method: () => S.method, runs: () => S.runs.map(asked), out: () => S.out, project: () => [{ name: S.name, result: S.out }],
  times: ({ signal: s }) => Array.from(s.values, (_, i) => s.start_min + i * s.step_min), values: ({ signal: s }) => [...s.values], peaks: (r) => result(r).peaks,
  pairs: ({ signal: s }) => Array.from(s.values, (y, i) => [s.start_min + i * s.step_min, y]),
  traced: (r) => ({ name: nameOf(r), times: calcHeld.times(r), values: calcHeld.values(r), peaks: result(r).peaks, markers: calcHeld.marks(r), hand: r.edits ?? [] }),
};
const calcBytes = (file) => (!file ? undefined : file === C.file.name ? C.file.bytes : file.startsWith('base64:') ? Uint8Array.from(atob(file.slice(7)), (c) => c.charCodeAt(0)) : new TextEncoder().encode(file));
function calcAnswer({ op, params, more = [], stage, before = [], file, back }) {
  const real = (p) => JSON.parse(JSON.stringify(p), (k, v) => (v?.$ === 'id' ? v.run : v?.$ ? calcHeld[v.$](S.runs.find((r) => r.id === v.run)) : stage && /^(id|run)$/.test(k) && v > 0 ? C.made[v - 1]?.id ?? v : v));
  try {
    // The runs of an example stay open while it is on screen.
    if (C.stage !== (stage && op)) {
      C.made.forEach(({ id }) => call('close', { id })); C.made = stage ? call(stage).runs.map((r) => r.run) : []; C.stage = stage && op;
      for (const b of before) call(b.op, real(b.params));
    }
    C.asked = real(params);
    return { asked: back && C.asked, ok: call(op, C.asked, calcBytes(file)), more: more.map((p) => { try { return call(op, real(p)); } catch { return null; } }), runs: stage && C.made.map((r, i) => ({ id: r.id, n: i + 1, name: r.sample })) };
  } catch (e) { return { no: e.message }; }
}
const calcDoes = (words, target, got) => { bloodDoes(['calc', S.calc ?? {}, got, ...words], { target }); if (/open|back/.test(words[0])) scrollTo(0, 0); };
const wordsOf = (e) => { const at = e.target.closest('[data-do]'); return at && JSON.parse(at.dataset.do); };
function calcKey(e) {
  const [, table, r, c] = /^(calc-\d+-)(\d+)-(\d+)$/.exec(e.target.id) ?? [], { selectionStart: from, value, tagName } = e.target, side = tagName === 'INPUT' && { ArrowLeft: from === 0 && -1, ArrowRight: from === value.length && 1 }[e.key];
  const down = { Enter: 1, ArrowDown: tagName === 'INPUT' && 1, ArrowUp: tagName === 'INPUT' && -1 }[e.key], to = table && (down ? $(`#${table}${+r + down}-${c}`) : side && e.target.parentNode[side > 0 ? 'nextElementSibling' : 'previousElementSibling']?.firstElementChild);
  if (to) { e.preventDefault(); to.focus(); to.select?.(); }
}
function calcPaint() {
  const inks = { ...colours(), good: ink('good'), warn: ink('warn'), list: Array.from({ length: 8 }, (_, i) => colourAt(i)) };
  for (const i of all('[data-ink]')) i.style.setProperty('--c', inks.list[i.dataset.ink % 8]);
  C.charts.forEach((chart, i) => {
    const canvas = $(`#calc-chart-${i}`), tip = $(`#calc-tip-${i}`); if (!canvas) return;
    const { ctx, w, h } = fitCanvas(canvas), spots = bloodDraws(ctx, 'calcChart', w, h, chart, inks) ?? [];
    canvas.onpointerleave = () => { tip.hidden = true; };
    canvas.onpointermove = (e) => { const [x, y, text] = spots.reduce((a, b) => (Math.hypot(b[0] - e.offsetX, b[1] - e.offsetY) < Math.hypot(a[0] - e.offsetX, a[1] - e.offsetY) ? b : a), [1e9, 0]); tip.hidden = !(Math.hypot(x - e.offsetX, y - e.offsetY) < 26); tip.textContent = text; tip.style.cssText = `left:${Math.min(Math.max(x, 90), w - 90)}px;top:${y - 9}px`; };
  });
}
addEventListener('resize', calcPaint);
export function calcPage() {
  const state = S.calc ?? {}, signals = S.runs.map((r) => ({ signals: [r.signal, ...r.run.signals].map((s) => s.name), spectra: !!r.run.spectra })), want = askRuns('calcWant', state, signals), key = JSON.stringify([want, S.turn]);
  if (key !== C.key) Object.assign(C, { key, got: want && calcAnswer(want) });
  const { tree, charts } = askRuns('calcPage', state, C.got, signals);
  C.charts = charts; requestAnimationFrame(calcPaint);
  return el('div', {
    className: 'calc', onkeydown: calcKey,
    onclick: (e) => { const words = e.target.closest('button') && wordsOf(e); if (words) calcDoes(words, null, words[0] === 'request' ? C.asked : C.got); },
    oninput: async (e) => { const { files } = e.target, words = wordsOf(e); if (!files) return calcDoes(words, e.target); if (!files[0]) return; C.file = { name: files[0].name, bytes: new Uint8Array(await files[0].arrayBuffer()) }; C.key = ''; calcDoes(words, { value: C.file.name }); },
    onpaste: (e) => { const value = e.clipboardData.getData('text'), [what, ...at] = wordsOf(e) ?? []; if (what === 'cell' && /[\t\n]/.test(value)) { e.preventDefault(); calcDoes(['paste', ...at], { value }); } },
  }, grow(tree));
}

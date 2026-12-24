// Many runs side by side: every run a strip in one picture, and colour only where one departs from the rest.
import { call } from './engine.js';
import { clock, fixed, signed, size } from './names.js';
import { $, button, el, menu, morph, overlay, say, segments, select } from './view.js';
import { FONT, axisText, colours, fitCanvas, ink, ticks } from './plot.js';
import { heightFor } from './chart.js';
import { ROLE, S, change, copyTable, nameOf, redo, result, saveTable, undo } from './work.js';
import { go, render } from './app.js';

// What is on this page and nowhere else. Nothing here changes a result.
const T = { at: null, lined: true, part: 'Picture', odd: false, group: '', x: null, hover: null, drag: null, key: '', out: null, runs: [], map: null, measure: 'area', every: false };
/** What the runs are measured along. */
const counted = () => T.out?.measured_in ?? 'min';
const FEW = 5, LENS = 208, COLUMNS = 40;
// More than usual, and less. Told apart by colour-blind readers, on white and on the dark card.
export const MORE = { light: '#AB5809', dark: '#FE9C54' }, LESS = { light: '#0859AC', dark: '#6FADFD' };
export const themed = (pair) => pair[document.documentElement.dataset.theme === 'dark' ? 'dark' : 'light'];

// Comparing -------------------------------------------------------------

/** In the built-in demo the drinks and checks differ on purpose. The standards are the runs meant to be usual. */
const isDemo = () => S.runs.length > 0 && S.runs.every((r) => r.demo != null);
const pool = () => (isDemo() ? S.runs.filter((r) => r.role === 'standard' || r.role === 'blank') : S.runs);
/** The order in which the runs were injected, where every file says when. Else the order of the list. */
function injected(list = S.runs) {
  const times = list.map((r) => clock(r.run.acquired));
  if (times.some((t) => t == null) || new Set(times).size < times.length) return [list, false];
  return [list.map((r, i) => [times[i], r]).sort((a, b) => a[0] - b[0]).map((x) => x[1]), true];
}
const chosenOnes = () => pool().filter((r) => r.reference === true);
/** A name without its numbers, so that replicates and lots fall together. */
export const familyOf = (name) => name.replace(/\.\w{2,4}$/, '').split(/[\s_\-.,#()]+/).map((t) => t.replace(/\d+$/, '')).filter((t) => t && !/^\d/.test(t)).join(' ') || 'No name';

/** Compares only when something changed that the answer depends on. */
function compareAll() {
  const source = pool(), [runs, dated] = injected(source), chosen = chosenOnes();
  const params = { method: { integration: S.method.integration }, runs: runs.map((r) => ({ id: r.id, signal: r.trace, role: r.role, sample: nameOf(r), edits: r.edits })), ...(chosen.length ? { reference: chosen.map((r) => r.id) } : {}) };
  const key = JSON.stringify(params);
  if (key === T.key) return;
  Object.assign(T, { key, runs, dated, x: null, hover: null, problem: null, strips: null });
  try { T.out = call('together', params); } catch (e) { T.out = null; T.problem = e.message; return; }
  T.out.runs.forEach((r, i) => {
    r.i = i; r.of = runs[i];
    r.spans = r.notes.filter((n) => n.from_min != null);
    r.late = r.notes.find((n) => n.kind === 'time'); r.sized = r.notes.find((n) => n.kind === 'size');
    // The parts outside the band, one value for every moment.
    r.far = new Float32Array(T.out.grid.points); for (const [at, list] of r.off) r.far.set(list, at);
  });
  const worst = [...T.out.runs].sort((a, b) => weight(b) - weight(a))[0];
  if (!runs.some((r) => r.id === T.at)) T.at = weight(worst) > 0 ? worst.id : runs.some((r) => r.id === S.at) ? S.at : runs[0].id;
  if (isDemo()) T.at = (runs.find((r) => r.role === 'standard') ?? runs[0]).id;
}
/** How much there is to look at in a run, for putting the odd ones first. */
const weight = (r) => (!r.notes.length ? 0 : r.lined_up ? 1 + r.notes.length + (r.outside_percent ?? 0) / 10 : 1e3);
const chosenRow = () => T.out.runs.find((r) => r.id === T.at) ?? T.out.runs[0];
const families = () => { const all = new Set(T.out.runs.map((r) => familyOf(r.name))); return all.size > 1 && all.size <= T.out.runs.length / 2 ? all.size : 0; };
function inShownOrder() {
  const group = T.group === 'name' ? (r) => familyOf(r.name) : T.group === 'type' ? (r) => ROLE[r.role] : null;
  let list = [...T.out.runs];
  if (T.odd) list.sort((a, b) => weight(b) - weight(a) || a.i - b.i);
  if (group) { const first = new Map(); list.forEach((r) => { r.group = group(r); if (!first.has(r.group)) first.set(r.group, first.size); }); list = list.map((r, i) => [first.get(r.group), i, r]).sort((a, b) => a[0] - b[0] || a[1] - b[1]).map((x) => x[2]); } else list.forEach((r) => { r.group = null; });
  return list;
}
const span = () => { const g = T.out.grid; return [g.start_min, g.start_min + g.step_min * (g.points - 1)]; };

// The page --------------------------------------------------------------

export function togetherPage() {
  compareAll();
  const o = T.out, picture = T.part === 'Picture', kinds = new Set(S.runs.map((r) => r.role)).size > 1;
  const groups = o ? [families() && ['name', 'By name'], kinds && ['type', 'By type']].filter(Boolean) : [];
  if (T.group && !groups.some((g) => g[0] === T.group)) T.group = '';
  requestAnimationFrame(paintTogether);
  return [
    el('div', { className: 'bar' }, el('h1', {}, 'Together'),
      o && segments('What to show', [['Picture', 'Picture'], ['Peaks', 'Peak table']], T.part, (v) => { T.part = v; render(); }),
      o && picture && segments('Times', [[true, 'Lined up'], [false, 'As recorded']], T.lined, (v) => { T.lined = v; render(); }),
      o && button('Odd ones first', () => { T.odd = !T.odd; render(); }, { 'aria-pressed': String(T.odd) }),
      groups.length > 0 && select('Group runs', [['', 'No groups'], ...groups], T.group, (v) => { T.group = v; render(); }, { className: 'auto' }),
      o && button('Reference runs', referenceMenu, { 'aria-haspopup': 'menu', title: 'The runs that show what is usual' }),
      o && picture && button('Show all', () => { T.x = null; render(); }, { className: T.x ? 'btn on' : 'btn quiet', disabled: !T.x, title: 'Show the whole time again. Drag across the picture to look closer' }),
      el('div', { className: 'grow' }), button('Undo', undo, { className: 'btn quiet', disabled: !S.past.length }), button('Redo', redo, { className: 'btn quiet', disabled: !S.next.length })),
    el('div', { className: 'page' }, o ? [says(o), picture ? el('div', { className: 'tg' }, el('div', { className: 'tg-picture' }, el('canvas', { id: 'together', tabIndex: 0, role: 'img', style: `height:${tall()}px`, 'aria-label': `${o.runs.length} runs as strips, one below the other. ${o.verdict} Arrow keys walk through the runs. The same is written beside the picture` })), sideOf()) : peakGrid(o)]
      : el('p', { className: 'lead' }, `These runs cannot be compared. ${T.problem}.`)),
  ];
}

function says(o) {
  if (isDemo()) return el('div', { className: 'tg-says' }, el('h2', {}, 'Six standards of four compounds, at six amounts'),
    el('p', {}, 'The drinks and checks differ on purpose, so the demo shows only the standards here. Apart from how much each holds, the standards should look alike. The weakest one is marked, because noise and drift are a larger part of a small signal.'),
    el('p', { className: 'soft small' }, 'Open Review or Checks to see the drinks and the checks.'));
  const cut = o.verdict.indexOf('. ') + 1, first = cut ? o.verdict.slice(0, cut) : o.verdict, rest = cut ? o.verdict.slice(cut + 1) : '';
  const n = o.reference.length, who = o.reference_chosen ? `Compared with ${n} reference run${n === 1 ? '' : 's'} you chose.` : `Compared with ${n === o.of ? `all ${n}` : `the ${n}`} samples and checks${n < o.of ? ' that line up' : ''}, because no reference was chosen.`;
  const left = [o.standards && `${o.standards} standard${o.standards > 1 ? 's' : ''}`, o.blanks && `${o.blanks} blank${o.blanks > 1 ? 's' : ''}`].filter(Boolean).join(' and ');
  return el('div', { className: 'tg-says' }, el('h2', {}, first), rest && el('p', {}, rest), el('p', { className: 'soft small' }, who, left && ` ${left} shown, not judged.`, ' ', el('button', { type: 'button', className: 'link', onclick: referenceMenu }, 'Change')));
}

const what = (r) => (r.notes.length ? r.notes.map((n) => n.text).join('. ') : r.role === 'blank' ? 'Blank' : r.agrees ? 'As usual' : r.role === 'standard' && !r.reference ? 'Standard, not judged' : 'No difference found');
function sideOf() {
  const o = T.out, r = chosenRow(), odd = o.runs.filter((x) => x.notes.length).sort((a, b) => weight(b) - weight(a)), mid = (o.grid.start_min + o.grid.step_min * o.grid.points / 2);
  const lines = [['Shift', r.late_min != null && `${signed(r.late_min, 2)} ${counted()}`, `How much later than the middle run its peaks come, near ${fixed(mid, 0)} ${counted()}`], ['Size against the usual', r.size_percent != null && `${fixed(r.size_percent, 0)}%`, 'The middle ratio of its peak heights to the usual ones'], ['Signal no reference run has', r.outside_percent != null && `${fixed(r.outside_percent, 1)}%`, 'Part of the run that lies outside everything the reference runs show'], ['Likeness, cosine', fixed(r.cosine, 4), 'Beside the middle of the reference runs. 1 is the same shape. A high value alone does not show that two samples are the same'], ['Likeness, correlation', fixed(r.correlation, 4), 'The same after the mean is taken off']].filter((x) => x[1]);
  return el('aside', { className: 'tg-side', id: 'tg-side', 'aria-label': 'The chosen run and what stands out' },
    el('section', {}, el('p', { className: 'soft small' }, `${r.name}, run ${r.i + 1} of ${o.runs.length}`), el('h2', { className: 'tg-head' }, r.notes.length > 1 ? `${r.notes.length} things differ` : what(r)),
      r.notes.map((n) => el('div', { className: 'tg-note' }, r.notes.length > 1 && el('b', {}, n.text), el('p', { className: 'soft' }, n.why), n.at_min != null && el('button', { type: 'button', className: 'link', onclick: () => reviewAt(r, n) }, `Open in Review at ${fixed(n.own_min ?? ownTime(r, n.at_min), 2)} ${counted()}`))),
      el('dl', { className: 'facts' }, lines.map(([k, v, title]) => [el('dt', { title }, k), el('dd', { title }, v)])),
      r.role !== 'blank' && el('label', { className: 'tick' }, el('input', { type: 'checkbox', checked: r.reference, onchange: () => { const list = o.runs.filter((x) => (x === r ? !r.reference : x.reference)).map((x) => x.of); if (list.length) setReference(list, `${nameOf(r.of)} ${r.reference ? 'taken out' : 'added'}`); else render(); } }), 'One of the reference runs')),
    odd.length > 0 && el('section', {}, el('h2', {}, `${odd.length} to look at${o.judged ? `, ${o.agree} as usual` : ''}`), el('div', { className: 'tg-list' }, odd.map((x) => el('button', { type: 'button', 'aria-current': String(x === r), onclick: () => turnTo(x.id, true) }, el('b', {}, x.name), el('span', {}, what(x)))))),
    driftPart(o),
    el('section', {}, el('h2', {}, 'How well they line up'), el('p', { className: 'soft' }, lineUpText(o))));
}
function lineUpText(o) {
  const n = o.runs.filter((r) => r.lined_up).length, c = o.check;
  if (!n) return 'No two of these runs are alike enough to share one time axis. They are shown as recorded.';
  return `${n} of ${o.runs.length} runs share one time axis. Each was moved${o.runs.some((r) => r.lined_up && Math.abs(r.by - 1) > 1e-9) ? ' and evenly stretched' : ''}, never bent. The weakest match is ${fixed(c.weakest_match, 2)}. Mirror images, which cannot really match, reach ${fixed(c.mirror_highest, 2)}.`;
}
function driftPart(o) {
  const n = o.runs.filter((r) => r.lined_up).length;
  if (n < 3) return null;
  return el('section', {}, el('h2', {}, 'Drift over the sequence'), el('canvas', { id: 'tg-drift', className: 'tg-drift', role: 'img', 'aria-label': 'How late each run came, in the order of the runs' }),
    o.drift.length ? o.drift.map((d) => el('p', { className: 'soft' }, d.text)) : el('p', { className: 'soft' }, n < 8 ? 'Fewer than eight runs cannot tell a drift from chance.' : 'No drift beyond what chance alone would show.'),
    el('p', { className: 'soft small' }, T.dated ? 'In the order the runs were acquired.' : 'In the order of the list. The files do not all say when they were acquired.'));
}

// The person's choice ---------------------------------------------------

const setReference = (list, detail) => change('Choose reference runs', detail, () => { const on = new Set(list); for (const r of S.runs) r.reference = list.length ? on.has(r) : null; });
function referenceMenu(e) {
  const byName = new Map(); for (const r of T.runs) if (r.role !== 'blank') { const f = familyOf(nameOf(r)); byName.set(f, [...(byName.get(f) ?? []), r]); }
  const some = byName.size > 1 ? [...byName].filter(([, l]) => l.length > 1).slice(0, 8) : [], std = T.runs.filter((r) => r.role === 'standard');
  menu(e.currentTarget, [['All samples and checks', () => setReference([], 'all samples and checks'), chosenOnes().length ? '' : 'in use'], ...some.map(([f, l]) => [f, () => setReference(l, `${f}: ${l.map((r) => nameOf(r)).join(', ')}`), `${l.length} runs`]), std.length > 1 && ['Standards', () => setReference(std, `standards: ${std.map((r) => nameOf(r)).join(', ')}`), `${std.length} runs`], ['Choose runs…', chooseReference]].filter(Boolean));
}
function chooseReference() {
  const on = new Set(T.out.runs.filter((r) => r.reference).map((r) => r.id)), can = T.runs.filter((r) => r.role !== 'blank');
  const done = button('', () => { const list = can.filter((r) => on.has(r.id)); close(); setReference(list, list.map((r) => nameOf(r)).join(', ')); }, { className: 'btn solid' }), hint = el('p', { className: 'small' });
  const boxes = can.map((r) => el('input', { type: 'checkbox', checked: on.has(r.id), onchange: (e) => { if (e.target.checked) on.add(r.id); else on.delete(r.id); tell(); } }));
  const tell = () => { done.textContent = `Use ${on.size} run${on.size === 1 ? '' : 's'}`; done.disabled = !on.size; hint.textContent = on.size < FEW ? `With fewer than ${FEW} the page shows where runs differ, and judges none.` : 'Choose runs you know to be good. What they do counts as usual.'; };
  const all = (yes) => { boxes.forEach((b, i) => { b.checked = yes; if (yes) on.add(can[i].id); else on.delete(can[i].id); }); tell(); };
  tell();
  const close = overlay(el('div', { className: 'box choice', role: 'dialog', 'aria-label': 'Reference runs' }, el('h2', {}, 'Which runs show what is usual?'), hint,
    el('div', { className: 'plain' }, can.map((r, i) => el('label', { className: 'tick' }, boxes[i], nameOf(r), r.role !== 'unknown' && el('span', { className: 'dim' }, ROLE[r.role])))),
    el('div', { className: 'row' }, done, button('All', () => all(true)), button('None', () => all(false)))));
}

/** Another run comes under the lens. Only what depends on it is drawn again. */
function turnTo(id, show) {
  T.at = S.at = id; T.hover = null;
  const side = $('#tg-side'); if (side) morph(side, sideOf());
  paintTogether();
  const r = chosenRow(), row = T.map?.rows.find((x) => x.r === r), box = $('.page'), c = $('#together');
  say(`${r.name}. ${what(r)}`);
  if (row && show) { const a = c.getBoundingClientRect().top + row.y, b = box.getBoundingClientRect(); if (a < b.top || a + row.h > Math.min(b.bottom, innerHeight)) c.scrollIntoView && box.scrollBy(0, a - b.top - 60); }
}
const ownTime = (r, t) => (t - r.at) / r.by;
/** Goes to the place in Review, in the run's own time. */
function reviewAt(r, n) {
  const t = n.own_min ?? ownTime(r, n.at_min), wide = T.out.peak_width_min, run = r.of, half = Math.max(5 * wide, (n.to_min - n.from_min) * 0.7);
  S.at = r.id; S.mode = 'One';
  const list = result()?.peaks ?? []; let best = null;
  list.forEach((p, k) => { const d = Math.abs(p.retention_min - t); if (d <= wide && (best == null || d < Math.abs(list[best].retention_min - t))) best = k; });
  S.peak = n.kind === 'ground' ? null : best;
  const s = run.signal, x0 = Math.max(s.start_min, t - half), x1 = Math.min(s.start_min + s.step_min * (s.values.length - 1), t + half);
  S.view = { x0, x1, ...heightFor(s, x0, x1, result()) };
  go('Review');
}

// The picture -----------------------------------------------------------

const HEAD = 34, FOOT = 34, GROUP = 22;
const phone = () => innerWidth <= 720;
const lensOf = () => (phone() ? 180 : LENS);
/** As high as the window allows, and never so low that a run disappears. */
function rowHeight() { const n = Math.max(1, T.out.runs.length - 1), room = Math.max(300, innerHeight - (phone() ? 420 : 530)); return Math.max(3, Math.min(phone() ? 18 : 24, room / n)); }
const tall = () => { const list = inShownOrder(); return Math.round(HEAD + FOOT + lensOf() + rowHeight() * (list.length - 1) + GROUP * (T.group ? new Set(list.map((r) => r.group)).size : 0)); };

/** Signal above the ground of one run, the highest in each column of the picture, and what departs there. */
function stripsOf(cols, x0, x1) {
  const key = [T.key.length, T.lined, cols, x0, x1, document.documentElement.dataset.theme].join();
  if (T.strips?.key === key) return T.strips;
  const o = T.out, g = o.grid, rgb = (hex) => hex.match(/\w\w/g).slice(0, 3).map((v) => parseInt(v, 16)), grey = rgb(ink('ink')), more = rgb(themed(MORE)), less = rgb(themed(LESS));
  const high = Math.max(...o.usual.map((v, k) => (v == null ? 0 : v - o.ground[k])), 0) || Math.max(1e-9, ...o.runs.map((r) => Math.max(0, ...(result(r.of)?.peaks ?? []).map((p) => p.height))));
  const img = new ImageData(cols, o.runs.length), w = (x1 - x0) / cols;
  o.runs.forEach((r, j) => {
    const s = r.of.signal, v = s.values, lined = r.lined_up, own = (t) => (T.lined && lined ? ownTime(r, t) : t), floor = 2.5 * r.noise, most = lined || r.role === 'blank' || r.of.role === 'blank' ? high : Math.max(1e-9, floor, ...(result(r.of)?.peaks ?? []).map((p) => p.height));
    for (let c = 0; c < cols; c++) {
      const a = own(x0 + c * w), b = own(x0 + (c + 1) * w), i0 = Math.max(0, Math.floor((a - s.start_min) / s.step_min)), i1 = Math.min(v.length, Math.max(i0 + 1, Math.floor((b - s.start_min) / s.step_min)));
      const mid = lined ? r.at + r.by * ((a + b) / 2) : (a + b) / 2, k = Math.round((mid - g.start_min) / g.step_min);
      const at = (j * cols + c) * 4;
      if ((b - s.start_min) / s.step_min < 0 || i0 >= v.length) continue;
      const near = lined && r.spans.find((n) => mid >= n.from_min - g.step_min && mid <= n.to_min + g.step_min);
      let far = 0;
      if (near) { const wide = Math.max(1, Math.ceil((w * r.by) / g.step_min / 2)); for (let q = Math.max(0, k - wide); q <= Math.min(g.points - 1, k + wide); q++) if (Math.abs(r.far[q]) > Math.abs(far)) far = r.far[q]; }
      if (far) { img.data.set([...(far > 0 ? more : less), 255 * Math.min(1, 0.45 + 1.1 * Math.sqrt(Math.abs(far) / high))], at); continue; }
      let top = -Infinity; for (let i = i0; i < i1; i++) if (v[i] > top) top = v[i];
      const ground = lined ? r.level + (o.ground[Math.max(0, Math.min(g.points - 1, k))] ?? 0) : r.of.floor;
      img.data.set([...grey, 255 * 0.68 * Math.max(0, Math.min(1, (top - ground - floor) / most - 0.008)) ** 0.55], at);
    }
  });
  const sheet = new OffscreenCanvas(cols, o.runs.length); sheet.getContext('2d').putImageData(img, 0, 0);
  return (T.strips = { key, sheet });
}

function paintTogether() {
  const canvas = $('#together');
  if (!canvas || !T.out || S.tab !== 'Together') return;
  bindTogether(canvas);
  const { ctx, w, h } = fitCanvas(canvas), o = T.out, c = colours(), list = inShownOrder(), rh = rowHeight(), lens = lensOf(), now = chosenRow();
  const left = w < 560 ? 96 : 138, side = w > 760 ? 236 : 0, right = w - side - (side ? 22 : 2), iw = right - left, [x0, x1] = T.x ?? span();
  const x = (t) => left + ((t - x0) / (x1 - x0)) * iw, t = (px) => x0 + ((px - left) / iw) * (x1 - x0), warn = ink('warn'), more = themed(MORE), less = themed(LESS);
  const cols = Math.max(1, Math.round(iw * Math.min(2, devicePixelRatio || 1))), { sheet } = stripsOf(cols, x0, x1);
  const cut = (text, wide, end) => { if (ctx.measureText(text).width <= wide) return text; let a = text; while (a.length > 2 && ctx.measureText(`…${a}`).width > wide) a = end ? a.slice(1) : a.slice(0, -1); if (end) { const gap = a.indexOf(' ') + 1; if (text[text.length - a.length - 1] !== ' ' && gap > 1 && gap < a.length / 2) a = a.slice(gap); a = a.trimStart(); } return end ? `…${a}` : `${a}…`; };
  const font = (weight = 400, px = 11) => { ctx.font = `${weight} ${px}px ${FONT}`; };

  // Where every run goes.
  const rows = []; let y = HEAD, group = null;
  for (const r of list) {
    if (r.group && r.group !== group) { group = r.group; y += GROUP; rows.push({ title: group, y: y - 6 }); }
    const high = r === now ? lens : rh; rows.push({ r, y, h: high }); y += high;
  }
  const bottom = y, strips = rows.filter((q) => q.r);
  T.map = { rows: strips, x, t, left, right, bottom };

  // Legend, or what the pointer is on.
  ctx.textBaseline = 'middle'; font(); ctx.textAlign = 'left';
  const hover = T.hover && strips.find((q) => q.r === T.hover.r);
  if (hover) {
    const r = hover.r, own = T.lined && r.lined_up ? ownTime(r, T.hover.t) : T.hover.t, note = r.spans.find((n) => { const q = T.lined ? T.hover.t : r.at + r.by * T.hover.t; return q >= n.from_min && q <= n.to_min; });
    font(600); ctx.fillStyle = c.ink; const name = cut(r.name, iw * 0.4); ctx.fillText(name, left, 11); const from = left + ctx.measureText(name).width + 10;
    font(); ctx.fillStyle = c.soft; ctx.fillText(cut(`${fixed(T.hover.t, 2)} ${counted()}${T.lined && r.lined_up && Math.abs(own - T.hover.t) > 0.005 ? `, recorded at ${fixed(own, 2)}` : ''}${note ? `. ${note.text}` : ''}`, right - from), from, 11);
  } else {
    let px = left; const item = (fill, word) => { if (fill) { ctx.fillStyle = fill; ctx.fillRect(px, 6, 14, 10); px += 20; } ctx.fillStyle = c.soft; ctx.fillText(word, px, 11); px += ctx.measureText(word).width + 16; };
    ctx.globalAlpha = 0.45; ctx.fillStyle = c.ink; ctx.fillRect(px, 6, 14, 10); ctx.globalAlpha = 1; px += 20;
    item(null, 'Signal'); item(more, w < 560 ? 'More' : 'More than usual'); item(less, w < 560 ? 'Less' : 'Less than usual');
  }

  // Strips.
  ctx.imageSmoothingEnabled = false;
  for (const q of strips) {
    if (q.r === now) continue;
    ctx.globalAlpha = q.r.role === 'blank' ? 0.5 : 1; ctx.drawImage(sheet, 0, q.r.i, cols, 1, left, q.y, iw, q.h - (q.h > 6 ? 1 : 0)); ctx.globalAlpha = 1;
    if (hover === q) { ctx.strokeStyle = c.axis; ctx.lineWidth = 1; ctx.strokeRect(left - 0.5, q.y - 0.5, iw + 1, q.h); }
  }
  // Names: the chosen run, then the odd ones, then whoever still finds room.
  const taken = [], odd = (r) => r.notes.length > 0;
  for (const q of rows.filter((g) => g.title)) { font(600); ctx.textAlign = 'left'; ctx.fillStyle = c.ink; ctx.fillText(cut(q.title, iw), left, q.y); }
  ctx.textAlign = 'right';
  // Digits differ in width, so names that share their first words are all shortened by the same number of letters.
  font(600); const tight = strips.some((q) => ctx.measureText(q.r.name).width > left - 18), alike = tight && new Set(strips.map((q) => q.r.name.length)).size === 1, same = alike ? Math.min(...strips.map((q) => cut(q.r.name, left - 18, true).length)) - 1 : 0, label = (name) => (same > 0 && same < name.length ? `…${name.slice(-same).trimStart()}` : cut(name, left - 18, true));
  for (const q of [...strips].sort((a, b) => (b.r === now) - (a.r === now) || (b === hover) - (a === hover) || odd(b.r) - odd(a.r) || a.y - b.y)) {
    const mid = q.y + q.h / 2, on = q.r === now;
    if (odd(q.r)) { ctx.fillStyle = warn; ctx.beginPath(); ctx.moveTo(left - 10, mid - 3.5); ctx.lineTo(left - 4, mid); ctx.lineTo(left - 10, mid + 3.5); ctx.fill(); }
    if (taken.some((v) => Math.abs(v - mid) < 12)) continue;
    taken.push(mid); font(on || odd(q.r) ? 600 : 400); ctx.fillStyle = on ? c.focus : odd(q.r) || q === hover ? c.ink : c.soft; ctx.fillText(label(q.r.name), left - 15, mid);
  }

  const mine = strips.find((q) => q.r === now);
  paintLens(ctx, now, { x: left, y: mine.y + 2, w: iw, h: mine.h - 5, x0, x1, to: x, c, more, less, font, cut });
  if (side) paintColumns(ctx, strips, { x: right + 34, w: side - 20, c, warn, now, font, top: HEAD, bottom });

  // Time.
  ctx.strokeStyle = c.axis; ctx.lineWidth = 1; ctx.fillStyle = c.soft; font(); ctx.textBaseline = 'top'; ctx.textAlign = 'center';
  const xt = ticks(x0, x1, iw / 90), texts = axisText(xt), end = `minutes${T.lined ? ', lined up' : ', as recorded'}`; ctx.textAlign = 'right'; ctx.fillText(end, right, bottom + 20); ctx.textAlign = 'center';
  ctx.beginPath(); ctx.moveTo(left, bottom + 0.5); ctx.lineTo(right, bottom + 0.5); xt.forEach((v) => { const p = Math.round(x(v)) + 0.5; ctx.moveTo(p, bottom); ctx.lineTo(p, bottom + 4); }); ctx.stroke();
  xt.forEach((v, i) => ctx.fillText(texts[i], Math.max(left + 6, Math.min(right - 8, x(v))), bottom + 7));
  if (T.hover && T.hover.t >= x0 && T.hover.t <= x1) { ctx.strokeStyle = c.axis; ctx.setLineDash([3, 3]); ctx.beginPath(); ctx.moveTo(x(T.hover.t), HEAD); ctx.lineTo(x(T.hover.t), bottom); ctx.stroke(); ctx.setLineDash([]); }
  if (T.drag?.b != null) { ctx.fillStyle = c.focus; ctx.globalAlpha = 0.14; ctx.fillRect(x(Math.min(T.drag.a, T.drag.b)), HEAD, Math.abs(x(T.drag.b) - x(T.drag.a)), bottom - HEAD); ctx.globalAlpha = 1; }
  paintDrift();
}

/** The chosen run over what is usual, and below it the difference between the two. */
function paintLens(ctx, r, f) {
  const o = T.out, g = o.grid, { c, to } = f, s = r.of.signal, level = r.lined_up ? r.level : r.of.floor, band = r.lined_up && o.usual.some((v) => v != null), known = band;
  const low = known ? 46 : 0, room = f.h - low, own = (px) => { const t = f.x0 + ((px - f.x) / f.w) * (f.x1 - f.x0); return T.lined && r.lined_up ? ownTime(r, t) : t; };
  const v = (t) => { const p = (t - s.start_min) / s.step_min; if (!(p >= 0 && p <= s.values.length - 1)) return null; const i = Math.min(Math.floor(p), s.values.length - 2); return s.values[i] + (s.values[i + 1] - s.values[i]) * (p - i); };
  ctx.fillStyle = c.wash; ctx.fillRect(f.x, f.y, f.w, f.h);
  ctx.save(); ctx.beginPath(); ctx.rect(f.x, f.y, f.w, f.h); ctx.clip();
  const grid = []; for (let k = Math.max(0, Math.floor((f.x0 - g.start_min) / g.step_min)); k < g.points && g.start_min + k * g.step_min <= f.x1 + g.step_min; k++) grid.push(k);
  // Lowest and highest value in every pixel column, so a spike never vanishes.
  const line = []; let lo = Infinity, hi = -Infinity;
  for (let p = 0; p <= f.w; p++) {
    const a = own(f.x + p), b = own(f.x + p + 1), i0 = Math.ceil((a - s.start_min) / s.step_min), i1 = Math.floor((b - s.start_min) / s.step_min), vals = [v(a)];
    for (let i = Math.max(0, i0); i <= Math.min(i1, s.values.length - 1); i++) vals.push(s.values[i]);
    const some = vals.filter((q) => q != null).map((q) => q - level); if (!some.length) { line.push(null); continue; }
    const m = [Math.min(...some), Math.max(...some)]; line.push(m); lo = Math.min(lo, m[0]); hi = Math.max(hi, m[1]);
  }
  if (band) for (const k of grid) if (o.usual[k] != null) { lo = Math.min(lo, o.ground[k]); hi = Math.max(hi, o.usual[k] + o.width[k]); }
  if (!(hi > lo)) [lo, hi] = [0, 1];
  const names = r.spans.filter((n) => T.lined || r.lined_up).slice(0, phone() ? 2 : 4), head = names.length || r.notes.length ? 30 : 12;
  const y = (q) => f.y + room - 6 - ((q - lo) / (hi - lo)) * (room - 10 - head), tk = (k) => g.start_min + k * g.step_min, spot = (t) => to(T.lined || !r.lined_up ? t : ownTime(r, t));
  if (band) {
    // The band stands where the reference runs stand, whatever this run does.
    ctx.beginPath(); let first = true; for (const k of grid) if (o.usual[k] != null) { const q = [to(tk(k)), y(o.usual[k] + o.width[k])]; if (first) ctx.moveTo(...q); else ctx.lineTo(...q); first = false; }
    for (const k of [...grid].reverse()) if (o.usual[k] != null) ctx.lineTo(to(tk(k)), y(o.usual[k] - o.width[k]));
    ctx.closePath(); ctx.fillStyle = c.plain; ctx.globalAlpha = 0.42; ctx.fill(); ctx.globalAlpha = 1;
  }
  const outside = grid.filter((k) => r.far[k] && r.spans.some((n) => tk(k) >= n.from_min - 1e-9 && tk(k) <= n.to_min + 1e-9)), step = Math.max(1, (g.step_min / (f.x1 - f.x0)) * f.w + 0.6);
  const gap = known ? grid.map((k) => { const q = v(ownTime(r, tk(k))); return q == null || o.usual[k] == null ? null : q - level - o.usual[k]; }) : [], from = grid[0] ?? 0;
  const paintOff = (top, base) => { for (const k of outside) { const a = top(k), b = base(k); if (a == null) continue; ctx.fillStyle = r.far[k] > 0 ? f.more : f.less; ctx.globalAlpha = 0.72; ctx.fillRect(spot(tk(k)) - step / 2, Math.min(a, b), step, Math.abs(a - b)); } ctx.globalAlpha = 1; };
  if (known) paintOff((k) => (gap[k - from] == null ? null : y(gap[k - from] + o.usual[k])), (k) => y(o.usual[k]));
  ctx.beginPath(); let pen = false; line.forEach((m, p) => { if (!m) { pen = false; return; } const px = f.x + p; if (!pen) ctx.moveTo(px, y(m[0])); else ctx.lineTo(px, y(m[0])); if (m[1] > m[0]) ctx.lineTo(px, y(m[1])); pen = true; });
  ctx.strokeStyle = c.ink; ctx.lineWidth = 1.3; ctx.lineJoin = 'round'; ctx.stroke();

  if (known) {
    const mid = f.y + room + low / 2, most = Math.max(1e-12, ...gap.map((d) => Math.abs(d ?? 0)), ...grid.map((k) => o.width[k] ?? 0)), d = (q) => mid - (q / most) * (low / 2 - 4);
    ctx.strokeStyle = c.grid; ctx.lineWidth = 1; ctx.beginPath(); ctx.moveTo(f.x, f.y + room + 0.5); ctx.lineTo(f.x + f.w, f.y + room + 0.5); ctx.stroke();
    ctx.beginPath(); grid.forEach((k, i) => (i ? ctx.lineTo(to(tk(k)), d(o.width[k] ?? 0)) : ctx.moveTo(to(tk(k)), d(o.width[k] ?? 0)))); [...grid].reverse().forEach((k) => ctx.lineTo(to(tk(k)), d(-(o.width[k] ?? 0)))); ctx.closePath(); ctx.fillStyle = c.plain; ctx.globalAlpha = 0.28; ctx.fill(); ctx.globalAlpha = 1;
    paintOff((k) => (gap[k - from] == null ? null : d(gap[k - from])), () => mid);
    ctx.beginPath(); pen = false; grid.forEach((k, i) => { if (gap[i] == null) { pen = false; return; } const q = [spot(tk(k)), d(gap[i])]; if (pen) ctx.lineTo(...q); else ctx.moveTo(...q); pen = true; }); ctx.strokeStyle = c.soft; ctx.lineWidth = 1; ctx.stroke();
    ctx.textAlign = 'left'; ctx.textBaseline = 'top'; f.font(400, 10.5); ctx.lineWidth = 3; ctx.strokeStyle = c.wash; ctx.fillStyle = c.soft; ctx.strokeText('Difference from the usual', f.x + 8, f.y + room + 3); ctx.fillText('Difference from the usual', f.x + 8, f.y + room + 3);
  }
  // What was found, written where it is.
  ctx.textBaseline = 'middle'; const used = []; let general = r.notes.filter((n) => n.from_min == null).map((n) => n.text).join('. ');
  if (!r.lined_up && r.role !== 'blank') general = `${general || 'Not lined up'}. Shown as recorded`;
  f.font(600);
  if (general) { ctx.textAlign = 'left'; ctx.fillStyle = c.ink; const text = f.cut(general, f.w - 20); ctx.fillText(text, f.x + 10, f.y + 13); used.push([f.x, f.x + 20 + ctx.measureText(text).width, 13]); }
  for (const n of names) {
    const px = spot(n.at_min); if (px < f.x || px > f.x + f.w) continue;
    const text = f.cut(n.text, f.w - 20), half = ctx.measureText(text).width / 2, mid = Math.max(f.x + half + 8, Math.min(f.x + f.w - half - 8, px)); let row = 13;
    while (row < 42 && used.some(([a, b, q]) => q === row && a < mid + half + 6 && b > mid - half - 6)) row += 14;
    if (row >= 42) continue;
    used.push([mid - half, mid + half, row]);
    const k = Math.max(0, Math.min(g.points - 1, Math.round((n.at_min - g.start_min) / g.step_min))), top = Math.min(y((o.usual[k] ?? 0) + (o.width[k] ?? 0)), y((v(ownTime(r, n.at_min)) ?? 0) - level)) - 3;
    ctx.strokeStyle = c.axis; ctx.lineWidth = 1; if (top > f.y + row + 8) { ctx.beginPath(); ctx.moveTo(Math.round(px) + 0.5, f.y + row + 8); ctx.lineTo(Math.round(px) + 0.5, top); ctx.stroke(); }
    ctx.textAlign = 'center'; ctx.lineWidth = 3; ctx.strokeStyle = c.wash; ctx.strokeText(text, mid, f.y + row); ctx.fillStyle = c.ink; ctx.fillText(text, mid, f.y + row);
  }
  ctx.restore();
  ctx.strokeStyle = c.focus; ctx.lineWidth = 1; ctx.strokeRect(f.x + 0.5, f.y + 0.5, f.w - 1, f.h - 1);
}

/** Three numbers for every run: when it came, how large it is, and how much of it nobody else has. */
function paintColumns(ctx, strips, f) {
  const { c, font } = f, w = (f.w - 36) / 3, runs = strips.map((q) => q.r), far = Math.max(0.02, ...runs.map((r) => Math.abs(r.late_min ?? 0))) * 1.1, most = Math.max(5, ...runs.map((r) => r.outside_percent ?? 0));
  const cols = [['Shift', 'early', 'late', (r) => r.late_min != null && 0.5 + r.late_min / far / 2, (r) => r.late, 0.5], ['Size', '0', '200%', (r) => r.size_percent != null && Math.min(1, r.size_percent / 200), (r) => r.sized, 0.5], ['Only here', '0', `${fixed(most, 0)}%`, (r) => r.outside_percent != null && r.outside_percent / most, (r) => r.notes.some((n) => n.kind === 'strange' || n.kind === 'peak' || n.kind === 'ground'), 0]];
  cols.forEach(([name, a, b, at, odd, zero], j) => {
    const x = f.x + j * (w + 18); ctx.textBaseline = 'middle'; ctx.textAlign = 'left'; font(600); ctx.fillStyle = c.ink; ctx.fillText(name, x, 11); font(400, 10); ctx.fillStyle = c.soft; ctx.fillText(a, x, 25); ctx.textAlign = 'right'; ctx.fillText(b, x + w, 25);
    ctx.strokeStyle = c.grid; ctx.lineWidth = 1; ctx.beginPath(); ctx.moveTo(Math.round(x + zero * w) + 0.5, f.top); ctx.lineTo(Math.round(x + zero * w) + 0.5, f.bottom); ctx.stroke();
    for (const q of strips) {
      const p = at(q.r); if (p === false || !Number.isFinite(p)) continue;
      const mid = q.y + q.h / 2, on = q.r === f.now, big = odd(q.r); ctx.fillStyle = big ? f.warn : on ? c.focus : c.soft;
      if (j === 2) { const th = Math.min(6, Math.max(2, q.h - 2)); ctx.fillRect(x, mid - th / 2, Math.max(q.r.outside_percent > 0.05 ? 1.5 : 0, p * w), th); } else { ctx.beginPath(); ctx.arc(x + p * w, mid, big ? 4 : on ? 3.4 : Math.min(2.6, Math.max(1.4, q.h / 3)), 0, 7); ctx.fill(); }
    }
  });
}

function paintDrift() {
  const canvas = $('#tg-drift'); if (!canvas) return;
  const { ctx, w, h } = fitCanvas(canvas), c = colours(), runs = T.out.runs.filter((r) => r.lined_up), d = T.out.drift.find((q) => q.what === 'time'), n = T.out.runs.length;
  const far = Math.max(0.01, ...runs.map((r) => Math.abs(r.late_min))) * 1.15, left = 44, base = h - 18, x = (i) => left + 5 + (i / Math.max(1, n - 1)) * (w - left - 10), y = (v) => 6 + (1 - (v / far + 1) / 2) * (base - 10), yt = ticks(-far, far, 4), texts = axisText(yt);
  ctx.font = `10.5px ${FONT}`; ctx.lineWidth = 1; ctx.textBaseline = 'middle'; ctx.textAlign = 'right';
  yt.forEach((v, i) => { ctx.strokeStyle = c.grid; ctx.beginPath(); ctx.moveTo(left, Math.round(y(v)) + 0.5); ctx.lineTo(w, Math.round(y(v)) + 0.5); ctx.stroke(); ctx.fillStyle = c.soft; ctx.fillText((v > 0 ? '+' : '') + texts[i].replace('-', '−'), left - 6, y(v)); });
  if (d) { ctx.setLineDash([4, 3]); ctx.strokeStyle = c.axis; ctx.beginPath(); ctx.moveTo(x(0), y(d.start)); ctx.lineTo(x(n - 1), y(d.start + d.per_run * (n - 1))); ctx.stroke(); ctx.setLineDash([]); }
  for (const r of runs) { const on = r.id === chosenRow().id; ctx.beginPath(); ctx.arc(x(r.i), y(r.late_min), on || r.late ? 4 : n > 80 ? 1.8 : 2.7, 0, 7); ctx.fillStyle = r.late ? ink('warn') : on ? c.focus : c.ink; ctx.fill(); }
  ctx.textBaseline = 'top'; ctx.fillStyle = c.soft; ctx.textAlign = 'left'; ctx.fillText('Run 1, minutes late', left, base + 4); ctx.textAlign = 'right'; ctx.fillText(String(n), w, base + 4);
}

// Pointer and keys ------------------------------------------------------

let waiting = false;
const paintSoon = () => { if (waiting) return; waiting = true; requestAnimationFrame(() => { waiting = false; paintTogether(); }); };
addEventListener('resize', () => { if (S.tab !== 'Together' || !T.out) return; const c = $('#together'); if (c) c.style.height = `${tall()}px`; paintSoon(); });

function bindTogether(canvas) {
  if (canvas.bound) return;
  canvas.bound = true;
  const place = (e) => { const b = canvas.getBoundingClientRect(), px = e.clientX - b.left, py = e.clientY - b.top, m = T.map; return { px, py, row: m?.rows.find((q) => py >= q.y && py < q.y + q.h), t: m?.t(Math.max(m.left, Math.min(m.right, px))), inside: m && px >= m.left && px <= m.right && py >= HEAD && py <= m.bottom }; };
  // The difference under the pointer, with a few pixels to spare.
  const under = (p) => { const r = p.row?.r; if (!r || r.id !== T.at) return null; const slack = 6 * ((T.map.t(T.map.left + 1) - T.map.t(T.map.left))), t = T.lined || !r.lined_up ? p.t : r.at + r.by * p.t; return r.spans.find((n) => t >= n.from_min - slack && t <= n.to_min + slack); };
  canvas.addEventListener('pointerdown', (e) => { const p = place(e); if (e.button || !p.inside) return; T.drag = { a: p.t, px: p.px, b: null }; canvas.setPointerCapture(e.pointerId); });
  canvas.addEventListener('pointermove', (e) => {
    const p = place(e);
    if (T.drag && Math.abs(p.px - T.drag.px) > 6) T.drag.b = p.t;
    T.hover = p.inside && p.row ? { r: p.row.r, t: p.t } : null;
    canvas.style.cursor = under(p) ? 'pointer' : p.row && p.row.r.id !== T.at ? 'pointer' : 'crosshair';
    paintSoon();
  });
  canvas.addEventListener('pointerup', (e) => {
    const p = place(e), d = T.drag; T.drag = null;
    if (d?.b != null) { const [a, b] = [Math.min(d.a, d.b), Math.max(d.a, d.b)]; if (b - a > 4 * T.out.grid.step_min) T.x = [a, b]; T.hover = null; render(); return; }
    if (e.button || !p.row) return;
    const n = under(p); if (n && p.inside) reviewAt(p.row.r, n); else if (p.row.r.id !== T.at) turnTo(p.row.r.id, true);
  });
  canvas.addEventListener('pointercancel', () => { T.drag = null; paintSoon(); });
  canvas.addEventListener('pointerleave', () => { if (!T.drag) { T.hover = null; paintSoon(); } });
  canvas.addEventListener('dblclick', () => { if (T.x) { T.x = null; render(); } });
}
addEventListener('keydown', (e) => {
  if (S.tab !== 'Together' || T.part !== 'Picture' || !T.out || $('.veil') || e.metaKey || e.ctrlKey || e.altKey || !/^(BODY|CANVAS)$/.test(document.activeElement?.tagName ?? 'BODY')) return;
  const list = inShownOrder(), i = list.findIndex((r) => r.id === T.at), step = { ArrowDown: 1, ArrowUp: -1, PageDown: 10, PageUp: -10, Home: -1e9, End: 1e9 }[e.key];
  if (step) { e.preventDefault(); turnTo(list[Math.max(0, Math.min(list.length - 1, i + step))].id, true); return; }
  // Left and right go from one odd run to the next.
  const way = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
  if (way) { e.preventDefault(); for (let k = i + way; k >= 0 && k < list.length; k += way) if (list[k].notes.length) { turnTo(list[k].id, true); return; } return; }
  const r = chosenRow();
  if (e.key === 'Enter' && r.spans.length) { e.preventDefault(); reviewAt(r, r.spans[0]); }
  if (e.key === 'Escape' && T.x) { T.x = null; render(); }
});

// Peaks by run ----------------------------------------------------------

const MEASURES = { area: ['Area', 'area', size], height: ['Height', 'height', size], time: ['Retention', 'retention_min', (v) => fixed(v, 3)] };
function peakGrid(o) {
  const [word, field, show] = MEASURES[T.measure], half = o.runs.filter((r) => r.lined_up).length / 2;
  const usual = o.peaks.filter((p) => p.found_in >= half), some = T.every || !usual.length ? o.peaks : usual, list = some.length > COLUMNS ? [...some].sort((a, b) => b.found_in - a.found_in).slice(0, COLUMNS).sort((a, b) => a.at_min - b.at_min) : some;
  const rows = () => [['Run', 'Type', 'File', ...o.peaks.map((p) => `${fixed(p.at_min, 3)} ${counted()}`)], ...inShownOrder().map((r) => [r.name, ROLE[r.role], r.of.run.file, ...o.peaks.map((p) => p.cells[r.i]?.[field] ?? null)])];
  const odd = (r, p) => r.notes.some((n) => n.kind === 'peak' && Math.abs(n.at_min - p.at_min) <= T.out.peak_width_min);
  return [el('div', { className: 'tg-tools' }, segments('Number to show', Object.entries(MEASURES).map(([k, m]) => [k, m[0]]), T.measure, (v) => { T.measure = v; render(); }),
    o.peaks.length > usual.length && usual.length > 0 && button(`Rare peaks too`, () => { T.every = !T.every; render(); }, { 'aria-pressed': String(T.every), title: `${o.peaks.length - usual.length} peaks were found in fewer than half of the runs` }),
    button('Save as CSV', () => saveTable(rows(), `peaks by run, ${word.toLowerCase()}`)), button('Copy', () => copyTable(rows()), { className: 'btn quiet' })),
  el('p', { className: 'soft small' }, `${word} of the same peak in every run, matched by lined-up time and order, without names. An empty cell means no peak was found there, not zero. A star marks a cell where a second peak lies as near.${list.length < o.peaks.length ? ` ${list.length} of ${o.peaks.length} peaks are shown. The file holds them all.` : ''}`),
  el('div', { className: 'tg-scroll' }, el('table', { className: 'fit' }, el('thead', {}, el('tr', {}, el('th', { className: 'l', scope: 'col' }, 'Run'), list.map((p) => el('th', { scope: 'col', title: `Found in ${p.found_in} of ${o.runs.length} runs` }, fixed(p.at_min, 2))))),
    el('tbody', {}, inShownOrder().map((r) => el('tr', {}, el('td', { className: `l${r.notes.length ? ' tg-odd' : ''}`, title: what(r) }, el('button', { type: 'button', onclick: () => { T.at = S.at = r.id; T.part = 'Picture'; render(); } }, r.name)), list.map((p) => { const c = p.cells[r.i]; return el('td', { className: odd(r, p) ? 'tg-far' : '', title: c ? `${fixed(c.retention_min, 3)} min in this run${c.doubtful ? '. Another peak lies as near, so this may be the wrong one' : ''}` : 'No peak found here' }, c ? [show(c[field]), c.doubtful && el('span', { className: 'care' }, ' *')] : ''); }))))))];
}

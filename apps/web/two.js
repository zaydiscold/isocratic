// Two runs against each other: the reference above the line, the other run below it, and one row for every peak.
import { awake, call } from './engine.js';
import { fixed, signed, size } from './names.js';
import { $, button, el, heads, menu, say, segments, select } from './view.js';
import { FONT, axisText, colours, fitCanvas, ink, ticks } from './plot.js';
import { S, copyTable, engineHere, nameOf, openTwo, saveTable } from './work.js';
import { LESS, MORE, themed } from './together.js';
import { render } from './app.js';

// What is on this page and nowhere else. Nothing here changes a result.
const W = { a: null, b: null, over: 5, lined: true, sized: true, way: 'Mirrored', high: null, x: null, at: null, hover: null, drag: null, key: '', out: null, problem: null, map: null, all: true, axis: new Map() };
const KIND = { new: ['New', 'up'], more: ['Larger', 'up'], gone: ['Gone', 'down'], less: ['Smaller', 'down'], uncertain: ['Not sure', 'unsure'], same: ['Same', 'even'] };
const tells = (p) => p.kind === 'new' || p.kind === 'more' || p.kind === 'gone' || p.kind === 'less';
let pairList = null;
export const pairNames = () => (pairList ??= awake() ? call('two_demos') : null) ?? [];
export const openPair = (name) => { W.axis.clear(); Object.assign(W, { a: null, b: null, x: null, at: null, high: null, over: 5 }); return openTwo(name); };
export const pairMenu = async ({ currentTarget }) => { await engineHere(); menu(currentTarget, pairNames().map((d) => [d.name, () => openPair(d.name)])); };

function compareTwo() {
  const has = (id) => S.runs.some((r) => r.id === id), able = S.runs.filter((r) => r.role !== 'blank'), list = able.length > 1 ? able : S.runs;
  const samples = list.filter((r) => r.role === 'unknown'), others = list.filter((r) => r.role !== 'unknown');
  const preferred = samples.length >= 2 ? samples : others.length >= 2 ? others : list;
  const a = list.find((r) => r.id === W.a), b = list.find((r) => r.id === W.b);
  const mixed = a && b && a.role !== 'blank' && b.role !== 'blank' && (a.role === 'unknown') !== (b.role === 'unknown');
  // Two samples by default; never a standard beside a sample while there are two of one kind to show.
  if (!a || !b || a.id === b.id || (mixed && (samples.length >= 2 || others.length >= 2))) {
    W.a = (preferred.find((r) => r.reference === true) ?? preferred[0]).id;
    W.b = (preferred.find((r) => r.id !== W.a && r.id === S.at) ?? preferred.find((r) => r.id !== W.a) ?? list.find((r) => r.id !== W.a)).id;
  }
  const runs = [W.a, W.b].map((id) => S.runs.find((r) => r.id === id));
  // Compound times belong to the first run. Move them into the reference run's time before naming.
  const base = S.runs[0];
  let compounds = S.method.compounds;
  if (compounds.length > 0 && base && W.a !== base.id) {
    let m = W.axis.get(`${base.id}>${W.a}`);
    if (!m) {
      try {
        const probeRuns = [W.a, base.id].map((id) => S.runs.find((r) => r.id === id));
        const probe = call('two', { method: { integration: S.method.integration, compounds: [] }, runs: probeRuns.map((r) => ({ id: r.id, signal: r.trace, sample: nameOf(r), edits: r.edits })), over_percent: W.over, line_up: W.lined, same_size: W.sized });
        m = { at: probe.at, by: probe.by };
        W.axis.set(`${base.id}>${W.a}`, m); W.axis.set(`${W.a}>${base.id}`, { at: -m.at / m.by, by: 1 / m.by });
      } catch { m = null; }
    }
    if (m) compounds = compounds.map((c) => ({ ...c, retention_min: m.at + m.by * c.retention_min }));
  }
  const params = { method: { integration: S.method.integration, compounds }, runs: runs.map((r) => ({ id: r.id, signal: r.trace, sample: nameOf(r), edits: r.edits })), over_percent: W.over, line_up: W.lined, same_size: W.sized, traces: true };
  const key = JSON.stringify(params);
  if (key === W.key) return;
  const pair = `${W.a} ${W.b}`; if (pair !== W.pair) Object.assign(W, { pair, x: null, at: null, high: null });
  Object.assign(W, { key, hover: null, problem: null });
  try { W.out = call('two', params); } catch (e) { W.out = null; W.problem = e.message; return; }
  if (Number.isFinite(W.out.at) && Number.isFinite(W.out.by) && W.out.by) {
    const ref = W.out.reference.id, run = W.out.run.id;
    W.axis.set(`${run}>${ref}`, { at: W.out.at, by: W.out.by });
    W.axis.set(`${ref}>${run}`, { at: -W.out.at / W.out.by, by: 1 / W.out.by });
  }
  W.top = W.out.trace.map((t) => t.reduce((m, v) => (v > m ? v : m), 0));
}
const along2 = () => W.out?.measured_in ?? 'min';
const pairPeak = (p) => p.name ?? `${fixed(p.at_min, 2)} ${along2()}`;
/** Small peaks fill the picture when it is they that differ. The rest may run out of it. */
function heights() {
  const o = W.out, most = Math.max(...W.top, 1e-12), differ = o.peaks.filter((p) => tells(p) || p.kind === 'uncertain');
  const tall = Math.max(0, ...differ.flatMap((p) => [p.reference?.height ?? 0, (p.run?.height ?? 0) / o.size]));
  const low = tall > 0 && tall < most / 6 ? tall * 1.7 : null;
  return { most, low };
}

// The page --------------------------------------------------------------

export function twoPage() {
  compareTwo();
  const o = W.out, names = S.runs.map((r, i) => [r.id, `${i + 1}. ${nameOf(r)}`]);
  const turn = (what) => (id) => { if (what === 'a' && id === W.b) W.b = W.a; if (what === 'b' && id === W.a) W.a = W.b; W[what] = id; if (what === 'b') S.at = id; render(); };
  const h = o && heights(), low = o && (W.high ?? (h.low ? 'Small' : 'Full')) === 'Small' && h.low;
  requestAnimationFrame(paintTwo);
  return [
    el('div', { className: 'bar' }, el('h1', {}, 'Compare'),
      el('div', { className: 'tw-pick' }, el('label', { className: 'tw-pair' }, el('span', {}, 'Reference'), select('Reference run', names, W.a, turn('a'), { className: 'auto' })), button('Swap', () => { [W.a, W.b] = [W.b, W.a]; render(); }, { className: 'btn quiet', title: 'Make the other run the reference' }), el('label', { className: 'tw-pair' }, el('span', {}, 'Run'), select('Run to compare', names, W.b, turn('b'), { className: 'auto' }))),
      o && segments('Picture', [['Mirrored', 'Mirrored'], ['Overlaid', 'Overlaid']], W.way, (v) => { W.way = v; render(); }),
      o && h.low && segments('Height', [['Small', 'Small peaks'], ['Full', 'Full height']], low ? 'Small' : 'Full', (v) => { W.high = v; render(); }),
      o && button('Show all', () => { W.x = null; W.at = null; render(); }, { className: W.x ? 'btn on' : 'btn quiet', disabled: !W.x, title: 'Show the whole time again. Drag across the picture to look closer' })),
    el('div', { className: 'page' }, o ? [saysTwo(o), el('div', { className: 'tw-picture' }, el('canvas', { id: 'two', tabIndex: 0, role: 'img', 'aria-label': `${o.reference.name} against ${o.run.name}. ${o.verdict} Arrow keys walk through the differences.` })), tableOf(o)]
      : el('p', { className: 'lead' }, `These two cannot be compared. ${W.problem}.`)),
  ];
}

function saysTwo(o) {
  const cut = o.verdict.indexOf('. ') + 1, first = cut ? o.verdict.slice(0, cut) : o.verdict, rest = cut ? o.verdict.slice(cut + 1) : '';
  const moved = !o.lined_up ? '' : Math.abs(o.late_min) < 0.005 && Math.abs(o.stretch_percent) < 0.05 ? 'The two came at the same time.' : `The run came ${fixed(Math.abs(o.late_min), 2)} ${along2()} ${o.late_min > 0 ? 'later' : 'earlier'}${Math.abs(o.stretch_percent) >= 0.05 ? ` and ${fixed(Math.abs(o.stretch_percent), 1)}% ${o.stretch_percent > 0 ? 'slower' : 'faster'}` : ''}. It is laid on the reference.`;
  return el('div', { className: 'tg-says' }, el('h2', {}, first), rest && el('p', {}, rest), o.facts.map((n) => el('p', {}, n)), o.notes.map((n) => el('p', { className: 'note' }, n)),
    el('p', { className: 'soft small' }, `${moved} Changes up to ${fixed(o.over_percent, 0)}% are not remarked on.${o.differ ? '' : ' That does not prove that the two are the same sample.'}`));
}

function tableOf(o) {
  const list = W.all ? o.peaks : o.peaks.filter((p) => p.kind !== 'same'), unit = (r) => (r.units ? ` (${r.units} × ${along2() === 'min' ? 's' : along2()})` : '');
  const rows = () => [['Peak', 'What', `Time in reference (${along2()})`, `Time in run (${along2()})`, `Area in reference${unit(o.reference)}`, `Area in run${unit(o.run)}`, 'Change in area (%)', 'Change without the size of the run (%)', 'Share in reference (%)', 'Share in run (%)', 'Why'],
    ...list.map((p) => [pairPeak(p), KIND[p.kind][0], p.reference?.at_min ?? null, p.run?.at_min ?? null, p.reference?.area ?? null, p.run?.area ?? null, p.change_percent, p.sized_percent, p.reference?.share_percent ?? null, p.run?.share_percent ?? null, p.why])];
  const cell = (v, show) => el('td', {}, v == null ? '' : show(v)), named = o.peaks.some((p) => p.name), change = (p) => { if (p.kind === 'uncertain') return ''; const v = o.size_taken_out ? p.sized_percent : p.change_percent; return v == null ? '' : `${signed(v, Math.abs(v) < 10 ? 1 : 0) || '0.0'}%`; };
  return el('div', {}, el('div', { className: 'tw-tools' }, el('h2', {}, 'Peak by peak'),
    el('label', { className: 'tick' }, el('input', { type: 'checkbox', checked: W.lined, onchange: (e) => { W.lined = e.target.checked; render(); } }), 'Line up'),
    el('label', { className: 'tick', title: 'When nearly every peak changed by one factor, that is the injection and not the sample' }, el('input', { type: 'checkbox', checked: W.sized, onchange: (e) => { W.sized = e.target.checked; render(); } }), 'Take out injection size'),
    select('Smallest change to remark on', [1, 2, 5, 10, 20].map((v) => [v, `Over ${v}%`]), W.over, (v) => { W.over = v; render(); }, { className: 'auto' }),
    button(W.all ? 'Only differences' : 'Every peak', () => { W.all = !W.all; render(); }), button('Save as CSV', () => saveTable(rows(), 'two runs compared')), button('Copy', () => copyTable(rows()), { className: 'btn quiet' })),
  el('div', { className: 'tw-scroll' }, el('table', { className: 'fit', id: 'two-table' }, heads([[named ? 'Peak' : 'Time', 'l'], ['What', 'l'], 'Reference', 'Run', [o.size_taken_out ? 'Change, sized' : 'Change', '', o.size_taken_out ? `After the size of the whole run (${fixed(100 * o.size, 0)}%) is taken out` : 'Of the area'], ['Share', '', 'Part of all peak area in the reference'], ['Share in run', '', 'Part of all peak area in the run'], ['', 'l']]),
    el('tbody', {}, list.map((p) => { const i = o.peaks.indexOf(p); return el('tr', { 'aria-selected': String(W.at === i), onclick: () => lookAtPair(i) }, el('td', { className: 'l' }, el('button', { type: 'button', title: `${fixed(p.at_min, 3)} ${along2()}` }, pairPeak(p))), el('td', { className: 'l' }, el('span', { className: `tw-kind ${p.kind === 'uncertain' ? 'unsure' : KIND[p.kind]?.[1] ?? 'even'}` }, p.kind === 'uncertain' ? 'Not sure' : KIND[p.kind]?.[0] ?? 'Same')), cell(p.reference?.area, size), cell(p.run?.area, size), el('td', {}, change(p)), cell(p.reference?.share_percent, (v) => `${fixed(v, 2)}%`), cell(p.run?.share_percent, (v) => `${fixed(v, 2)}%`), el('td', { className: 'tw-why' }, p.why && `${p.why}.`)); })))));
}
/** Brings one peak into the middle of the picture. */
function lookAtPair(i) {
  const o = W.out, p = o.peaks[i], c = p.reference ?? p.run, half = Math.max(4 * (c.end_min - c.start_min), (o.to_min - o.from_min) / 14);
  W.at = i; W.x = [Math.max(o.from_min, p.at_min - half), Math.min(o.to_min, p.at_min + half)];
  say(`${pairPeak(p)}. ${KIND[p.kind][0]}. ${p.why}`); render();
}

// The picture -----------------------------------------------------------

function paintTwo() {
  const canvas = $('#two');
  if (!canvas || !W.out || S.tab !== 'Compare') return;
  bindTwo(canvas);
  const { ctx, w, h } = fitCanvas(canvas), o = W.out, c = colours(), g = o.grid, more = themed(MORE), less = themed(LESS), mirror = W.way === 'Mirrored';
  const left = 46, right = w - 8, iw = right - left, top = 26, foot = 34, strip = 58, base = h - foot, body = base - strip - 10, [x0, x1] = W.x ?? [o.from_min, o.to_min];
  const x = (t) => left + ((t - x0) / (x1 - x0)) * iw, t = (px) => x0 + ((px - left) / iw) * (x1 - x0);
  const hh = heights(), high = (W.high ?? (hh.low ? 'Small' : 'Full')) === 'Small' && hh.low ? hh.low : hh.most * 1.06;
  const mid = mirror ? (top + body) / 2 : body, room = mirror ? mid - top - 4 : body - top, up = (v) => mid - (Math.min(v, high * 1.2) / high) * room, down = (v) => (mirror ? mid + (Math.min(v, high * 1.2) / high) * room : up(v));
  W.map = { x, t, left, right, top, base };
  const font = (weight = 400, px = 11) => { ctx.font = `${weight} ${px}px ${FONT}`; };
  const [a, b] = o.trace, from = Math.max(0, Math.floor((x0 - g.start_min) / g.step_min)), to = Math.min(g.points - 1, Math.ceil((x1 - g.start_min) / g.step_min)), at = (k) => g.start_min + k * g.step_min;
  const per = Math.max(1, Math.floor((to - from) / (iw * 2)));
  // Lowest and highest of every few points, so a spike never vanishes.
  const line = (v, y) => { ctx.beginPath(); let pen = false; for (let k = from; k <= to; k += per) { let lo = null, hi = null; for (let q = k; q < Math.min(k + per, to + 1); q++) if (v[q] != null) { if (lo == null || v[q] < v[lo]) lo = q; if (hi == null || v[q] > v[hi]) hi = q; } if (lo == null) { pen = false; continue; } for (const q of lo < hi ? [lo, hi] : lo > hi ? [hi, lo] : [lo]) { if (pen) ctx.lineTo(x(at(q)), y(v[q])); else ctx.moveTo(x(at(q)), y(v[q])); pen = true; } } };
  const area = (v, y, s, e) => { const i0 = Math.max(from, Math.ceil((s - g.start_min) / g.step_min)), i1 = Math.min(to, Math.floor((e - g.start_min) / g.step_min)); if (i1 <= i0) return; ctx.beginPath(); ctx.moveTo(x(at(i0)), mid); for (let k = i0; k <= i1; k++) ctx.lineTo(x(at(k)), y(Math.max(0, v[k] ?? 0))); ctx.lineTo(x(at(i1)), mid); ctx.closePath(); ctx.fill(); };
  const own = (q) => [q.start_min, q.end_min].map((s) => o.at + o.by * s);

  ctx.fillStyle = c.wash; ctx.fillRect(left, top, iw, body - top);
  ctx.save(); ctx.beginPath(); ctx.rect(left, top, iw, base - top); ctx.clip();
  const chosen = o.peaks[W.at]; if (chosen) { const q = chosen.reference ? [chosen.reference.start_min, chosen.reference.end_min] : own(chosen.run); ctx.fillStyle = c.focus; ctx.globalAlpha = 0.08; ctx.fillRect(x(q[0]), top, x(q[1]) - x(q[0]), base - top); ctx.globalAlpha = 1; }
  // A peak taller than the picture ends at its edge.
  ctx.beginPath(); ctx.rect(left, top, iw, body - top); ctx.clip();
  // What differs is filled in, on the side where there is more of it.
  for (const p of o.peaks) {
    if (!tells(p)) continue;
    ctx.fillStyle = KIND[p.kind][1] === 'up' ? more : less; ctx.globalAlpha = 0.5;
    if (p.reference && (mirror || p.kind === 'gone' || p.kind === 'less')) area(a, up, p.reference.start_min, p.reference.end_min);
    if (p.run && (mirror || p.kind === 'new' || p.kind === 'more')) area(b, down, ...own(p.run));
    ctx.globalAlpha = 1;
  }
  ctx.lineJoin = 'round'; ctx.lineWidth = 1.4;
  line(a, up); ctx.strokeStyle = mirror ? c.ink : c.soft; ctx.stroke();
  line(b, down); ctx.strokeStyle = c.ink; ctx.stroke();
  if (mirror) { ctx.strokeStyle = c.axis; ctx.lineWidth = 1; ctx.beginPath(); ctx.moveTo(left, Math.round(mid) + 0.5); ctx.lineTo(right, Math.round(mid) + 0.5); ctx.stroke(); }

  ctx.restore(); ctx.save(); ctx.beginPath(); ctx.rect(left, top, iw, base - top); ctx.clip();

  // The difference, on a scale of its own.
  const s0 = body + 10, sm = s0 + strip / 2, gap = a.map((v, k) => (v == null || b[k] == null ? null : b[k] - v)), most = high * 0.6, d = (v) => sm - Math.max(-1, Math.min(1, v / most)) * (strip / 2 - 3);
  for (const [sign, fill] of [[1, more], [-1, less]]) { ctx.fillStyle = fill; ctx.globalAlpha = 0.75; ctx.beginPath(); ctx.moveTo(x(at(from)), sm); for (let k = from; k <= to; k++) ctx.lineTo(x(at(k)), d(sign > 0 ? Math.max(0, gap[k] ?? 0) : Math.min(0, gap[k] ?? 0))); ctx.lineTo(x(at(to)), sm); ctx.closePath(); ctx.fill(); ctx.globalAlpha = 1; }
  ctx.strokeStyle = c.grid; ctx.lineWidth = 1; ctx.beginPath(); ctx.moveTo(left, Math.round(sm) + 0.5); ctx.lineTo(right, Math.round(sm) + 0.5); ctx.stroke();

  // Names of what differs, where it is. The largest difference finds its place first.
  const main = o.peaks.reduce((m, p) => ((p.reference?.area ?? 0) > (m?.reference?.area ?? 0) ? p : m), null);
  const used = [], weight = (p) => Math.max(p.run?.area ?? 0, p.reference?.area ?? 0), label = (text, px, py, bold, fill) => { font(bold ? 600 : 400); const half = ctx.measureText(text).width / 2, cx = Math.max(left + half + 5, Math.min(right - half - 5, px)); if (used.some(([l, r, y]) => cx - half < r + 6 && cx + half > l - 6 && Math.abs(y - py) < 14)) return false; used.push([cx - half, cx + half, py]); ctx.textAlign = 'center'; ctx.textBaseline = 'middle'; ctx.lineWidth = 3; ctx.strokeStyle = c.wash; ctx.strokeText(text, cx, py); ctx.fillStyle = fill; ctx.fillText(text, cx, py); return true; };
  font(600); for (const [text, y] of mirror ? [[o.reference.name, top + 12], [o.run.name, body - 11]] : []) { used.push([left, left + 16 + ctx.measureText(text).width, y]); ctx.textAlign = 'left'; ctx.textBaseline = 'middle'; ctx.lineWidth = 3; ctx.strokeStyle = c.wash; ctx.strokeText(text, left + 9, y); ctx.fillStyle = c.ink; ctx.fillText(text, left + 9, y); }
  for (const p of [...o.peaks].sort((q, r) => tells(r) - tells(q) || weight(r) - weight(q))) {
    const px = x(p.at_min); if (px < left || px > right || (!tells(p) && p !== chosen && (!p.name || (w < 560 && p !== main)))) continue;
    const change = p.sized_percent, word = p.kind === 'uncertain' ? '' : p.kind === 'new' ? 'new' : p.kind === 'gone' ? 'gone' : tells(p) ? `${change > 0 ? '+' : '−'}${fixed(Math.abs(change), 0)}%` : '', text = [pairPeak(p), word].filter(Boolean).join(' '), below = mirror && KIND[p.kind][1] === 'up';
    const v = below ? (p.run.height / o.size) : Math.max(p.reference?.height ?? 0, mirror ? 0 : (p.run?.height ?? 0) / o.size), y = below ? Math.min(body - 9, down(v) + 11) : Math.max(top + 10, up(v) - 10);
    for (const k of [0, 14, 28, 42]) if (label(text, px, below ? y - k : y - k > top + 9 ? y - k : y + k, tells(p), tells(p) ? (KIND[p.kind][1] === 'up' ? more : less) : c.soft)) break;
  }
  if (W.hover != null) { ctx.strokeStyle = c.axis; ctx.setLineDash([3, 3]); ctx.beginPath(); ctx.moveTo(x(W.hover), top); ctx.lineTo(x(W.hover), base); ctx.stroke(); ctx.setLineDash([]); }
  if (W.drag?.b != null) { ctx.fillStyle = c.focus; ctx.globalAlpha = 0.14; ctx.fillRect(x(Math.min(W.drag.a, W.drag.b)), top, Math.abs(x(W.drag.b) - x(W.drag.a)), base - top); ctx.globalAlpha = 1; }
  ctx.restore();

  // What the pointer is on, or what the colours mean.
  ctx.textBaseline = 'middle'; ctx.textAlign = 'left'; font();
  if (W.hover != null) {
    const k = Math.max(0, Math.min(g.points - 1, Math.round((W.hover - g.start_min) / g.step_min))), show = (v) => (v == null ? 'nothing' : fixed(v, 2));
    ctx.fillStyle = c.soft; ctx.fillText(`${fixed(W.hover, 2)} ${along2()}   reference ${show(a[k])}   run ${show(b[k])}`, left, 11);
  } else {
    let px = left; const item = (fill, text) => { ctx.fillStyle = fill; ctx.fillRect(px, 6, 14, 10); px += 20; ctx.fillStyle = c.soft; ctx.fillText(text, px, 11); px += ctx.measureText(text).width + 16; };
    if (!mirror) { item(c.soft, w < 560 ? 'Reference' : o.reference.name); item(c.ink, w < 560 ? 'Run' : o.run.name); }
    item(more, w < 560 ? 'More' : 'More in the run, or new'); item(less, w < 560 ? 'Less' : 'Less in the run, or gone');
  }
  // Heights and time.
  ctx.fillStyle = c.soft; ctx.textAlign = 'right'; font(400, 10.5);
  const vt = ticks(0, high, mirror ? 3 : 5), vtext = axisText(vt); vt.forEach((v, i) => { if (v > high) return; ctx.fillText(vtext[i], left - 6, up(v)); if (mirror && v > 0) ctx.fillText(vtext[i], left - 6, down(v)); });
  font(); ctx.strokeStyle = c.axis; ctx.lineWidth = 1; ctx.textBaseline = 'top'; ctx.fillText(along2() === 'min' ? 'minutes' : along2(), right, base + 19); ctx.textAlign = 'center';
  const xt = ticks(x0, x1, iw / 90), texts = axisText(xt); ctx.beginPath(); ctx.moveTo(left, base + 0.5); ctx.lineTo(right, base + 0.5); xt.forEach((v) => { const p = Math.round(x(v)) + 0.5; ctx.moveTo(p, base); ctx.lineTo(p, base + 4); }); ctx.stroke();
  xt.forEach((v, i) => ctx.fillText(texts[i], Math.max(left + 6, Math.min(right - 8, x(v))), base + 7));
  ctx.textAlign = 'left'; ctx.fillText('Difference', left + 6, s0 + 1);
}

let twoWaits = false;
const paintTwoSoon = () => { if (twoWaits) return; twoWaits = true; requestAnimationFrame(() => { twoWaits = false; paintTwo(); }); };
addEventListener('resize', paintTwoSoon);
function bindTwo(canvas) {
  if (canvas.bound) return;
  canvas.bound = true;
  const place = (e) => { const b = canvas.getBoundingClientRect(), px = e.clientX - b.left, m = W.map; return { px, t: m.t(Math.max(m.left, Math.min(m.right, px))) }; };
  canvas.addEventListener('pointerdown', (e) => { if (e.button) return; const p = place(e); W.drag = { a: p.t, px: p.px, b: null }; canvas.setPointerCapture(e.pointerId); });
  canvas.addEventListener('pointermove', (e) => { const p = place(e); if (W.drag && Math.abs(p.px - W.drag.px) > 6) W.drag.b = p.t; W.hover = p.t; paintTwoSoon(); });
  canvas.addEventListener('pointerup', (e) => {
    const p = place(e), d = W.drag; W.drag = null;
    if (d?.b != null) { const [a, b] = [Math.min(d.a, d.b), Math.max(d.a, d.b)]; if (b - a > 4 * W.out.grid.step_min) W.x = [a, b]; W.hover = null; render(); return; }
    const o = W.out, i = o.peaks.findIndex((q) => { const s = q.reference ? [q.reference.start_min, q.reference.end_min] : [q.run.start_min, q.run.end_min].map((v) => o.at + o.by * v); return p.t >= s[0] && p.t <= s[1]; });
    if (!e.button) { W.at = i < 0 ? null : i; if (i >= 0) say(`${pairPeak(o.peaks[i])}. ${KIND[o.peaks[i].kind][0]}. ${o.peaks[i].why}`); render(); }
  });
  canvas.addEventListener('pointercancel', () => { W.drag = null; paintTwoSoon(); });
  canvas.addEventListener('pointerleave', () => { if (!W.drag) { W.hover = null; paintTwoSoon(); } });
  canvas.addEventListener('dblclick', () => { W.x = null; W.at = null; render(); });
}
addEventListener('keydown', (e) => {
  if (S.tab !== 'Compare' || !W.out || $('.veil') || e.metaKey || e.ctrlKey || e.altKey || !/^(BODY|CANVAS)$/.test(document.activeElement?.tagName ?? 'BODY')) return;
  if (e.key === 'Escape' && (W.x || W.at != null)) { W.x = null; W.at = null; render(); return; }
  const way = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key], list = W.out.peaks.map((p, i) => i).filter((i) => W.out.peaks[i].kind !== 'same');
  if (!way || !list.length) return;
  e.preventDefault(); const k = list.indexOf(W.at); lookAtPair(list[k < 0 ? (way > 0 ? 0 : list.length - 1) : (k + way + list.length) % list.length]);
});

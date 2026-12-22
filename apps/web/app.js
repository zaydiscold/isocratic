import { call, start } from './engine.js';
import { NAMES, PALETTE, SvgPen, drawCurve, drawMany, drawMap, drawRun, fitCanvas, frame, ink, label } from './plot.js';

const $ = (q) => document.querySelector(q);
const app = $('#app');

// Builds elements. Text from files only ever lands in text nodes.
function el(tag, props = {}, ...kids) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (v == null || v === false) continue;
    if (k.startsWith('on')) node.addEventListener(k.slice(2), v);
    else if (k === 'style') node.style.cssText = v;
    else if (k in node && k !== 'list' && !k.startsWith('aria')) node[k] = v;
    else node.setAttribute(k, v);
  }
  node.append(...kids.flat(9).filter((x) => x != null && x !== false));
  return node;
}

const num = (v, places = 2) => (v == null || !Number.isFinite(v) ? '' : v.toLocaleString('en-US', { minimumFractionDigits: places, maximumFractionDigits: places }));
const amountText = (v) => (v == null ? '' : num(v, Math.abs(v) >= 100 ? 1 : Math.abs(v) >= 10 ? 2 : 3));

const BLANK_METHOD = () => ({
  integration: { peak_width_min: 0.08, slope: null, min_height: null, from_min: null, to_min: null, overlap: 'drop' },
  compounds: [],
  calibration: { curve: 'linear', weight: '1/x', height: false, unit: '' },
  void_min: null,
  limits: { min_resolution: 1.5, max_tailing: 2, min_plates: 2000, min_signal_to_noise: 10, min_r2: 0.995, max_error_percent: 15 },
});

const S = {
  name: 'Untitled', runs: [], method: BLANK_METHOD(), trail: [], out: null, tab: 'Review', mode: 'One', tool: null,
  run: 0, peak: null, view: null, hover: null, draft: null, past: [], next: [], who: localStorage.getItem('isocratic-who') || 'Analyst', dirty: false, place: null,
};
// Present only inside the desktop app.
const native = window.__TAURI__;
const now = () => S.runs[S.run];
const result = (r = now()) => S.out?.runs.find((x) => x.id === r?.id);
const colourOf = (c) => PALETTE[c % PALETTE.length];
const compoundAt = (res, k) => res?.amounts.findIndex((a) => a.peak === k && k != null) ?? -1;
const median = (v) => { const a = Float64Array.from(v).sort(); return a[a.length >> 1]; };

// Work ------------------------------------------------------------------

function compute() {
  S.out = S.runs.length ? call('process', { method: S.method, runs: S.runs.map(({ id, trace, role, amount, edits, skip }) => ({ id, signal: trace, role, amount, edits, skip })) }) : null;
  const n = result()?.peaks.length ?? 0;
  if (S.peak != null && S.peak >= n) S.peak = null;
}

const snapshot = () => JSON.stringify({ method: S.method, runs: S.runs.map(({ id, trace, kept, role, amount, edits, skip }) => ({ id, trace, kept, role, amount, edits, skip })) });
function restore(text) {
  const p = JSON.parse(text);
  S.method = p.method;
  for (const q of p.runs) { const r = S.runs.find((x) => x.id === q.id); if (r) { Object.assign(r, q); show(r); } }
}

// A run can hold several detector signals. One is worked on at a time, each with its own hand edits.
function show(r) { r.signal = r.run.signals[r.trace]; r.floor = median(r.signal.values); }
const traceNames = () => [...new Set(S.runs.flatMap((r) => r.run.signals.map((s) => s.name)))];
function useTrace(name) {
  change('Change detector signal', name, () => {
    for (const r of S.runs) {
      const i = r.run.signals.findIndex((s) => s.name === name);
      if (i < 0 || i === r.trace) continue;
      r.kept[r.trace] = r.edits; r.edits = r.kept[i] ?? []; r.trace = i; show(r);
    }
  });
  home(); render();
  const missing = S.runs.filter((r) => r.signal.name !== name).length;
  if (missing) toast(`${missing} of ${S.runs.length} runs do not have ${name} and stay on their own signal`);
}

function log(action, detail = '', more = {}) {
  S.trail.push(call('record', { previous: S.trail.at(-1)?.hash ?? '', entry: { action, detail, ...more, who: S.who, when: new Date().toISOString(), engine: version } }));
  S.dirty = true;
}

function change(action, detail, work) {
  const before = snapshot();
  work();
  try { compute(); } catch (e) { restore(before); compute(); toast(e.message); render(); return; }
  S.past.push(before); S.next = [];
  log(action, detail);
  render();
}
function step(from, to, word) {
  if (!from.length) return;
  to.push(snapshot()); restore(from.pop()); compute(); log(word); render();
}
const undo = () => step(S.past, S.next, 'Undo');
const redo = () => step(S.next, S.past, 'Redo');

function addRun(run, extra = {}) {
  const r = { id: run.id, run, trace: 0, kept: {}, role: 'unknown', amount: null, edits: [], skip: [], ...extra };
  if (!run.signals[r.trace]) r.trace = 0;
  show(r); S.runs.push(r);
}

// A name such as "Standard 25 ppm" says what the run is for.
function guess(name) {
  const t = name.toLowerCase().replace(/(\d),(\d)/g, '$1.$2');
  if (/\b(blank|meoh|solvent)\b/.test(t)) return { role: 'blank' };
  const a = t.match(/(\d+(?:\.\d+)?)\s*[-_ ]?(ppm|ppb|mg|ug|µg|ng|um|µm|mm)\b/);
  const role = /\b(qc|check|ccv)\b/.test(t) ? 'check' : a || /\b(std|standard|cal)\b/.test(t) ? 'standard' : 'unknown';
  return { role: role === 'standard' && !a ? 'unknown' : role, amount: a && role !== 'unknown' ? +a[1] : null, unit: a?.[2] };
}

const toBase64 = (bytes) => { let s = ''; for (let i = 0; i < bytes.length; i += 32768) s += String.fromCharCode(...bytes.subarray(i, i + 32768)); return btoa(s); };
const fromBase64 = (s) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));

async function openFiles(files) {
  files.sort((a, b) => (a.webkitRelativePath || a.name).localeCompare(b.webkitRelativePath || b.name, 'en'));
  const bad = [], fresh = [], empty = new Set(), reports = new Map(), dirOf = (path) => path.match(/(.*\.d)\//i)?.[1];
  for (const f of files) {
    const path = f.webkitRelativePath || f.name;
    try {
      const bytes = new Uint8Array(await f.arrayBuffer());
      if (/\.(isocratic|json)$/i.test(f.name)) { const p = JSON.parse(new TextDecoder().decode(bytes)); if (await settled()) openProject(p, f.name.replace(/\.[^.]+$/, '')); return; }
      if (/report\.txt$/i.test(f.name) && files.length > 1) { if (dirOf(path)) reports.set(dirOf(path), call('report', {}, bytes)[0]?.peaks ?? []); continue; }
      if (/\.(pdf|xml|m|reg|ini)$/i.test(f.name) && files.length > 1) continue;
      const dir = dirOf(path), twin = dir && fresh.find((x) => x.dir === dir);
      if (dir && !/\.(ch|cdf|csv|txt)$/i.test(f.name)) { empty.add(dir); continue; }
      const name = dir ? `${dir.split('/').pop()}/${f.name}` : f.name;
      const run = call('open', { name, join: twin?.run.id }, bytes);
      if (twin) { twin.run = run; twin.also.push(toBase64(bytes)); continue; }
      const g = guess(run.sample || run.file);
      fresh.push({ run, g, dir, also: [], data: toBase64(bytes) });
    } catch (e) { bad.push(`${f.name}: ${e.message}`); }
  }
  for (const d of empty) if (!fresh.some((f) => f.dir === d)) bad.push(`${d.split('/').pop()} holds no detector signal this version can read`);
  for (const f of fresh) if (reports.get(f.dir)?.length) f.run.vendor = reports.get(f.dir);
  if (fresh.length) {
    const first = !S.runs.length;
    const place = (x) => x.run.sample.replace(/(\d),(\d)/g, '$1.$2').split(/(\d+(?:\.\d+)?)/).map((v, i) => (i % 2 ? +v : v.toLowerCase()));
    fresh.sort((x, y) => { const p = place(x), q = place(y); for (let i = 0; i < Math.min(p.length, q.length); i++) if (p[i] !== q[i]) return p[i] < q[i] ? -1 : 1; return p.length - q.length; });
    for (const { run, g, data, also } of fresh) {
      if (S.runs.some((r) => r.run.sha256 === run.sha256)) { bad.push(`${run.file} is already open`); call('close', { id: run.id }); continue; }
      addRun(run, { data, also, role: g.role, amount: g.amount });
      if (g.unit && !S.method.calibration.unit) S.method.calibration.unit = g.unit;
      log('Open file', `${[run, ...run.also].map((x) => `${x.file} (${x.sha256.slice(0, 12)})`).join(', ')}`);
    }
    if (first) { S.name = fresh.length > 1 ? 'New sequence' : fresh[0].run.sample; home(); }
    S.past = []; S.next = [];
    compute();
  }
  render();
  if (bad.length) toast(bad.slice(0, 3).join('. ') + (bad.length > 3 ? `. ${bad.length - 3} more` : ''));
}

function reset() {
  for (const r of S.runs) call('close', { id: r.id });
  Object.assign(S, { runs: [], method: BLANK_METHOD(), trail: [], out: null, run: 0, peak: null, past: [], next: [], view: null, tab: 'Review', mode: 'One', tool: null, place: null });
}
const merge = (base, over) => { for (const [k, v] of Object.entries(over ?? {})) base[k] = v && typeof v === 'object' && !Array.isArray(v) && base[k] ? merge(base[k], v) : v; return base; };

async function openDemo() {
  if (!(await settled())) return;
  reset();
  const d = call('demo');
  d.runs.forEach((r, i) => addRun(r.run, { role: r.role, amount: r.amount, demo: i }));
  S.method = merge(BLANK_METHOD(), d.method);
  S.name = 'Coffee and tea (demo)';
  log('Open demo', 'Synthetic data');
  S.run = 8; compute(); home();
  S.peak = result().amounts.findLast((a) => a.peak != null)?.peak ?? null;
  S.dirty = false; render();
}

// True when it is fine to leave the open sequence: nothing to save, saved now, or let go on purpose.
async function settled() {
  if (!S.dirty) return true;
  const title = `Save “${S.name}”?`, text = 'Your latest changes are not in a file yet.', yes = 'Save', no = 'Don’t save', cancel = 'Keep working';
  const answer = native ? await native.dialog.message(text, { title, kind: 'warning', buttons: { yes, no, cancel } }) : await choose(title, text, [yes, no, cancel]);
  if (answer === 'Yes' || answer === yes) return saveProject();
  return answer === 'No' || answer === no;
}

// Saving again goes to the same file without asking, unless a new place is wanted.
async function saveProject(elsewhere) {
  if (S.saving) return false;
  S.saving = true;
  try {
    const place = (elsewhere !== true && S.place) || await choosePlace(`${S.name}.isocratic`);
    if (!place) return false;
    if (native) { S.place = place; S.name = place.name; }
    const runs = S.runs.map((r) => ({ file: r.run.file, sha256: r.run.sha256, role: r.role, amount: r.amount, edits: r.edits, skip: r.skip, signal: r.trace, kept: r.kept, vendor: r.run.vendor, ...(r.demo != null ? { demo: r.demo } : { data: r.data, also: r.run.also.map((x, i) => ({ ...x, data: r.also[i] })) }) }));
    log('Save project', '', call('seal', { method: S.method, runs }));
    await writeTo(place, JSON.stringify({ format: 'isocratic-project', version: 1, name: S.name, method: S.method, runs, trail: S.trail }), 'application/json');
    S.dirty = false; render(); toast(`Saved ${S.name}`); return true;
  } finally { S.saving = false; }
}

const PROBLEM = 'Opened with a problem';

function openProject(p, name = p.name ?? 'Project') {
  if (p.format !== 'isocratic-project' || !Array.isArray(p.runs)) throw new Error('This is not an Isocratic project');
  const sound = call('verify', p);
  reset();
  let demo; const changed = [];
  for (const r of p.runs) {
    let run = r.demo != null ? (demo ??= call('demo')).runs[r.demo].run : call('open', { name: r.file }, fromBase64(r.data));
    if (r.sha256 && run.sha256 !== r.sha256) changed.push(r.file);
    for (const x of r.also ?? []) { run = call('open', { name: x.file, join: run.id }, fromBase64(x.data)); if (run.also.at(-1).sha256 !== x.sha256) changed.push(x.file); }
    if (Array.isArray(r.vendor)) run.vendor = r.vendor;
    addRun(run, { role: r.role, amount: r.amount ?? null, edits: r.edits ?? [], skip: r.skip ?? [], trace: r.signal ?? 0, kept: r.kept ?? {}, ...(r.demo != null ? { demo: r.demo } : { data: r.data, also: (r.also ?? []).map((x) => x.data) }) });
  }
  S.method = merge(BLANK_METHOD(), p.method); S.trail = p.trail ?? []; S.name = name;
  const problems = [sound.problem, changed.length && `these files changed: ${changed.join(', ')}`].filter(Boolean).join('. Also, ');
  // Written into the trail, so saving again cannot hide it.
  if (problems) log(PROBLEM, problems);
  compute(); home(); S.dirty = false; render();
  if (problems) toast(`Careful with this project: ${problems}`);
}

// A place is somewhere the person chose to save: a file in the desktop app, Downloads in a browser.
async function choosePlace(wanted) {
  const name = wanted.replace(/[/\\:]/g, '-');
  return native ? native.core.invoke('choose_place', { name }) : { name };
}
const writeTo = async (place, body, type) => (native ? native.core.invoke('save_text', { id: place.id, body }) : download(place.name, body, type));
async function saveText(name, body, type) { const place = await choosePlace(name); if (place) await writeTo(place, body, type); }

function download(name, body, type) {
  const a = el('a', { href: URL.createObjectURL(new Blob([body], { type })), download: name });
  a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 4000);
}

function exportResults() {
  const quote = (v) => { let s = v == null ? '' : String(v); if (/^[=+@\t]|^-(?![\d.])/.test(s)) s = `'${s}`; return /[",\n]/.test(s) ? `"${s.replaceAll('"', '""')}"` : s; };
  const rows = [['Run', 'File', 'Role', 'Compound', 'Retention (min)', 'Area', 'Height', 'Area %', `Amount${S.method.calibration.unit ? ` (${S.method.calibration.unit})` : ''}`, 'Note', 'Tailing', 'Plates', 'Resolution', 'S/N', 'Set by hand', 'Warnings', 'SHA-256']];
  S.runs.forEach((r, i) => { const res = result(r); res.peaks.forEach((p, k) => { const a = res.amounts[compoundAt(res, k)]; rows.push([i + 1, r.run.file, r.role, a?.compound, p.retention_min, p.area, p.height, p.area_percent, a?.amount, a?.note, p.tailing, p.plates, p.resolution, p.signal_to_noise, p.manual ? 'yes' : 'no', p.warnings.join('; '), r.run.sha256]); }); });
  saveText(`${S.name}.csv`, rows.map((r) => r.map(quote).join(',')).join('\n'), 'text/csv');
}

// Chart -----------------------------------------------------------------

function fullView() {
  if (S.mode !== 'One') {
    const list = S.runs.map((r) => r.signal), x1 = Math.max(...list.map((s) => s.start_min + s.step_min * (s.values.length - 1)));
    const from = S.method.integration.from_min ?? 0; let top = 1;
    for (const r of S.runs) { const s = r.signal; for (let i = Math.max(0, Math.round((from - s.start_min) / s.step_min)); i < s.values.length; i++) top = Math.max(top, s.values[i] - r.floor); }
    return { x0: Math.min(...list.map((s) => s.start_min)), x1, y0: -top * 0.04, y1: top * 1.08 };
  }
  const s = now().signal, res = result(), x0 = s.start_min, x1 = s.start_min + s.step_min * (s.values.length - 1);
  return { x0, x1, ...heightFor(s, x0, x1, res) };
}
function heightFor(s, x0, x1, res) {
  const from = Math.max(x0, S.method.integration.from_min ?? -Infinity), to = Math.min(x1, S.method.integration.to_min ?? Infinity);
  let lo = Infinity, hi = -Infinity;
  for (let i = Math.max(0, Math.round((from - s.start_min) / s.step_min)); i < s.values.length && s.start_min + i * s.step_min <= to; i++) { lo = Math.min(lo, s.values[i]); hi = Math.max(hi, s.values[i]); }
  if (!(hi > lo)) { lo = 0; hi = 1; }
  // A flat trace should look flat, not like magnified noise.
  const room = Math.max(hi - lo, (res?.noise ?? 0) * 60);
  return { y0: lo - room * 0.05, y1: lo + room * 1.12 };
}
const home = () => { S.view = S.runs.length ? fullView() : null; };
function zoomTo(p) {
  const w = (p.width_half_min ?? 0.1) * 9, x0 = p.retention_min - w / 2, x1 = p.retention_min + w / 2, low = Math.min(...p.baseline);
  S.view = { x0, x1, y0: low - p.height * 0.08, y1: low + p.height * 1.16 };
}

let geometry = null, mapRow = null;
function paint() {
  if (!S.runs.length) return;
  if (S.tab === 'Review') {
    const chart = $('#chart'), map = $('#map');
    if (!chart) return;
    const { ctx, w, h } = fitCanvas(chart);
    geometry = S.mode === 'One' ? drawRun(ctx, w, h, single()) : drawMany(ctx, w, h, many());
    if (map) mapRow = drawMap(map, { rows: S.runs.map((r) => ({ id: r.id, signal: r.signal, floor: r.floor, top: Math.max(0, ...(result(r)?.peaks ?? []).map((p) => p.height)) })), view: S.view, right: S.mode === 'Stacked' ? NAMES : undefined, current: now().id, marks: S.method.compounds.map((c, i) => ({ t: c.retention_min, colour: colourOf(i) })) }).row;
    const mini = $('#mini'); if (mini) paintMini(mini);
  }
  if (S.tab === 'Calibration') document.querySelectorAll('canvas[data-curve]').forEach((c) => {
    const i = +c.dataset.curve, { ctx, w, h } = fitCanvas(c);
    c.spots = drawCurve(ctx, w, h, { curve: S.out.curves[i], colour: colourOf(i), unit: S.method.calibration.unit, unknowns: unknownsFor(i) });
  });
}
const single = (forPaper = false, r = now(), view = S.view) => {
  const res = result(r), i = S.method.integration;
  return { signal: r.signal, view, peaks: res.peaks, selected: r === now() && !forPaper ? S.peak : null, hover: forPaper ? null : S.hover, draft: forPaper ? null : S.draft, from: i.from_min, to: i.to_min, forPaper,
    colour: (k) => { const c = compoundAt(res, k); return c < 0 ? null : colourOf(c); }, names: (k) => res.amounts[compoundAt(res, k)]?.compound };
};
const many = (forPaper = false) => ({ list: S.runs.map((r) => ({ id: r.id, signal: r.signal, floor: r.floor, name: r.run.sample })), view: S.view, stacked: S.mode === 'Stacked', current: now().id, units: now().signal.units, forPaper });
const unknownsFor = (c, id) => S.runs.filter((r) => r.role === 'unknown' || r.role === 'check').map((r) => ({ x: result(r).amounts[c]?.amount, on: r.id === id })).filter((u) => u.x > 0);
function paintMini(canvas) {
  const c = compoundAt(result(), S.peak); if (c < 0) return;
  const { ctx, w, h } = fitCanvas(canvas);
  drawCurve(ctx, w, h / 0.72, { curve: S.out.curves[c], colour: colourOf(c), unit: S.method.calibration.unit, unknowns: unknownsFor(c, now().id).filter((u) => u.on) });
}
let queued = false;
const repaint = () => { if (queued) return; queued = true; requestAnimationFrame(() => { queued = false; paint(); }); };

function bindChart(canvas) {
  let drag = null;
  const spot = (e) => { const b = canvas.getBoundingClientRect(); return { px: e.clientX - b.left, py: e.clientY - b.top }; };
  const clampT = (t) => Math.max(now().signal.start_min, Math.min(now().signal.start_min + now().signal.step_min * (now().signal.values.length - 1), t));
  canvas.addEventListener('pointerdown', (e) => {
    if (!geometry || e.button) return;
    const { px, py } = spot(e), t = geometry.t(px), p = result()?.peaks[S.peak];
    canvas.setPointerCapture(e.pointerId);
    if (S.tool === 'Split') { S.tool = null; change('Split peak', `${now().run.file} at ${t.toFixed(3)} min`, () => now().edits.push({ kind: 'split', at_min: t })); return; }
    if (S.tool === 'Integrate') { drag = { kind: 'draw', a: clampT(t) }; S.draft = [drag.a, drag.a]; return; }
    if (S.mode === 'One' && p) for (const [end, time, v] of [['start_min', p.start_min, p.baseline[0]], ['end_min', p.end_min, p.baseline[1]]]) {
      if (Math.hypot(geometry.x(time) - px, geometry.y(v) - py) < 13) { drag = { kind: 'edge', end, p: { start_min: p.start_min, end_min: p.end_min }, before: snapshot(), apex: p.retention_min }; return; }
    }
    drag = { kind: e.shiftKey ? 'pan' : 'zoom', px, py, t, view: { ...S.view }, a: t };
  });
  canvas.addEventListener('pointermove', (e) => {
    if (!geometry) return;
    const { px, py } = spot(e), t = geometry.t(px);
    S.hover = t;
    if (!drag) {
      const p = result()?.peaks[S.peak], near = S.mode === 'One' && p && [[p.start_min, p.baseline[0]], [p.end_min, p.baseline[1]]].some(([a, v]) => Math.hypot(geometry.x(a) - px, geometry.y(v) - py) < 13);
      canvas.style.cursor = near ? 'ew-resize' : 'crosshair';
    } else if (drag.kind === 'pan') {
      const d = ((drag.px - px) / geometry.iw) * (drag.view.x1 - drag.view.x0), u = ((py - drag.py) / geometry.ih) * (drag.view.y1 - drag.view.y0);
      S.view = { x0: drag.view.x0 + d, x1: drag.view.x1 + d, y0: drag.view.y0 + u, y1: drag.view.y1 + u };
    } else if (drag.kind === 'edge') {
      const other = drag.end === 'start_min' ? drag.p.end_min : drag.p.start_min, gap = now().signal.step_min * 5;
      drag.p[drag.end] = drag.end === 'start_min' ? Math.min(clampT(t), other - gap) : Math.max(clampT(t), other + gap);
      restore(drag.before); now().edits.push({ kind: 'set', ...drag.p }); drag.moved = true;
      compute(); S.peak = nearest(drag.apex, drag.p); renderSide();
    } else S.draft = [drag.a, S.tool === 'Integrate' ? clampT(t) : t];
    const s = now().signal, v = s.values[Math.round((t - s.start_min) / s.step_min)], out = $('#read');
    if (out) out.textContent = v == null ? '' : `${t.toFixed(3)} min   ${v.toFixed(2)} ${s.units}`;
    repaint();
  });
  const nearest = (t, span) => { const list = result().peaks; let best = null; list.forEach((p, k) => { const inside = p.retention_min >= span.start_min && p.retention_min <= span.end_min; if (inside && (best == null || Math.abs(p.retention_min - t) < Math.abs(list[best].retention_min - t))) best = k; }); return best; };
  canvas.addEventListener('pointerup', (e) => {
    const d = drag; drag = null; S.draft = null;
    if (!d || !geometry) return;
    const { px } = spot(e), t = geometry.t(px);
    if (d.kind === 'edge') { if (d.moved) { S.past.push(d.before); S.next = []; log('Move baseline', `${now().run.file}, ${d.p.start_min.toFixed(3)} to ${d.p.end_min.toFixed(3)} min`); render(); } return; }
    if (d.kind === 'draw') {
      S.tool = null; const a = Math.min(d.a, clampT(t)), b = Math.max(d.a, clampT(t));
      if (b - a < now().signal.step_min * 5) { render(); return; }
      change('Integrate by hand', `${now().run.file}, ${a.toFixed(3)} to ${b.toFixed(3)} min`, () => now().edits.push({ kind: 'set', start_min: a, end_min: b }));
      S.peak = nearest((a + b) / 2, { start_min: a, end_min: b }); render(); return;
    }
    if (d.kind === 'zoom' && Math.abs(px - d.px) > 6) {
      const x0 = Math.min(d.t, t), x1 = Math.max(d.t, t);
      S.view = S.mode === 'One' ? { x0, x1, ...heightFor(now().signal, x0, x1, result()) } : { ...S.view, x0, x1 };
    } else if (d.kind === 'zoom' && S.mode === 'One') { const k = result().peaks.findIndex((p) => t >= p.start_min && t <= p.end_min); S.peak = k < 0 ? null : k; }
    render();
  });
  canvas.addEventListener('pointerleave', () => { S.hover = null; repaint(); });
  canvas.addEventListener('dblclick', () => { home(); render(); });
  canvas.addEventListener('wheel', (e) => {
    if (!geometry) return; e.preventDefault();
    const { px, py } = spot(e), k = Math.exp(Math.max(-60, Math.min(60, e.deltaY)) * 0.006), v = S.view;
    if (e.altKey) { const u = geometry.v(py); S.view = { ...v, y0: u - (u - v.y0) * k, y1: u + (v.y1 - u) * k }; } else { const t = geometry.t(px), x0 = t - (t - v.x0) * k, x1 = t + (v.x1 - t) * k; if (x1 - x0 > now().signal.step_min * 12) S.view = { ...v, x0, x1 }; }
    repaint();
  }, { passive: false });
}

function saveFigure() {
  const pen = new SvgPen(960, 460);
  if (S.tab === 'Review' && S.mode === 'One') drawRun(pen, 960, 460, single(true)); else drawMany(pen, 960, 460, many(true));
  saveText(`${now().run.sample}.svg`, pen.toString(), 'image/svg+xml');
}

// Interface -------------------------------------------------------------

const button = (text, onclick, more = {}) => el('button', { className: 'btn', type: 'button', onclick, ...more }, text);
const pick = (i) => { S.run = Math.max(0, Math.min(S.runs.length - 1, i)); const was = result()?.amounts[S.last ?? 0]; S.peak = was?.peak ?? null; if (S.mode === 'One' && S.view) S.view = { ...S.view, ...heightFor(now().signal, S.view.x0, S.view.x1, result()) }; render(); };
const status = (r) => { const c = result(r)?.checks ?? []; if (S.out.problems.some((x) => x.run === r.id)) return 'bad'; return !c.length ? '' : c.every((x) => x.pass) ? 'good' : 'bad'; };
const ROLE = { standard: 'Standard', unknown: 'Unknown', check: 'Check', blank: 'Blank' };
const unit = () => (S.method.calibration.unit ? ` ${S.method.calibration.unit}` : '');

function top() {
  const bad = S.out?.failed ?? 0;
  return el('header', { className: 'top' },
    el('div', { className: 'brand' }, logo(), 'Isocratic'),
    S.runs.length > 0 && el('nav', { className: 'tabs', role: 'tablist' }, ['Review', 'Calibration', 'Results', 'Checks', 'Method', 'Audit trail'].map((t) => el('button', { role: 'tab', 'aria-selected': String(S.tab === t), onclick: () => { S.tab = t; render(); } }, t, t === 'Checks' && bad > 0 && el('span', { className: 'count' }, String(bad))))),
    el('div', { className: 'grow' }),
    S.runs.length > 0 && button(['Find a command ', el('kbd', {}, '⌘K')], palette, { className: 'btn quiet' }),
    button('Open', chooseFiles),
    S.runs.length > 0 && button('Save', saveProject),
    S.runs.length > 0 && button('Report', report, { className: 'btn solid' }));
}
function logo() {
  const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); s.setAttribute('viewBox', '0 0 26 20'); s.setAttribute('aria-hidden', 'true');
  s.innerHTML = '<path d="M1 17h5c3 0 3-15 5.500-15S14 17 17 17h8" fill="none" stroke="currentColor" stroke-width="2.200" stroke-linecap="round"/>'; return s;
}

function sideList() {
  return el('aside', { className: 'side' },
    el('div', { className: 'head' }, el('span', { title: S.name }, 'Runs '), el('small', {}, String(S.runs.length))),
    el('div', { className: 'runs' }, S.runs.map((r, i) => el('button', { className: 'run', 'aria-current': String(i === S.run), onclick: () => pick(i) },
      el('span', { className: 'n' }, String(i + 1)), el('span', { className: 'name', title: r.run.file }, r.run.sample), el('span', { className: `dot ${status(r)}`, title: { good: 'All checks pass', bad: 'A check failed' }[status(r)] ?? 'No checks' }),
      el('span', { className: 'meta' }, ROLE[r.role] + (r.amount != null ? `, ${label(r.amount, 0.01)}${unit()}` : ''), r.edits.length ? `, ${r.edits.length} edit${r.edits.length > 1 ? 's' : ''}` : '')))));
}

function review() {
  const res = result(), tools = S.mode === 'One';
  const rowHeight = Math.max(5, Math.min(13, 170 / S.runs.length));
  const map = S.runs.length > 1 && el('div', { className: 'map' }, el('canvas', { id: 'map', style: `height:${Math.round(14 + rowHeight * S.runs.length + 4)}px`, title: 'Every run, darker where more was detected. Click a row to open it.', onclick: (e) => mapRow && pick(mapRow(e.offsetY)) }));
  const chart = el('canvas', { id: 'chart', tabIndex: 0, 'aria-label': `Chromatogram of ${now().run.sample}` });
  const names = traceNames();
  bindChart(chart);
  return [
    el('div', { className: 'bar' }, el('h1', {}, S.mode === 'One' ? now().run.sample : 'All runs'),
      el('div', { className: 'seg' }, ['One', 'Overlay', 'Stacked'].map((m) => el('button', { 'aria-pressed': String(S.mode === m), onclick: () => { S.mode = m; S.tool = null; home(); render(); } }, m))),
      names.length > 1 && el('select', { className: 'trace', 'aria-label': 'Detector signal', title: 'Detector signal, for every run that has it', onchange: (e) => useTrace(e.target.value) }, names.map((n) => el('option', { value: n, selected: n === now().signal.name }, n))),
      el('span', { className: 'sep' }),
      button('Integrate', () => { S.tool = S.tool === 'Integrate' ? null : 'Integrate'; render(); }, { 'aria-pressed': String(S.tool === 'Integrate'), disabled: !tools, title: 'Draw a baseline (I)' }),
      button('Split', () => { S.tool = S.tool === 'Split' ? null : 'Split'; render(); }, { 'aria-pressed': String(S.tool === 'Split'), disabled: !tools, title: 'Cut a peak in two (S)' }),
      button('Remove', removePeak, { disabled: !tools || S.peak == null, title: 'Remove the selected peak (Delete)' }),
      el('span', { className: 'sep' }),
      button('Undo', undo, { className: 'btn quiet', disabled: !S.past.length }), button('Redo', redo, { className: 'btn quiet', disabled: !S.next.length })),
    map,
    el('div', { className: 'chart' }, chart, el('div', { className: 'read', id: 'read' }), el('div', { className: 'corner' }, button('Show all', () => { home(); render(); }, { className: 'btn quiet', title: 'Show everything (F)' }), button('Save figure', saveFigure, { className: 'btn quiet' })), S.tool && el('div', { className: 'hint' }, S.tool === 'Split' ? 'Click where the peak should be cut' : 'Drag from the start of the peak to its end')),
    el('div', { className: 'table' }, peakTable(res)),
  ];
}
function peakTable(res) {
  if (!res.peaks.length) return el('p', { className: 'lead', style: 'padding:16px' }, 'No peaks found in this run. Lower the smallest height in Method, or draw one with Integrate.');
  const L = S.method.limits;
  return el('table', {}, el('thead', {}, el('tr', {}, [['Peak', 1], ['Retention', 0], [`Amount${unit() && ` (${unit().trim()})`}`, 0], ['Area', 0], ['Area %', 0], ['Height', 0], ['Resolution', 0], ['Tailing', 0], ['Plates', 0], ['S/N', 0], ['Type', 1]].map(([t, l]) => el('th', { className: l ? 'l' : '' }, t)))),
    el('tbody', {}, res.peaks.map((p, k) => {
      const c = compoundAt(res, k), a = res.amounts[c];
      return el('tr', { className: 'pick', 'aria-selected': String(k === S.peak), onclick: () => { S.peak = k; if (c >= 0) S.last = c; render(); }, ondblclick: () => { zoomTo(p); render(); } },
        el('td', { className: 'l' }, el('span', { className: 'chip', style: `background:${c < 0 ? 'var(--line)' : colourOf(c)}` }), a?.compound ?? el('span', { className: 'dim' }, `Unknown ${k + 1}`), p.warnings.length > 0 && el('span', { className: 'care', title: p.warnings.join('\n') }, '  ⚠')),
        el('td', {}, num(p.retention_min, 3)), el('td', { title: a?.note ?? '' }, amountText(a?.amount), a?.note && el('span', { className: 'care' }, ' *')), el('td', {}, num(p.area)), el('td', { className: 'soft' }, num(p.area_percent)), el('td', {}, num(p.height)),
        el('td', { className: c >= 0 && p.resolution < L.min_resolution ? 'no' : '' }, num(p.resolution)), el('td', { className: c >= 0 && p.tailing > L.max_tailing ? 'no' : '' }, num(p.tailing)), el('td', { className: c >= 0 && p.plates < L.min_plates ? 'no' : '' }, num(p.plates, 0)), el('td', {}, num(p.signal_to_noise, 0)), el('td', { className: 'l soft' }, p.manual ? `${p.kind}, by hand` : p.kind));
    })));
}
const removePeak = () => { const p = result()?.peaks[S.peak]; if (p) { change('Remove peak', `${now().run.file} at ${p.retention_min.toFixed(3)} min`, () => now().edits.push({ kind: 'remove', start_min: p.retention_min - 1e-6, end_min: p.retention_min + 1e-6 })); S.peak = null; render(); } };

// What the instrument's own software said about the same peak.
function beside(r, p) {
  const v = (r.run.vendor ?? []).reduce((a, b) => (!a || Math.abs(b.retention_min - p.retention_min) < Math.abs(a.retention_min - p.retention_min) ? b : a), null);
  if (!r.run.vendor?.length) return null;
  const off = (a, b) => `${num(b)}  (${a >= b ? '+' : ''}${((a / b - 1) * 100).toFixed(1)}% here)`;
  return el('section', {}, el('h2', {}, 'Instrument software'), !v || Math.abs(v.retention_min - p.retention_min) > 0.05 ? el('p', { className: 'soft' }, 'It did not report this peak.')
    : el('dl', { className: 'facts' }, [['Area', off(p.area, v.area)], ['Height', off(p.height, v.height)], v.kind && ['Baseline type', v.kind]].filter(Boolean).map(([k, t]) => [el('dt', {}, k), el('dd', {}, t)])));
}

function inspector() {
  const r = now(), res = result(), p = res.peaks[S.peak], c = compoundAt(res, S.peak), a = res.amounts[c], curve = S.out.curves[c];
  const role = el('select', { onchange: (e) => change('Change role', `${r.run.file}: ${ROLE[e.target.value]}`, () => { r.role = e.target.value; }) }, Object.entries(ROLE).map(([v, t]) => el('option', { value: v, selected: v === r.role }, t)));
  const facts = (rows) => el('dl', { className: 'facts' }, rows.filter((x) => x && x[1]).map(([k, v]) => [el('dt', {}, k), el('dd', {}, v)]));
  return el('aside', { className: 'info' },
    p ? el('section', {}, el('h2', {}, c >= 0 && el('span', { className: 'chip', style: `background:${colourOf(c)}` }), a?.compound ?? 'Unidentified peak'),
      a?.amount != null ? el('div', { className: 'big' }, amountText(a.amount), el('small', {}, S.method.calibration.unit)) : el('div', { className: 'big' }, num(p.retention_min, 3), el('small', {}, 'min')),
      a?.note && el('p', { className: 'note' }, a.note[0].toUpperCase() + a.note.slice(1)), a?.error_percent != null && el('p', { className: 'soft', style: 'margin-top:4px' }, `${a.error_percent >= 0 ? '+' : ''}${a.error_percent.toFixed(1)}% from the stated ${label(r.amount, 0.01)}${unit()}`),
      p.warnings.map((w) => el('p', { className: 'note' }, w)),
      curve?.fit && el('canvas', { id: 'mini', className: 'mini', title: 'Where this result sits on the calibration curve' }),
      c < 0 && el('div', { style: 'margin-top:10px' }, button('Name this peak', () => nameCompound(p)))) : el('section', {}, el('p', { className: 'soft' }, 'Select a peak to see its amount, shape and calibration. Drag its round handles to move the baseline.')),
    p && el('section', {}, el('h2', {}, 'Measurements'), facts([['Retention', `${num(p.retention_min, 3)} min`], ['Area', num(p.area)], ['Height', `${num(p.height)} ${r.signal.units}`], ['Width at half height', p.width_half_min && `${num(p.width_half_min, 4)} min`], ['Plates', num(p.plates, 0)], ['Tailing', num(p.tailing)], ['Asymmetry', num(p.asymmetry)], ['Resolution', num(p.resolution)], ['Retention factor', num(p.retention_factor)], ['Signal to noise', num(p.signal_to_noise, 0)], ['Noise measured over', p.noise_widths && `${p.noise_widths} peak widths`], ['Baseline', `${num(p.start_min, 3)} to ${num(p.end_min, 3)}`]])),
    p && beside(r, p),
    el('section', {}, el('h2', {}, 'Run'), el('div', { className: 'field' }, el('label', {}, 'Role'), role),
      (r.role === 'standard' || r.role === 'check') && field('Stated amount', r.amount, (v) => change('Change amount', `${r.run.file}: ${v}`, () => { r.amount = v; })),
      el('div', { style: 'height:8px' }), facts([['File', r.run.file.length > 24 ? `…${r.run.file.slice(-23)}` : r.run.file], ['Format', r.run.format], ['Detector', r.signal.name], ['Acquired', r.run.acquired], ['Operator', r.run.operator], ['Points', num(r.signal.values.length, 0)], ['Noise', `${num(res.noise, 4)} ${r.signal.units}`], ['SHA-256', el('code', { title: r.run.sha256 }, r.run.sha256.slice(0, 12))]]),
      r.edits.length > 0 && el('div', { style: 'margin-top:10px' }, button('Clear hand edits', () => change('Clear hand edits', r.run.file, () => { r.edits = []; })))));
}
function field(text, value, set, more = {}) {
  const id = `f${Math.random().toString(36).slice(2)}`;
  return el('div', { className: 'field' }, el('label', { htmlFor: id }, text), el('input', { id, value: value ?? '', inputMode: more.text ? 'text' : 'decimal', placeholder: more.placeholder ?? '', onchange: (e) => { const t = e.target.value.trim(); if (more.text) return set(t); const v = t === '' ? null : Number(t); if (v !== null && !Number.isFinite(v)) { toast(`${text} needs a number`); return render(); } set(v); } }));
}
function nameCompound(p) {
  ask('Name this compound', (name) => { if (!name) return; change('Add compound', `${name} at ${p.retention_min.toFixed(3)} min`, () => S.method.compounds.push({ name, retention_min: +p.retention_min.toFixed(4), window_min: +Math.max(0.05, (p.width_half_min ?? 0.1) * 1.5).toFixed(3) })); });
}

function calibration() {
  const C = S.method.calibration;
  const choose = (text, key, options) => el('div', { className: 'seg', title: text }, options.map(([v, t]) => el('button', { 'aria-pressed': String(C[key] === v), onclick: () => change('Change calibration', `${text}: ${t}`, () => { C[key] = v; }) }, t)));
  return [el('div', { className: 'bar' }, el('h1', {}, 'Calibration'), choose('Curve', 'curve', [['linear', 'Line'], ['linear_zero', 'Through zero'], ['quadratic', 'Quadratic']]), choose('Weighting', 'weight', [['none', 'No weighting'], ['1/x', '1/x'], ['1/x2', '1/x²']]), choose('Response', 'height', [[false, 'Area'], [true, 'Height']])),
    el('div', { className: 'page' }, S.out.curves.length === 0 && el('p', { className: 'lead' }, 'No compounds yet. Select a peak in Review and choose Name this peak. Give each standard its stated amount, and curves appear here.'),
      el('div', { className: 'cards' }, S.out.curves.map((c, i) => {
        const f = c.fit, [b0, b1, b2] = f?.coefficients ?? [];
        return el('article', { className: 'card' }, el('header', {}, el('h2', {}, el('span', { className: 'chip', style: `background:${colourOf(i)}` }), c.compound), f ? el('span', { className: c.pass === false ? 'no' : 'soft' }, `R² ${f.r2.toFixed(5)}`) : el('span', { className: 'care' }, c.problem)),
          el('canvas', { 'data-curve': i, title: 'Click a standard to leave it out or bring it back', onclick: (e) => { const hit = e.currentTarget.spots?.find((s) => Math.hypot(s.x - e.offsetX, s.y - e.offsetY) < 11); if (!hit) return; const r = S.runs.find((q) => q.id === hit.p.run), on = r.skip.includes(c.compound); change(on ? 'Include standard' : 'Leave out standard', `${c.compound}, ${r.run.file}`, () => { r.skip = on ? r.skip.filter((n) => n !== c.compound) : [...r.skip, c.compound]; }); } }),
          f && el('p', { className: 'soft', style: 'font-size:12px' }, `y = ${b1.toPrecision(5)}x ${b0 < 0 ? '−' : '+'} ${Math.abs(b0).toPrecision(3)}${b2 ? ` ${b2 < 0 ? '−' : '+'} ${Math.abs(b2).toPrecision(3)}x²` : ''}`), f && el('p', { className: 'soft', style: 'font-size:12px' }, `Detection limit ${amountText(f.lod)}${unit()}, quantitation limit ${amountText(f.loq)}${unit()}`));
      })))];
}

function results() {
  const C = S.method.compounds, best = C.map((_, c) => Math.max(1e-9, ...S.runs.filter((r) => r.role === 'unknown').map((r) => result(r).amounts[c]?.amount ?? 0)));
  return [el('div', { className: 'bar' }, el('h1', {}, 'Results'), el('div', { className: 'grow' }), button('Export CSV', exportResults)),
    el('div', { className: 'page' }, C.length === 0 ? el('p', { className: 'lead' }, 'Name at least one compound to see amounts here.') : el('table', { className: 'wide' }, el('thead', {}, el('tr', {}, el('th', { className: 'l' }, 'Run'), el('th', { className: 'l' }, 'Role'), C.map((c) => el('th', {}, `${c.name}${unit() && ` (${unit().trim()})`}`)))),
      el('tbody', {}, S.runs.map((r, i) => el('tr', { className: 'pick', onclick: () => { S.tab = 'Review'; pick(i); } }, el('td', { className: 'l' }, r.run.sample), el('td', { className: 'l soft' }, ROLE[r.role]), result(r).amounts.map((a, c) => el('td', { className: 'cell', title: a.note ?? '' }, a.peak == null ? el('span', { className: 'dim' }, 'none') : [amountText(a.amount), a.note && el('div', { className: 'care', style: 'font-size:11px' }, a.note)], r.role === 'unknown' && a.amount > 0 && el('i', { style: `width:${Math.min(100, (a.amount / best[c]) * 100)}%;background:${colourOf(c)}` }))))))))];
}

const CHECKS = ['Resolution', 'Tailing', 'Plates', 'Signal to noise', 'Error %'];
function checks() {
  const rows = S.runs.flatMap((r) => { const list = result(r).checks; return [...new Set(list.map((c) => c.compound))].map((name, k) => ({ r, name, first: !k, of: Object.fromEntries(list.filter((c) => c.compound === name).map((c) => [c.check, c])) })); });
  const curves = S.out.curves.filter((c) => c.pass === false), wrong = rows.filter((x) => Object.values(x.of).some((c) => !c.pass));
  const table = (list, grouped) => el('table', { className: 'wide' }, el('thead', {}, el('tr', {}, el('th', { className: 'l' }, 'Run'), el('th', { className: 'l' }, 'Compound'), CHECKS.map((c) => el('th', {}, c)))),
    el('tbody', {}, list.map((x) => el('tr', { className: `pick ${grouped && x.first ? 'first' : ''}`, onclick: () => { S.tab = 'Review'; S.last = S.method.compounds.findIndex((c) => c.name === x.name); pick(S.runs.indexOf(x.r)); } },
      el('td', { className: 'l' }, !grouped || x.first ? x.r.run.sample : ''), el('td', { className: 'l' }, x.name),
      x.of.Found ? el('td', { className: 'fail', colSpan: CHECKS.length }, 'Not found in this run') : CHECKS.map((k) => { const c = x.of[k]; return el('td', { className: c && !c.pass ? 'fail' : '', title: c ? `Limit: ${c.at_least ? 'at least' : 'at most'} ${c.limit}` : 'Not applicable' }, c ? (k === 'Error %' && c.value > 0 ? '+' : '') + num(c.value, k === 'Plates' || k === 'Signal to noise' ? 0 : k === 'Error %' ? 1 : 2) : el('span', { className: 'dim' }, 'n/a')); })))));
  return [el('div', { className: 'bar' }, el('h1', {}, 'System suitability'), el('span', { className: S.out.failed ? 'no' : 'yes' }, S.out.failed ? `${S.out.failed} failed` : 'Everything passes'), el('span', { className: 'soft' }, `${S.out.passed} passed`)),
    el('div', { className: 'page' }, S.out.problems.map((x) => el('p', { className: 'note bad wide' }, `${S.runs.find((r) => r.id === x.run).run.sample}: ${x.problem}`)), curves.map((c) => el('p', { className: 'note bad wide' }, `${c.compound}: R² is ${c.fit.r2.toFixed(5)}, below the limit of ${S.method.limits.min_r2}`)),
      wrong.length > 0 && el('div', { style: 'margin-bottom:26px' }, el('h2', { style: 'font-size:14px' }, 'Needs a look'), table(wrong, false)),
      rows.length ? el('div', {}, el('h2', { style: 'font-size:14px' }, 'All standards and check samples'), table(rows, true)) : el('p', { className: 'lead' }, 'Mark runs as Standard or Check in Review, and they are tested here against the limits in Method.'))];
}

function method() {
  const M = S.method, I = M.integration, L = M.limits;
  const f = (o, key, text, more) => field(text, o[key], (v) => change('Change method', `${text}: ${v ?? 'automatic'}`, () => { o[key] = v; }), more);
  return [el('div', { className: 'bar' }, el('h1', {}, 'Method')), el('div', { className: 'page' }, el('div', { className: 'cards' },
    el('article', { className: 'card' }, el('h2', {}, 'Finding peaks'), f(I, 'peak_width_min', 'Narrowest peak width (min)'), f(I, 'slope', 'Slope threshold', { placeholder: 'automatic' }), f(I, 'min_height', 'Smallest height', { placeholder: 'automatic' }), f(I, 'from_min', 'Start integrating at (min)', { placeholder: 'start' }), f(I, 'to_min', 'Stop integrating at (min)', { placeholder: 'end' }),
      el('div', { className: 'field' }, el('span', { className: 'soft' }, 'Merged peaks'), el('div', { className: 'seg' }, [['drop', 'Cut'], ['fit', 'Fit']].map(([v, t]) => el('button', { 'aria-pressed': String((I.overlap ?? 'drop') === v), title: v === 'drop' ? 'Cut at the lowest point between them, as most software does' : 'Solve a curve for each peak, so each keeps its own tail. Cuts instead where the curves do not match the trace', onclick: () => change('Change method', `Merged peaks: ${t}`, () => { I.overlap = v; }) }, t)))), f(M, 'void_min', 'Void time (min)', { placeholder: 'not set' })),
    el('article', { className: 'card' }, el('h2', {}, 'Limits for standards and checks'), f(L, 'min_resolution', 'Resolution at least'), f(L, 'max_tailing', 'Tailing at most'), f(L, 'min_plates', 'Plates at least'), f(L, 'min_signal_to_noise', 'Signal to noise at least'), f(L, 'min_r2', 'R² at least'), f(L, 'max_error_percent', 'Error at most (%)')),
    el('article', { className: 'card' }, el('h2', {}, 'Compounds'), field('Unit of amount', M.calibration.unit, (v) => change('Change unit', v, () => { M.calibration.unit = v; }), { text: true }),
      el('table', { className: 'compounds', style: 'margin-top:8px' }, el('thead', {}, el('tr', {}, el('th', { className: 'l' }, 'Name'), el('th', {}, 'Retention'), el('th', {}, 'Window ±'), el('th', {}))), el('tbody', {}, M.compounds.map((c, i) => el('tr', {}, ['name', 'retention_min', 'window_min'].map((k) => el('td', {}, el('input', { value: c[k], 'aria-label': k, onchange: (e) => { const v = k === 'name' ? e.target.value.trim() : +e.target.value; if (!v) return render(); change('Change compound', `${c.name} ${k}: ${v}`, () => { c[k] = v; }); } }))), el('td', {}, button('Remove', () => change('Remove compound', c.name, () => M.compounds.splice(i, 1)), { className: 'btn quiet' })))))),
      el('p', { className: 'soft', style: 'margin:8px 0' }, 'To add one, select its peak in Review and choose Name this peak.'))))];
}

function audit() {
  const v = call('verify', { trail: S.trail }), earlier = S.trail.some((t) => t.entry.action === PROBLEM);
  return [el('div', { className: 'bar' }, el('h1', {}, 'Audit trail'), el('span', { className: v.intact && !earlier ? 'yes' : 'no' }, !v.intact ? `Altered at entry ${v.first_problem + 1}` : earlier ? 'Opened with a problem' : 'Unbroken'), el('div', { className: 'grow' }), el('label', { className: 'soft' }, 'Your name '), el('input', { value: S.who, style: 'width:150px', 'aria-label': 'Your name', onchange: (e) => { S.who = e.target.value.trim() || 'Analyst'; localStorage.setItem('isocratic-who', S.who); log('Change name', S.who); render(); } })),
    el('div', { className: 'page' }, el('p', { className: 'lead' }, 'Each entry is sealed together with the one before it, and each save also seals the method, amounts and hand edits. Change any of them outside Isocratic and it shows. This is a check on the file. It is not an electronic signature, and Isocratic is not validated for regulated work.'),
      el('table', { className: 'wide' }, el('thead', {}, el('tr', {}, ['', 'When', 'Who', 'Action', 'Detail', 'Seal'].map((t) => el('th', { className: 'l' }, t)))), el('tbody', {}, S.trail.map((t, i) => el('tr', {}, [String(i + 1), new Date(t.entry.when).toLocaleString(), t.entry.who, t.entry.action, t.entry.detail, el('code', {}, t.hash.slice(0, 12))].map((x) => el('td', { className: 'l' }, x)))).reverse())))];
}

function welcome() {
  const art = el('canvas', { 'aria-hidden': 'true' });
  queueMicrotask(() => {
    const { ctx, w, h } = fitCanvas(art); const g = (t, c, s, a) => a * Math.exp(-0.5 * ((t - c) / s) ** 2);
    const peaks = [[0.2, 0.012, 0.46], [0.36, 0.015, 0.8], [0.43, 0.016, 0.34], [0.68, 0.021, 0.94], [0.84, 0.023, 0.24]];
    peaks.forEach(([c, s, a], i) => { ctx.beginPath(); for (let x = 0; x <= w; x++) ctx.lineTo(x, h - 6 - g(x / w, c, s, a) * (h - 16)); ctx.lineTo(w, h - 6); ctx.fillStyle = PALETTE[i]; ctx.globalAlpha = 0.32; ctx.fill(); });
    ctx.globalAlpha = 1; ctx.beginPath(); for (let x = 0; x <= w; x++) ctx.lineTo(x, h - 6 - peaks.reduce((v, [c, s, a]) => v + g(x / w, c, s, a), 0) * (h - 16)); ctx.strokeStyle = ink('ink'); ctx.lineWidth = 1.8; ctx.stroke();
  });
  return el('main', { className: 'start' }, el('div', {}, art, el('h1', {}, 'Your chromatograms, without the vendor’s software'), el('p', {}, 'Open runs from different instruments, integrate them, build calibration curves and get amounts you can trace back to the raw file.'),
    el('div', { className: 'row' }, button('Open files', chooseFiles, { className: 'btn solid' }), button('Open folder', () => chooseFiles(true)), button('Try the demo', openDemo)),
    el('p', { className: 'tiny' }, 'Reads AIA/ANDI (.cdf), Agilent ChemStation (.ch) and CSV or text. Nothing you open leaves this computer.')));
}

function footer() {
  return el('footer', { className: 'foot' }, el('span', {}, `${S.name}${S.dirty ? ', not saved' : ''}`), S.out && el('span', { className: S.out.failed ? 'no' : '' }, `${S.out.passed} checks passed${S.out.failed ? `, ${S.out.failed} failed` : ''}`), el('span', { className: 'grow' }), el('span', {}, 'Files stay on this computer'), el('span', {}, `Engine ${version}`));
}

function renderSide() { $('.info')?.replaceWith(inspector()); $('.table')?.replaceChildren(peakTable(result())); }
function render() {
  const scroll = $('.runs')?.scrollTop, page = $('.page')?.scrollTop;
  if (!S.runs.length) { app.replaceChildren(top(), welcome(), footer()); return; }
  const body = { Review: review, Calibration: calibration, Results: results, Checks: checks, Method: method, 'Audit trail': audit }[S.tab]();
  app.replaceChildren(top(), sideList(), el('main', { className: 'main', style: S.tab === 'Review' ? '' : 'grid-column:main/-1' }, body.filter(Boolean)), ...(S.tab === 'Review' ? [inspector()] : []), footer());
  const box = $('.table'), row = box?.querySelector('tr[aria-selected="true"]');
  if (row && row.offsetTop + row.offsetHeight > box.clientHeight) box.scrollTop = row.offsetTop + row.offsetHeight - box.clientHeight;
  if (scroll) $('.runs').scrollTop = scroll; if (page && $('.page')) $('.page').scrollTop = page;
  paint();
}

let toastTimer;
function toast(text) { $('.toast')?.remove(); document.body.append(el('div', { className: 'toast', role: 'status' }, text)); clearTimeout(toastTimer); toastTimer = setTimeout(() => $('.toast')?.remove(), 6000); }
function chooseFiles(folder) { const i = el('input', { type: 'file', multiple: true, onchange: () => openFiles([...i.files]) }); if (folder === true) i.webkitdirectory = true; i.click(); }

function overlay(box, gone) { const back = document.activeElement, veil = el('div', { className: 'veil', onclick: (e) => e.target === veil && close() }, box); const close = () => { veil.remove(); back?.focus?.(); gone?.(); }; veil.addEventListener('keydown', (e) => { e.stopPropagation(); if (e.key === 'Escape') close(); }); document.body.append(veil); box.querySelector('input,button').focus(); return close; }
// Offers a few answers. The first is the default, and leaving without one gives nothing back.
function choose(title, text, answers) {
  return new Promise((done) => {
    const close = overlay(el('div', { className: 'box choice', role: 'alertdialog', 'aria-label': title }, el('h2', {}, title), el('p', {}, text), el('div', { className: 'row' }, answers.map((a, i) => button(a, () => { done(a); close(); }, { className: i ? 'btn' : 'btn solid' })))), done);
  });
}
function ask(title, done) { const input = el('input', { placeholder: title, 'aria-label': title, onkeydown: (e) => { if (e.key === 'Enter') { e.preventDefault(); close(); done(input.value.trim()); } } }); const close = overlay(el('div', { className: 'box', role: 'dialog', 'aria-label': title }, input)); }
function palette() {
  if ($('.veil')) return;
  const go = (t) => () => { S.tab = t; render(); };
  const all = [['Open files', () => chooseFiles()], ['Open the demo', openDemo], ['Save project', saveProject, '⌘S'], ...(native ? [['Save project as', () => saveProject(true), '⇧⌘S']] : []), ['Print report', report, '⌘P'], ['Export results as CSV', exportResults], ['Save figure as SVG', saveFigure], ['Draw a baseline', () => { S.tab = 'Review'; S.mode = 'One'; S.tool = 'Integrate'; render(); }, 'I'], ['Split a peak', () => { S.tab = 'Review'; S.mode = 'One'; S.tool = 'Split'; render(); }, 'S'], ['Remove selected peak', removePeak, 'Delete'], ['Show the whole run', () => { home(); render(); }, 'F'], ['Undo', undo, '⌘Z'], ['Redo', redo, '⇧⌘Z'], ['Switch light or dark', theme], ...['Review', 'Calibration', 'Results', 'Checks', 'Method', 'Audit trail'].map((t) => [`Go to ${t}`, go(t)]), ...S.runs.map((r, i) => [`Open run ${i + 1}: ${r.run.sample}`, () => { S.tab = 'Review'; pick(i); }])];
  let on = 0, shown = all; const list = el('ul', { role: 'listbox' });
  const draw = () => { list.replaceChildren(...shown.map(([t, f, k], i) => el('li', { role: 'option', 'aria-selected': String(i === on), onclick: () => { close(); f(); } }, t, k && el('kbd', {}, k)))); list.children[on]?.scrollIntoView({ block: 'nearest' }); };
  const input = el('input', { placeholder: 'Type a command or a run name', 'aria-label': 'Find a command', oninput: () => { const q = input.value.toLowerCase().split(/\s+/); shown = all.filter(([t]) => q.every((w) => t.toLowerCase().includes(w))); on = 0; draw(); }, onkeydown: (e) => { if (e.key === 'ArrowDown') on = Math.min(shown.length - 1, on + 1); else if (e.key === 'ArrowUp') on = Math.max(0, on - 1); else if (e.key === 'Enter') { const f = shown[on]?.[1]; e.preventDefault(); close(); f?.(); return; } else return; e.preventDefault(); draw(); } });
  const close = overlay(el('div', { className: 'box', role: 'dialog', 'aria-label': 'Commands' }, input, list)); draw();
}
function theme() { const d = document.documentElement, dark = d.dataset.theme !== 'dark'; d.dataset.theme = dark ? 'dark' : 'light'; localStorage.setItem('isocratic-theme', d.dataset.theme); render(); }

function report() {
  log('Print report');
  const box = $('#report'), svg = (r) => { const pen = new SvgPen(960, 360), s = r.signal, x1 = s.start_min + s.step_min * (s.values.length - 1); drawRun(pen, 960, 360, single(true, r, { x0: s.start_min, x1, ...heightFor(s, s.start_min, x1, result(r)) })); const d = el('div'); d.innerHTML = pen.toString().replaceAll('id="c', `id="r${r.id}c`).replaceAll('url(#c', `url(#r${r.id}c`); return d; };
  const table = (head, rows) => el('table', {}, el('thead', {}, el('tr', {}, head.map((h, i) => el('th', { className: i ? '' : 'l' }, h)))), el('tbody', {}, rows.map((r) => el('tr', {}, r.map((c, i) => el('td', { className: i ? '' : 'l' }, c ?? ''))))));
  const wrong = [...S.out.problems.map((x) => [S.runs.find((r) => r.id === x.run).run.sample, '', x.problem, '', '']), ...S.out.curves.filter((c) => c.pass === false).map((c) => ['Calibration', c.compound, 'R²', c.fit.r2.toFixed(5), `at least ${S.method.limits.min_r2}`]), ...S.runs.flatMap((r) => result(r).checks.filter((c) => !c.pass).map((c) => [r.run.sample, c.compound, c.check, c.check === 'Found' ? 'missing' : num(c.value), c.check === 'Found' ? '' : `${c.at_least ? 'at least' : 'at most'} ${c.limit}`]))];
  const curve = (c, i) => { const pen = new SvgPen(420, 250), f = c.fit; drawCurve(pen, 420, 250, { curve: c, colour: colourOf(i), unit: S.method.calibration.unit, unknowns: [], forPaper: true }); const d = el('div', { className: 'curve' }); d.innerHTML = pen.toString(); d.prepend(el('h2', {}, c.compound)); d.append(el('p', {}, f ? `R² ${f.r2.toFixed(5)}. Detection limit ${amountText(f.lod)}${unit()}, quantitation limit ${amountText(f.loq)}${unit()}` : c.problem)); return d; };
  box.replaceChildren(el('h1', {}, S.name), el('p', {}, `Printed ${new Date().toLocaleString()} by ${S.who}. Isocratic ${version}. Not validated for regulated use.`), el('p', { style: 'margin-bottom:12px' }, `${S.out.passed} checks passed, ${S.out.failed} failed. Audit trail: ${S.trail.length} entries, last seal ${S.trail.at(-1).hash.slice(0, 16)}.`),
    ...S.trail.filter((t) => t.entry.action === PROBLEM).map((t) => el('p', { className: 'no', style: 'margin-bottom:12px' }, `Opened with a problem on ${new Date(t.entry.when).toLocaleString()}: ${t.entry.detail}.`)),
    S.method.compounds.length ? table(['Run', 'Role', ...S.method.compounds.map((c) => `${c.name}${unit()}`)], S.runs.map((r) => [r.run.sample, ROLE[r.role], ...result(r).amounts.map((a) => (a.peak == null ? 'none' : amountText(a.amount) + (a.note ? ' *' : '')))])) : table(['Run', 'Role', 'Peaks', 'Detector', 'Acquired', 'File'], S.runs.map((r) => [r.run.sample, ROLE[r.role], result(r).peaks.length, r.signal.name, r.run.acquired, r.run.file])),
    wrong.length ? el('div', { style: 'margin-top:18px' }, el('h2', {}, 'Checks that failed'), table(['Run', 'Compound', 'Check', 'Value', 'Limit'], wrong)) : '',
    S.out.curves.length ? el('div', { className: 'leaf' }, el('h1', {}, 'Calibration'), el('p', { style: 'margin-bottom:12px' }, `${{ linear: 'Straight line', linear_zero: 'Straight line through zero', quadratic: 'Quadratic' }[S.method.calibration.curve]}, ${S.method.calibration.weight === 'none' ? 'not weighted' : `weighted ${S.method.calibration.weight}`}, by peak ${S.method.calibration.height ? 'height' : 'area'}. Lower bars show each standard’s error.`), el('div', { className: 'curves' }, S.out.curves.map(curve))) : '',
    ...S.runs.map((r) => el('div', { className: 'leaf' }, el('h2', {}, r.run.sample), el('p', {}, `${r.run.file}. SHA-256 ${r.run.sha256}`), svg(r), table(['Peak', 'Retention', 'Area', 'Height', 'Amount', 'Resolution', 'Tailing', 'Plates', 'By hand'], result(r).peaks.map((p, k) => { const a = result(r).amounts[compoundAt(result(r), k)]; return [a?.compound ?? `Unknown ${k + 1}`, num(p.retention_min, 3), num(p.area), num(p.height), amountText(a?.amount), num(p.resolution), num(p.tailing), num(p.plates, 0), p.manual ? 'yes' : '']; })), !result(r).peaks.length && el('p', { style: 'margin-top:6px' }, 'No peaks.'))));
  render(); if (native) native.core.invoke('print_page'); else window.print();
}

addEventListener('keydown', (e) => {
  const mod = e.metaKey || e.ctrlKey, typing = /INPUT|SELECT|TEXTAREA/.test(document.activeElement?.tagName);
  if (mod && e.key.toLowerCase() === 'k' && S.runs.length) { e.preventDefault(); palette(); return; }
  if (!S.runs.length || $('.veil')) return;
  if (mod && 'sp'.includes(e.key.toLowerCase())) { e.preventDefault(); if (e.key.toLowerCase() === 'p') report(); else saveProject(e.shiftKey); return; }
  if (typing) return;
  if (mod && e.key.toLowerCase() === 'z') { e.preventDefault(); (e.shiftKey ? redo : undo)(); return; }
  if (mod || e.altKey) return;
  const n = result()?.peaks.length ?? 0;
  const act = { ArrowUp: () => pick(S.run - 1), ArrowDown: () => pick(S.run + 1), ArrowLeft: () => { S.peak = n ? ((S.peak ?? n) - 1 + n) % n : null; render(); }, ArrowRight: () => { S.peak = n ? ((S.peak ?? -1) + 1) % n : null; render(); }, i: () => { S.tool = 'Integrate'; render(); }, s: () => { S.tool = 'Split'; render(); }, f: () => { home(); render(); }, z: () => { const p = result().peaks[S.peak]; if (p) { zoomTo(p); render(); } }, Delete: removePeak, Backspace: removePeak, Escape: () => { S.tool = null; S.draft = null; S.peak = null; render(); } }[e.key];
  if (act && S.tab === 'Review') { e.preventDefault(); act(); }
});
addEventListener('resize', repaint);
addEventListener('beforeunload', (e) => { if (S.dirty && !native) e.preventDefault(); });
addEventListener('unhandledrejection', (e) => toast(String(e.reason?.message ?? e.reason)));
addEventListener('dragover', (e) => { e.preventDefault(); document.body.classList.add('drop'); });
addEventListener('dragleave', (e) => { if (!e.relatedTarget) document.body.classList.remove('drop'); });
addEventListener('drop', async (e) => {
  e.preventDefault(); document.body.classList.remove('drop');
  const found = [], walk = async (entry, path) => { if (entry.isFile) { const f = await new Promise((ok, no) => entry.file(ok, no)); Object.defineProperty(f, 'webkitRelativePath', { value: path + f.name }); found.push(f); } else { const reader = entry.createReader(); for (;;) { const part = await new Promise((ok, no) => reader.readEntries(ok, no)); if (!part.length) break; for (const x of part) await walk(x, `${path}${entry.name}/`); } } };
  for (const entry of [...e.dataTransfer.items].map((i) => i.webkitGetAsEntry()).filter(Boolean)) await walk(entry, '');
  openFiles(found);
});

let version = '';
document.documentElement.dataset.theme = localStorage.getItem('isocratic-theme') || (matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light');
// Inside the desktop app: open projects handed over by the system, and ask before losing work.
async function joinDesktop() {
  const take = async () => { for (const [place, text] of await native.core.invoke('waiting_projects')) if (await settled()) { openProject(JSON.parse(text), place.name); S.place = place; } };
  const win = native.window.getCurrentWindow();
  await win.onCloseRequested(async (e) => { if (!(await settled())) e.preventDefault(); });
  await native.event.listen('projects-waiting', take);
  await native.event.listen('menu', ({ payload }) => { if (payload === 'open') chooseFiles(); else if (S.runs.length && !$('.veil')) ({ save: saveProject, 'save-as': () => saveProject(true), report })[payload](); });
  await take();
}

start().then(() => { version = call('version').version; render(); if (location.hash === '#demo') openDemo(); if (native) return joinDesktop(); }).catch((e) => app.replaceChildren(el('p', { style: 'padding:40px' }, `Isocratic could not start. ${e.message}`)));

// The open sequence and everything that can be done to it. The engine measures, this file remembers.
import { call } from './engine.js';
import { convert, guess, inOrder, merge, readCells, toCsv, toTabs } from './names.js';
import { choose, el, toast } from './view.js';
import { home } from './chart.js';
import { render } from './app.js';

// Present only inside the desktop app.
export const native = window.__TAURI__;

export const S = {
  name: 'Untitled', runs: [], at: null, method: null, trail: [], out: null, dirty: false, place: null, version: '',
  // Every run opened since the last start, so undo can bring back one that was removed.
  all: new Map(), past: [], next: [],
  who: localStorage.getItem('isocratic-who') || 'Analyst',
  // What is on screen.
  tab: 'Review', mode: 'One', tool: null, peak: null, last: 0, view: null, hover: null, draft: null, chosen: new Set(), marked: new Set(), each: false, part: 'Amounts', theirs: false,
};

export const now = () => S.runs.find((r) => r.id === S.at) ?? S.runs[0];
export const result = (r = now()) => S.out?.runs.find((x) => x.id === r?.id);
export const nameOf = (r) => r.sample || r.run.sample;
export const compoundAt = (res, k) => (k == null ? -1 : res?.amounts.findIndex((a) => a.peak === k) ?? -1);
export const unit = () => (S.method.calibration.unit ? ` ${S.method.calibration.unit}` : '');
export const traceNames = () => [...new Set(S.runs.flatMap((r) => r.run.signals.map((s) => s.name)))];
/** The runs drawn over each other: the chosen ones, or all. */
export const compared = () => { const some = S.runs.filter((r) => S.chosen.has(r.id)); return some.length ? some : S.runs; };
const blank = () => call('defaults');
const median = (v) => { const a = Float64Array.from(v).sort(); return a[a.length >> 1]; };

// Changes ---------------------------------------------------------------

const KEPT = ['trace', 'kept', 'role', 'amount', 'amounts', 'dilution', 'prep', 'sample', 'edits', 'skip'];
const pickOf = (r, keys) => Object.fromEntries(keys.map((k) => [k, r[k]]));
export const asked = (r) => ({ id: r.id, signal: r.trace, ...pickOf(r, ['role', 'amount', 'amounts', 'dilution', 'prep', 'sample', 'edits', 'skip']) });
const processed = (method, runs) => (runs.length ? call('process', { method, runs: runs.map(asked), saved: true }) : null);
export function compute() {
  S.out = processed(S.method, S.runs);
  if (S.runs.length && !S.runs.some((r) => r.id === S.at)) S.at = S.runs[0].id;
  for (const set of [S.chosen, S.marked]) for (const id of set) if (!S.runs.some((r) => r.id === id)) set.delete(id);
  if (S.peak >= (result()?.peaks.length ?? 0)) S.peak = null;
}

export const snapshot = () => JSON.stringify({ method: S.method, runs: S.runs.map((r) => ({ id: r.id, ...pickOf(r, KEPT) })) });
export function restore(text) {
  const p = JSON.parse(text);
  S.method = p.method;
  S.runs = p.runs.map(({ id, ...kept }) => show(Object.assign(S.all.get(id), kept)));
}

export function log(action, detail = '', more = {}) {
  S.trail.push(call('record', { previous: S.trail.at(-1)?.hash ?? '', entry: { action, detail, ...more, who: S.who, when: new Date().toISOString(), engine: S.version } }));
  S.dirty = true;
}

/** Selects the peak that now stands where this one stood. */
export function hold(p) {
  const list = result()?.peaks ?? [];
  let best = null;
  list.forEach((q, k) => { const d = Math.abs(q.retention_min - p.retention_min); if (d <= (p.width_half_min ?? 0.05) / 2 && (best == null || d < Math.abs(list[best].retention_min - p.retention_min))) best = k; });
  S.peak = best;
}

/** One change that can be undone and that the audit trail remembers. What is refused never happened. */
export function change(action, detail, work, more) {
  const before = snapshot(), at = S.at, was = result()?.peaks[S.peak];
  try { work(); compute(); } catch (e) { restore(before); compute(); toast(e.message); render(); return false; }
  keep(before, action, detail, more);
  if (was && at === S.at) hold(was);
  render();
  return true;
}
export function keep(before, action, detail, more) { S.past.push(before); S.next = []; log(action, detail, more); }
function step(from, to, word) {
  if (!from.length) return;
  const was = result()?.peaks[S.peak], at = S.at;
  to.push(snapshot()); restore(from.pop()); compute(); log(word);
  if (was && at === S.at) hold(was);
  if (!S.view && S.runs.length) home();
  render();
}
export const undo = () => step(S.past, S.next, 'Undo');
export const redo = () => step(S.next, S.past, 'Redo');

// Runs ------------------------------------------------------------------

// A run can hold several detector signals. One is worked on at a time, each with its own hand edits.
function show(r) { r.signal = r.run.signals[r.trace] ?? r.run.signals[0]; r.floor = r.floors[r.trace] ??= median(r.signal.values); return r; }
function record(run, more = {}) {
  const r = { id: run.id, run, bytes: null, also: [], unit: null, demo: null, reported: false, floors: {}, trace: 0, kept: {}, role: 'unknown', amount: null, amounts: {}, dilution: null, prep: null, sample: null, edits: [], skip: [], ...more };
  if (!run.signals[r.trace]) r.trace = 0;
  S.all.set(r.id, r);
  return show(r);
}
export function setTrace(r, i) { if (i < 0 || i === r.trace) return; r.kept[r.trace] = r.edits; r.edits = r.kept[i] ?? []; r.trace = i; show(r); }
export function useTrace(name) {
  change('Change detector signal', name, () => { for (const r of S.runs) setTrace(r, r.run.signals.findIndex((s) => s.name === name)); });
  home(); render();
  const missing = S.runs.filter((r) => r.signal.name !== name).length;
  if (missing) toast(`${missing} of ${S.runs.length} runs do not have ${name} and stay on their own signal`);
}
export const removeRuns = (list) => { if (!list.length) return; change(list.length > 1 ? 'Remove runs' : 'Remove run', list.map((r) => r.run.file).join(', '), () => { S.runs = S.runs.filter((r) => !list.includes(r)); }); if (!S.runs.length) S.view = null; toast(`${list.length > 1 ? `${list.length} runs` : nameOf(list[0])} removed`, 9000, ['Undo', undo]); };
export const sortRuns = (by, word) => change('Sort runs', word, () => { S.runs = S.runs.map((r, i) => [by(r), i, r]).sort((a, b) => (typeof a[0] === 'string' ? inOrder(a[0], b[0]) : a[0] - b[0]) || a[1] - b[1]).map((x) => x[2]); });

/** True where a text file left minutes or seconds open, or where that was settled by hand. */
export const loose = (r) => r.unit != null || r.run.notes.some((n) => /minutes or seconds/.test(n));
export const timesIn = (r) => r.unit ?? (r.run.notes.some((n) => /read as seconds/.test(n)) ? 'seconds' : 'minutes');
export function readTimes(as) {
  const again = (r) => {
    const run = call('open', { name: r.run.file, time_unit: as }, r.bytes), k = run.signals[0].step_min / r.run.signals[0].step_min;
    const move = (list) => list.map((e) => Object.fromEntries(Object.entries(e).map(([n, v]) => [n, typeof v === 'number' ? v * k : v])));
    const next = record(run, { bytes: r.bytes, unit: as, ...pickOf(r, KEPT), edits: move(r.edits), kept: Object.fromEntries(Object.entries(r.kept).map(([n, v]) => [n, move(v)])) });
    if (r.id === S.at) S.at = next.id;
    return next;
  };
  const list = S.runs.filter((r) => loose(r) && timesIn(r) !== as);
  change('Read times as', `${as}: ${list.map((r) => r.run.file).join(', ')}`, () => { S.runs = S.runs.map((r) => (list.includes(r) ? again(r) : r)); });
  home(); render();
}

/** Gives a compound a new name everywhere it is mentioned. */
export function renameCompound(i, to) {
  const c = S.method.compounds[i], from = c.name;
  change('Rename compound', `${from} to ${to}`, () => {
    c.name = to;
    const M = S.method, swap = (o) => { if (o && from in o) { o[to] = o[from]; delete o[from]; } };
    if (M.calibration.internal === from) M.calibration.internal = to;
    if (M.related?.main === from) M.related.main = to;
    if (M.uniformity?.compound === from) M.uniformity.compound = to;
    for (const r of S.runs) { r.skip = r.skip.map((n) => (n === from ? to : n)); swap(r.amounts); swap(r.prep?.label_claims); }
  });
}
export const removeCompound = (i) => { const { name } = S.method.compounds[i]; change('Remove compound', name, () => {
  const M = S.method; M.compounds.splice(i, 1);
  if (M.calibration.internal === name) M.calibration.internal = null;
  if (M.related?.main === name) delete M.related;
  if (M.uniformity?.compound === name) delete M.uniformity;
  for (const r of S.runs) { r.skip = r.skip.filter((n) => n !== name); delete r.amounts[name]; if (r.prep?.label_claims) delete r.prep.label_claims[name]; }
}); };
export function addCompound(name, p) {
  if (!name) return;
  const was = compoundAt(result(), S.peak);
  if (was >= 0) return renameCompound(was, name);
  if (change('Add compound', `${name} at ${p.retention_min.toFixed(3)} min`, () => S.method.compounds.push({ name, retention_min: +p.retention_min.toFixed(4), window_min: +Math.max(0.05, (p.width_half_min ?? 0.1) * 1.5).toFixed(3) }))) S.last = S.method.compounds.length - 1;
}
/** Takes the selected peak out. The span is wide enough to find it again after a change of settings, and never reaches a neighbour. */
export function removePeak() {
  const list = result()?.peaks ?? [], p = list[S.peak];
  if (!p || S.mode !== 'One') return;
  const near = Math.min(...[list[S.peak - 1], list[S.peak + 1]].filter(Boolean).map((q) => Math.abs(q.retention_min - p.retention_min))), room = Math.min((p.width_half_min ?? 0.02) / 2, near / 2.5);
  const at = S.peak;
  change('Remove peak', `${now().run.file} at ${p.retention_min.toFixed(3)} min`, () => now().edits.push({ kind: 'remove', start_min: p.retention_min - room, end_min: p.retention_min + room }));
  S.peak = Math.min(at, result().peaks.length - 1); if (S.peak < 0) S.peak = null; render();
}

// Opening ---------------------------------------------------------------

const SKIP = /\.(pdf|xml|m|reg|ini|log|bak|jpg|png|docx?|xlsx?|uv|ms)$|(^|\/)\.[^/]*$/i;
export async function openFiles(files) {
  const pathOf = (f) => f.webkitRelativePath || f.name, inside = (path) => path.match(/(.*\.d)\//i)?.[1];
  files.sort((a, b) => pathOf(a).localeCompare(pathOf(b), 'en'));
  const bad = [], fresh = [], empty = new Set(), reports = new Map();
  let shown = performance.now();
  for (const [i, f] of files.entries()) {
    const path = pathOf(f), dir = inside(path);
    if (performance.now() - shown > 250) { shown = performance.now(); toast(`Opening ${i + 1} of ${files.length}`); await new Promise((go) => setTimeout(go)); }
    try {
      const bytes = new Uint8Array(await f.arrayBuffer());
      if (/\.(isocratic|json|isomethod)$/i.test(f.name)) {
        let p; try { p = JSON.parse(new TextDecoder().decode(bytes)); } catch { throw new Error('this file is damaged or not from Isocratic'); }
        const name = f.name.replace(/\.[^.]+$/, '');
        if (p?.format === 'isocratic-method') { loadMethod(p, name); return; }
        if (await settled()) openProject(p, name);
        return;
      }
      // The instrument software's own results. Its Result.xml also tells where the baselines ran.
      if (/^(report\.txt|result\.xml)$/i.test(f.name) && dir) { if (/xml$/i.test(f.name) || !reports.has(dir)) reports.set(dir, bytes); continue; }
      if (dir && !/\.(ch|cdf|csv|txt)$/i.test(f.name)) { empty.add(dir); continue; }
      if (files.length > 1 && SKIP.test(path)) continue;
      const twin = dir && fresh.find((x) => x.dir === dir), name = dir ? `${dir.split('/').pop()}/${f.name}` : f.name;
      const run = call('open', { name, join: twin?.run.id }, bytes);
      if (twin) { twin.run = run; twin.also.push(bytes); } else fresh.push({ run, dir, bytes, also: [] });
    } catch (e) { bad.push(e.message.startsWith(f.name) ? e.message : `${f.name}: ${e.message}`); }
  }
  for (const d of empty) if (!fresh.some((f) => f.dir === d)) bad.push(`${d.split('/').pop()} holds no detector signal this version can read`);
  add(fresh, reports, bad);
  if (bad.length > 2) await choose(`${bad.length} files did not open`, el('ul', { className: 'plain' }, bad.map((b) => el('li', {}, b))), ['Close']);
  else if (bad.length) toast(bad.join('. '));
}

function add(fresh, reports, bad) {
  for (const f of fresh) if (reports.has(f.dir)) { const v = call('report', { run: f.run.id }, reports.get(f.dir)).vendor; f.run.signals.forEach((s, i) => { s.vendor = v[i]; }); f.reported = v.some((x) => x.length); }
  fresh = fresh.sort((x, y) => inOrder(x.run.sample, y.run.sample)).filter(({ run }) => { const twice = S.runs.some((r) => r.run.sha256 === run.sha256); if (twice) { bad.push(`${run.file} is already open`); call('close', { id: run.id }); } return !twice; });
  if (!fresh.length) { render(); return; }
  const first = !S.runs.length, before = S.method && snapshot();
  if (first && !S.past.length) S.method = blank();
  let read = 0; const odd = [];
  for (const { run, bytes, also, reported } of fresh) {
    // What the file says about itself comes first. A plain "sample" is often only a default.
    const g = guess(run.sample || run.file), said = run.hints?.role, role = said && said !== 'sample' ? said : g.role, C = S.method.calibration;
    if (g.amount != null && !C.unit) C.unit = g.unit;
    const amount = role === 'standard' || role === 'check' ? convert(g.amount, g.unit, C.unit) : null;
    if (g.amount != null && amount == null) odd.push(run.sample);
    if (amount != null) read++;
    S.runs.push(record(run, { bytes, also, reported: !!reported, role, amount, dilution: role === 'unknown' ? run.hints?.dilution ?? null : null }));
  }
  if (first) { S.name = fresh.length > 1 ? 'New sequence' : fresh[0].run.sample; S.at = S.runs[0].id; S.tab = 'Review'; }
  compute();
  const text = fresh.map(({ run }) => [run, ...run.also].map((x) => `${x.file} (${x.sha256.slice(0, 12)})`).join(', ')).join(', ');
  if (before && !first) keep(before, 'Open files', text); else log('Open files', text);
  home(); render();
  if (odd.length) toast(`${odd.slice(0, 3).join(', ')}: the amount in the name is not in ${S.method.calibration.unit}. Type it in under Sequence`);
  else if (read) toast(`${read > 1 ? `The amounts of ${read} standards and checks` : 'The amount of one standard'} came from the name${read > 1 ? 's' : ''}. Have a look under Sequence`);
  else if (S.runs.some(loose)) toast(`The file does not say minutes or seconds. It was read as ${timesIn(S.runs.find(loose))}. Change it under Run, on the right`);
}

function clear() {
  for (const id of S.all.keys()) call('close', { id });
  Object.assign(S, { runs: [], all: new Map(), at: null, method: blank(), trail: [], out: null, peak: null, last: 0, past: [], next: [], view: null, tab: 'Review', mode: 'One', tool: null, place: null, chosen: new Set(), marked: new Set(), each: false, part: 'Amounts' });
}

export async function openDemo() {
  if (!(await settled())) return;
  clear();
  const d = call('demo');
  S.runs = d.runs.map((r, i) => record(r.run, { role: r.role, amount: r.amount, demo: i }));
  S.method = merge(blank(), d.method); S.name = 'Coffee and tea (demo)'; S.at = S.runs[8].id;
  log('Open demo', 'Synthetic data');
  compute(); home();
  S.last = S.method.compounds.length - 1; S.peak = result().amounts.findLast((a) => a.peak != null)?.peak ?? null;
  S.dirty = false; render();
}

const PROBLEM = 'Opened with a problem';
export const troubles = () => S.trail.filter((t) => t.entry.action === PROBLEM);
export function openProject(p, name = p.name ?? 'Project', place = null) {
  if (p?.format !== 'isocratic-project' || !Array.isArray(p.runs)) throw new Error('This is not an Isocratic project');
  const old = { ...S }, sound = call('verify', p), changed = [];
  let demo;
  // Everything is read and measured first. A project that fails leaves the open one as it was.
  S.all = new Map();
  try {
    const runs = p.runs.map((r) => {
      const bytes = r.demo != null ? null : fromBase64(r.data ?? ''), also = (r.also ?? []).map((x) => fromBase64(x.data));
      if (bytes && !bytes.length) throw new Error(`${r.file} is only named in this project, not stored in it. Prepare it with "isocratic save" to open it here`);
      let run = bytes ? call('open', { name: r.file, time_unit: r.time_unit }, bytes) : structuredClone((demo ??= call('demo')).runs[r.demo].run);
      if (r.sha256 && run.sha256 !== r.sha256) changed.push(r.file);
      also.forEach((b, i) => { run = call('open', { name: r.also[i].file, join: run.id }, b); if (run.also.at(-1).sha256 !== r.also[i].sha256) changed.push(r.also[i].file); });
      const reported = Array.isArray(r.vendor?.[0]);
      if (reported) { call('report', { run: run.id, vendor: r.vendor }); run.signals.forEach((s, i) => { s.vendor = r.vendor[i] ?? []; }); }
      const at = typeof r.signal === 'string' ? run.signals.findIndex((s) => s.name === r.signal) : r.signal ?? 0;
      return record(run, { bytes, also, unit: r.time_unit ?? null, demo: r.demo ?? null, reported, trace: Math.max(0, at), kept: r.kept ?? {}, role: r.role && r.role !== 'sample' ? r.role : 'unknown', amount: r.amount ?? null, amounts: r.amounts ?? {}, dilution: r.dilution ?? null, prep: r.prep ?? null, sample: r.sample ?? null, edits: r.edits ?? [], skip: r.skip ?? [] });
    });
    const method = merge(blank(), p.method), out = processed(method, runs), all = S.all;
    S.all = old.all; clear();
    Object.assign(S, { all, runs, method, out, name, place, trail: p.trail ?? [], at: runs[0]?.id ?? null });
  } catch (e) { for (const id of S.all.keys()) if (!old.all.has(id)) call('close', { id }); Object.assign(S, old); throw e; }
  const problems = [sound.problem, changed.length && `these files changed: ${changed.join(', ')}`].filter(Boolean).join('. Also, ');
  // Written into the trail, so saving again cannot hide it.
  if (problems) log(PROBLEM, problems);
  home(); S.dirty = false; render();
  if (problems) toast(`Careful with this project: ${problems}`, 12000);
}

function loadMethod(p, name) {
  change('Load method', name, () => { S.method = merge(blank(), p.method); });
  toast(`Method ${name} is in use`);
}
export const saveMethod = () => saveText(`${S.name}.isomethod`, JSON.stringify({ format: 'isocratic-method', version: 1, name: S.name, method: S.method }, null, 1), 'application/json');

// Saving ----------------------------------------------------------------

export const toBase64 = (bytes) => { let s = ''; for (let i = 0; i < bytes.length; i += 32768) s += String.fromCharCode(...bytes.subarray(i, i + 32768)); return btoa(s); };
export const fromBase64 = (s) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));

/** True when it is fine to leave the open sequence: nothing to save, saved now, or let go on purpose. */
export async function settled() {
  if (!S.dirty) return true;
  const title = `Save “${S.name}”?`, text = 'Your latest changes are not in a file yet.', yes = 'Save', no = 'Don’t save', cancel = 'Keep working';
  const answer = native ? await native.dialog.message(text, { title, kind: 'warning', buttons: { yes, no, cancel } }) : await choose(title, text, [yes, no, cancel]);
  if (answer === 'Yes' || answer === yes) return saveProject();
  return answer === 'No' || answer === no;
}

let saving = false;
/** Saving again goes to the same file without asking, unless a new place is wanted. */
export async function saveProject(elsewhere) {
  if (saving || !S.runs.length) return false;
  saving = true;
  try {
    const place = (elsewhere !== true && S.place) || await choosePlace(`${S.name}.isocratic`);
    if (!place) return false;
    if (native) { S.place = place; S.name = place.name; }
    const runs = S.runs.map((r) => ({
      file: r.run.file, sha256: r.run.sha256, sample: r.sample ?? undefined, time_unit: r.unit ?? undefined, role: r.role, amount: r.amount, amounts: r.amounts, dilution: r.dilution, prep: r.prep ?? undefined, edits: r.edits, skip: r.skip, signal: r.trace, kept: r.kept,
      vendor: r.reported ? r.run.signals.map((s) => s.vendor ?? []) : undefined, ...(r.demo != null ? { demo: r.demo } : { data: toBase64(r.bytes), also: r.run.also.map((x, i) => ({ ...x, data: toBase64(r.also[i]) })) }),
    }));
    log('Save project', '', call('seal', { method: S.method, runs }));
    await writeTo(place, JSON.stringify({ format: 'isocratic-project', version: 1, name: S.name, method: S.method, runs, trail: S.trail }), 'application/json');
    S.dirty = false; render(); toast(`Saved ${S.name}`); return true;
  } finally { saving = false; }
}

// A place is somewhere the person chose to save: a file in the desktop app, Downloads in a browser.
async function choosePlace(wanted) {
  const name = wanted.replace(/[/\\:]/g, '-');
  return native ? native.core.invoke('choose_place', { name }) : { name };
}
async function writeTo(place, body, type) {
  if (!native) { download(place.name, body, type); return; }
  await (typeof body === 'string' ? native.core.invoke('save_text', { id: place.id, body }) : native.core.invoke('save_bytes', { id: place.id, data: toBase64(body) }));
}
export async function saveText(name, body, type) { const place = await choosePlace(name); if (place) await writeTo(place, body, type); }
function download(name, body, type) {
  const a = el('a', { href: URL.createObjectURL(new Blob([body], { type })), download: name });
  a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 4000);
}

// Tables to take elsewhere ----------------------------------------------

export const ROLE = { standard: 'Standard', unknown: 'Sample', check: 'Check', blank: 'Blank' };
export function amountRows() {
  const C = S.method.compounds;
  const claim = C.map((c, i) => S.runs.some((r) => result(r).amounts[i]?.prepared)), judged = S.out.runs.some((r) => r.verdict);
  return [['Sample', 'Type', ...C.flatMap((c, i) => [`${c.name}${unit() && ` (${unit().trim()})`}`, `${c.name} notes`, ...(claim[i] ? [`${c.name} content`, `${c.name}, % of label`] : [])]), ...(judged ? ['Verdict', 'Why'] : []), 'File'],
    ...S.runs.map((r) => [nameOf(r), ROLE[r.role], ...result(r).amounts.flatMap((a, i) => [a.amount, [a.note, ...a.flags, a.manual && 'set by hand'].filter(Boolean).join('. '), ...(claim[i] ? [a.prepared?.content, a.prepared?.percent_of_label] : [])]), ...(judged ? [result(r).verdict?.state, result(r).verdict?.reasons.join('. ')] : []), r.run.file])];
}
export function peakRows() {
  const rows = [['Run', 'Sample', 'File', 'Signal', 'Type', 'Compound', 'Retention (min)', 'Area', 'Height', 'Area %', `Amount${unit() && ` (${unit().trim()})`}`, 'Stated amount', 'Dilution', 'Note', 'Warnings', 'Set by hand', 'Start (min)', 'End (min)', 'Width at half height (min)', 'Tailing', 'Plates', 'Resolution', 'S/N', 'Baseline', 'SHA-256']];
  S.runs.forEach((r, i) => { const res = result(r); res.peaks.forEach((p, k) => {
    const a = res.amounts[compoundAt(res, k)];
    rows.push([i + 1, nameOf(r), r.run.file, r.signal.name, ROLE[r.role], a?.compound, p.retention_min, p.area, p.height, p.area_percent, a?.amount, a ? r.amounts[a.compound] ?? r.amount : null, r.dilution, a?.note, (a?.flags ?? p.warnings).join('. '), p.manual ? 'yes' : 'no', p.start_min, p.end_min, p.width_half_min, p.tailing, p.plates, p.resolution, p.signal_to_noise, p.kind, r.run.sha256]);
  }); });
  return rows;
}
// The mark in front tells Excel that µ and é are written in UTF-8.
export const saveTable = (rows, what) => saveText(`${S.name}, ${what}.csv`, `\ufeff${toCsv(rows)}`, 'text/csv');
export async function copyTable(rows) {
  const text = toTabs(rows);
  try { await navigator.clipboard.writeText(text); } catch {
    const box = el('textarea', { value: text }); document.body.append(box); box.select(); document.execCommand('copy'); box.remove();
  }
  toast('Copied. Paste it into a spreadsheet');
}

/** Fills cells from a paste, starting at one row and column. Says what did not fit. */
export function pasteCells(text, row, col, columns) {
  const cells = readCells(text), bad = []; let n = 0;
  const ok = change('Paste into sequence', `${cells.length} rows from row ${row + 1}, ${columns[col].head}`, () => {
    cells.forEach((line, i) => line.forEach((t, j) => {
      const r = S.runs[row + i], c = columns[col + j];
      if (!r || !c) return;
      const why = c.set(r, t); if (why) bad.push(`Row ${row + i + 1}: ${why}`); else n++;
    }));
  });
  if (!ok) return;
  const over = cells.length - (S.runs.length - row);
  toast([`${n} cells filled`, ...bad.slice(0, 2), bad.length > 2 && `${bad.length - 2} more were not understood`, over > 0 && `${over} rows had no run to go to`].filter(Boolean).join('. '));
}

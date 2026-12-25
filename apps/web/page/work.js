// The open sequence and everything that can be done to it. The engine measures, this file remembers.
import { askRuns, patchState } from './acts.js';
import { blood } from './blood.js';
import { NeedsTools, asWritten, call, ready, prepareFile } from './engine.js';
import { merge, toTabs } from './names.js';
import { $, choose, el, grow, toast, trouble } from './view.js';
import { home } from './chart.js';
import { fitBands } from './spectra.js';
import { render } from './app.js';
import { inOneArchive, packedRun, whichToOpen } from './files.js';
import { allWords, steadyIn } from './steady.js';

// Present only inside the desktop app.
export const native = window.__TAURI__;

export const S = {
  name: 'Untitled', runs: [], at: null, method: null, trail: [], out: null, dirty: false, place: null, version: '',
  // Every run opened since the last start, so undo can bring back one that was removed.
  all: new Map(), past: [], next: [],
  // Counts every new state of the method and the runs, so that Blood is shown each one once.
  turn: 0,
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
/** The detector signal a run means: nothing is the first, text is a channel name first and then a whole number from 0, and a number is its place. */
export const signalAt = (run, which) => (typeof which === 'number' && run.signals[which] ? which : blood('workSignal', run.file, run.signals.map((s) => s.name), which));
// What a signal counts in, and what stands behind the headings of areas and heights and behind an area. Asked once for each pair of units.
const headsSaid = new Map();
const headsOf = ({ signal: { axis, units } }) => { const key = `${axis}\n${units}`; if (!headsSaid.has(key)) headsSaid.set(key, blood('workHeads', axis, units)); return headsSaid.get(key); };
// Most runs count in minutes. Protein purification counts in millilitres, and areas follow: signal times ml.
export const countsIn = (r = now()) => (r ? headsOf(r)[0] : 'min');
export const methodIn = () => S.out?.axis ?? 'min';
export const areaHead = (r = now()) => headsOf(r)[1];
export const heightHead = (r = now()) => headsOf(r)[2];
export const areaIn = (r = now()) => headsOf(r)[3];
/** The runs drawn over each other: the chosen ones, or all. Only those counted in the same unit share an axis. */
const sides = (k) => blood('workAlike', S.runs.map((r) => countsIn(r)), S.runs.flatMap((r, i) => (S.chosen.has(r.id) ? [i] : [])), countsIn())[k].map((i) => S.runs[i]);
export const compared = () => sides(0);
export const leftOut = () => sides(1);
const blank = () => call('defaults');
const median = (v) => { const a = Float64Array.from(v).sort(); return a[a.length >> 1]; };

// Changes ---------------------------------------------------------------

// `blank` is the run that is taken off this one, by its id: 0 for none at all, and nothing where the method says. A project names it by its place instead.
const KEPT = ['trace', 'kept', 'role', 'amount', 'amounts', 'dilution', 'prep', 'sample', 'edits', 'skip', 'repeat_group', 'block', 'blank', 'bands', 'reference'];
const pickOf = (r, keys) => Object.fromEntries(keys.map((k) => [k, r[k]]));
export const asked = (r) => ({ id: r.id, signal: r.trace, ...pickOf(r, ['role', 'amount', 'amounts', 'dilution', 'prep', 'sample', 'edits', 'skip', 'repeat_group', 'block', 'blank']) });
const processed = (method, runs) => (runs.length ? call('process', { method, runs: runs.map(asked), saved: true }) : null);
/** The run and the place of the peak looked at, to find it again after a change. */
const lookedAtPeak = () => { const p = result()?.peaks[S.peak]; return p && [S.at, p.retention_min, p.width_half_min]; };
/** Has everything measured anew. `was` is the peak looked at before, and the one that now stands there is selected. */
export function compute(was) {
  S.out = processed(S.method, S.runs); S.turn++;
  const [at, peak, ...gone] = blood('workSettle', S.runs.map((r) => r.id), S.at, [...S.chosen], [...S.marked], S.peak, was);
  Object.assign(S, { at, peak });
  [S.chosen, S.marked].forEach((set, i) => gone[i].forEach((id) => set.delete(id)));
}

export const snapshot = () => JSON.stringify({ method: S.method, runs: S.runs.map((r) => ({ id: r.id, ...pickOf(r, KEPT) })) });
export function restore(text) {
  const p = JSON.parse(text);
  S.method = p.method;
  S.runs = p.runs.map(({ id, ...kept }) => show(Object.assign(S.all.get(id), { blank: undefined }, kept)));
}

export function log(action, detail = '', more = {}) {
  S.trail.push(call('record', { previous: S.trail.at(-1)?.hash ?? '', entry: { action, detail, ...more, who: S.who, when: new Date().toISOString(), engine: S.version } }));
  S.dirty = true;
}

/** One change that can be undone and that the audit trail remembers. What is refused never happened.
    A change that needs the tools is taken back, waits for them, and is then made as if for the first time. */
export function change(action, detail, work, more) {
  const before = snapshot(), was = lookedAtPeak();
  try { work(); compute(was); } catch (e) {
    restore(before); compute();
    if (e instanceof NeedsTools) loadExtra().then(() => change(action, detail, work, more), (x) => toast(x.message)); else toast(e.message);
    render(); return false;
  }
  keep(before, action, detail, more);
  render();
  return true;
}
export function keep(before, action, detail, more) { S.past.push(before); S.next = []; log(action, detail, more); }
function step(from, to, word) {
  if (!from.length) return;
  const here = snapshot();
  // A step that the engine cannot measure is not taken.
  try { const was = lookedAtPeak(); restore(from.at(-1)); compute(was); } catch (e) { restore(here); compute(); toast(e.message); render(); return; }
  from.pop(); to.push(here); log(word);
  if (!S.view && S.runs.length) home();
  render();
}
export const undo = () => step(S.past, S.next, 'Undo');
export const redo = () => step(S.next, S.past, 'Redo');

// Runs ------------------------------------------------------------------

// A run can hold several detector signals. One is worked on at a time, each with its own hand edits.
export function show(r) { fitBands(r); r.trace = signalAt(r.run, r.trace); r.signal = r.run.signals[r.trace]; r.floor = r.floors[r.trace] ??= median(r.signal.values); return r; }
function record(run, more = {}) {
  const r = { id: run.id, run, bytes: null, also: [], unit: null, demo: null, reported: false, floors: {}, trace: 0, kept: {}, role: 'unknown', amount: null, amounts: {}, dilution: null, prep: null, sample: null, edits: [], skip: [], repeat_group: null, block: null, bands: [], reference: null, ...more };
  r.trace = signalAt(run, r.trace);
  fitBands(r);
  S.all.set(r.id, r);
  return show(r);
}
export function setTrace(r, i) { const at = signalAt(r.run, i); if (at === r.trace) return; r.kept[r.trace] = r.edits; r.edits = r.kept[at] ?? []; r.trace = at; show(r); }
export function useTrace(name) {
  const [action, detail, places] = blood('workTrace', S.runs.map((r) => r.run.signals.map((s) => s.name)), name);
  change(action, detail, () => S.runs.forEach((r, i) => { if (places[i] != null) setTrace(r, places[i]); }));
  home(); render();
  const said = blood('workStay', S.runs.map((r) => r.signal.name), name); if (said) toast(said);
}
export const removeRuns = (list) => { if (!list.length) return; const left = S.runs.filter((r) => !list.includes(r)), bare = left.filter((r) => list.some((x) => x.id === r.blank)); const [action, detail, said] = blood('workRemoved', list.map((r) => r.run.file), nameOf(list[0]), bare.map((r) => r.run.file)); change(action, detail, () => { S.runs = left; for (const r of bare) r.blank = null; }); if (!S.runs.length) S.view = null; toast(said, 9000, ['Undo', undo]); };
export const sortRuns = (by, word) => change('Sort runs', word, () => { S.runs = blood('workSorted', S.runs.map(by)).map((i) => S.runs[i]); });

const looseSaid = new WeakMap(), looseIn = (r) => { if (!looseSaid.has(r)) looseSaid.set(r, blood('workLoose', r.unit, r.run.notes)); return looseSaid.get(r); };
/** True where a text file left minutes or seconds open, or where that was settled by hand. */
export const loose = (r) => looseIn(r) != null;
export const timesIn = (r) => looseIn(r) ?? 'minutes';
export const readTimes = (as) => withTools(() => {
  const [action, detail, places] = askRuns('workTimes', as, S.runs.map((r) => [r.run.file, r.unit, r.run.notes]));
  const anew = new Map(), again = (r) => {
    const run = call('open', { name: r.run.file, time_unit: as }, r.bytes), [edits, kept] = askRuns('workStretched', [r.edits, r.kept], run.signals[0].step_min / r.run.signals[0].step_min);
    const next = record(run, { bytes: r.bytes, unit: as, ...pickOf(r, KEPT), edits, kept });
    if (r.id === S.at) S.at = next.id;
    anew.set(r.id, next.id);
    return next;
  };
  change(action, detail, () => { S.runs = S.runs.map((r, i) => (places.includes(i) ? again(r) : r)); for (const r of S.runs) if (anew.has(r.blank)) r.blank = anew.get(r.blank); });
  home(); render();
});

/** Makes a change that Blood decided: its words, and what it puts where. */
const makeChange = ([action, detail, patches]) => change(action, detail, () => patches.forEach(patchState));
/** Gives a compound a new name everywhere it is mentioned. */
export const renameCompound = (i, to) => makeChange(askRuns('workRenamed', i, to));
export const removeCompound = (i) => makeChange(askRuns('workRenamed', i));
export function addCompound(name, p) {
  if (!name) return;
  const was = compoundAt(result(), S.peak), at = S.method.compounds.length, said = askRuns('workNamed', name, p.retention_min, p.width_half_min, countsIn(), was < 0 ? null : was);
  if (typeof said === 'string') toast(said); else if (makeChange(said) && said[3]) S.last = at;
}
/** Takes the selected peak out. */
export function removePeak() {
  const r = now(), at = S.peak, said = r && S.mode === 'One' && askRuns('workCut', r.id, at, r.run.file, countsIn()); if (!said) return;
  change(said[0], said[1], () => now().edits.push(said[2]));
  S.peak = askRuns('workAfter', now().id, at); render();
}

// Opening ---------------------------------------------------------------

/** What a file that may be a project or a method says it is. */
const kindOf = async (f) => { try { const kind = JSON.parse(new TextDecoder().decode(new Uint8Array(await f.arrayBuffer())))?.format; return typeof kind === 'string' ? kind : null; } catch { return null; } };
/** Opens everything of a drop. Blood says what each file is (apps/page/work_open.blood); here the files are read and the engine is asked. */
export async function openFiles(files) {
  await engineHere();
  const pathOf = (f) => f.webkitRelativePath || f.name;
  files.sort((a, b) => pathOf(a).localeCompare(pathOf(b), 'en'));
  const names = files.map((f) => [f.name, pathOf(f)]), bad = [], fresh = [], empty = new Set(), reports = new Map();
  $('.toast')?.remove();
  let plan = blood('workOpen', names), kinds = null, method = null, shown = performance.now();
  if (plan.read) { kinds = []; for (const i of plan.read) kinds.push(await kindOf(files[i])); plan = blood('workOpen', names, kinds); }
  if (plan.ask) plan = blood('workOpen', names, kinds, (await choose(...plan.ask)) ?? 'Cancel');
  if (!plan) return;
  for (const [i, [what, own, name, dir, beside, of, packed]] of plan.steps.entries()) {
    if (performance.now() - shown > 250) { shown = performance.now(); toast(blood('workOpening', i + 1, plan.steps.length)); await new Promise((go) => setTimeout(go)); }
    try {
      const bytes = packed ? await packedRun(of.map((k) => files[k])) : new Uint8Array(await files[of[0]].arrayBuffer());
      if (what === 'ours') {
        let p, text; try { p = JSON.parse(text = new TextDecoder().decode(bytes)); } catch { bad.push([own, null]); continue; }
        if (p?.format === 'isocratic-method') { await loadExtra(); method = [p, name]; continue; }
        if (await settled()) await openProject(p, name, null, text);
        return;
      }
      if (what === 'result' || (what === 'report' && !reports.has(dir))) reports.set(dir, bytes);
      if (what === 'skip' && dir) empty.add(dir);
      if (what !== 'run') continue;
      const twin = dir && fresh.find((x) => x.dir === dir);
      await prepareFile(bytes);
      const list = inOneArchive(bytes);
      if (list) { for (const injection of await whichToOpen(own, list)) try { fresh.push({ run: call('open', { name, injection }, bytes), bytes, also: [], archive: name }); } catch (e) { bad.push([own, e.message, true]); } continue; }
      const run = call('open', { name, join: twin?.run.id, beside: dir && !twin ? beside : undefined }, bytes);
      if (twin) { twin.run = run; twin.also.push(bytes); } else fresh.push({ run, dir, bytes, also: [] });
    } catch (e) { bad.push([own, e.message]); }
  }
  const none = [...empty].filter((d) => !fresh.some((f) => f.dir === d)), twice = add(fresh, reports);
  if (method) loadMethod(...method);
  const faults = blood('workFaults', bad, none, twice);
  if (typeof faults === 'string') trouble(faults); else if (faults) await choose(faults[0], grow(faults[1]), faults[2]);
}

/** Puts runs that were read into the sequence, and gives what is said of those that were in it already. */
function add(fresh, reports) {
  for (const f of fresh) if (reports.has(f.dir)) { const v = call('report', { run: f.run.id }, reports.get(f.dir)).vendor; f.run.signals.forEach((s, i) => { s.vendor = v[i]; }); f.reported = v.some((x) => x.length); }
  const first = !S.runs.length, anew = first && !S.past.length, told = (x) => [x.file, x.injection, x.sha256];
  const { order, twice, runs, text, name, at, said, unit: named } = blood('workAdd', fresh.map(({ run, archive }) => [archive, run.sample, ...told(run), run.hints, run.also.map((x) => [null, null, ...told(x)])]), S.runs.map(({ run }) => [run.sha256, run.injection]), anew ? null : S.method.calibration.unit);
  for (const [i] of twice) call('close', { id: fresh[i].run.id });
  const known = twice.map((t) => t[1]);
  if (!order.length) { render(); return known; }
  const before = S.method && snapshot(), was = { method: S.method, runs: S.runs, name: S.name, at: S.at, tab: S.tab, peak: S.peak };
  try {
    if (anew) S.method = blank();
    if (named) S.method.calibration.unit = named[0];
    S.runs = [...S.runs, ...order.map((i, k) => { const { run, bytes, also, reported } = fresh[i]; return record(run, { bytes, also, reported: !!reported, ...runs[k] }); })];
    if (first) Object.assign(S, { name, at: S.runs[at].id, tab: 'Review' });
    compute();
  } catch (e) {
    // What the engine cannot measure never joined.
    Object.assign(S, was); if (before) restore(before); compute();
    for (const i of order) { S.all.delete(fresh[i].run.id); call('close', { id: fresh[i].run.id }); }
    render(); return [...known, e.message];
  }
  if (before && !first) keep(before, 'Open files', text); else log('Open files', text);
  home(); render();
  const words = blood('workOpened', said, S.runs.map((r) => [countsIn(r), r.unit, r.run.notes]), methodIn()); if (words) toast(...words);
  return known;
}

const letGo = (all) => { for (const id of all.keys()) call('close', { id }); };
const nothing = () => ({ runs: [], all: new Map(), at: null, method: blank(), trail: [], out: null, peak: null, last: 0, past: [], next: [], view: null, tab: 'Review', mode: 'One', tool: null, place: null, chosen: new Set(), marked: new Set(), each: false, part: 'Amounts' });
function clear() { letGo(S.all); Object.assign(S, nothing()); }

export async function openDemo() {
  if (!(await settled())) return;
  const d = call('demo'); clear();
  S.runs = d.runs.map((r, i) => record(r.run, { role: r.role, amount: r.amount, demo: i }));
  S.method = merge(blank(), d.method);
  example(blood('workDemo')); Object.assign(S, askRuns('workDemoAt', S.at)); render();
}
/** Names an example that was just put in, opens it at one of its runs, and writes it into the trail. Nothing in it is worth saving yet. */
function example([name, at, tab, action, detail]) {
  Object.assign(S, { name, at: S.runs[at].id, tab });
  log(action, detail); compute(); home();
  S.dirty = false;
}
/** Opens runs the engine wrote as text. They are read before the open sequence goes. */
function writtenRuns(list) {
  const read = list.map(({ name, text }) => { const bytes = new TextEncoder().encode(text); return [call('open', { name }, bytes), { bytes }]; });
  clear(); S.runs = read.map((r) => record(...r));
}

/** Thirty example injections of one product, for the page that puts runs side by side. */
export async function openThirty() {
  await loadExtra(); if (!(await settled())) return;
  const said = askRuns('workExample', 'thirty'); writtenRuns(call('thirty')); example(said); render();
}
/** Two example runs with planted differences, for the page that sets one against the other. */
export async function openTwo(name) {
  await loadExtra(); if (!(await settled())) return;
  const d = call('two_demo', { name }), said = askRuns('workExample', 'two', d.name); writtenRuns(d.runs);
  S.method = merge(blank(), { compounds: d.compounds }); example(said); render();
}
/** Three example scouting runs of one mixture, ready to plan the next gradient from. */
export async function openScouting() {
  await loadExtra(); if (!(await settled())) return;
  const d = call('plan_demo'), said = askRuns('workExample', 'scouting'); writtenRuns(d.runs);
  S.method.plan = askRuns('workScouts', d.dead_min, d.dwell_min, d.runs.map((r, i) => [S.runs[i].run.sample, S.runs[i].run.sha256, r.program])); example(said); return false;
}

const PROBLEM = 'Opened with a problem';
export const troubles = () => S.trail.filter((t) => t.entry.action === PROBLEM);
export async function openProject(p, name = p.name ?? 'Project', place = null, text = null) {
  const last = S.trail.at(-1);
  await loadExtra();
  const plan = askRuns('workProject', p?.format, Array.isArray(p?.runs) ? p.runs.map(({ data, also, vendor, ...r }) => ({ ...r, data: data == null ? null : true })) : null, Array.isArray(p?.trail ?? []) && (p?.trail ?? []).every((t) => t?.entry && typeof (t.hash ?? '') === 'string'));
  // What was changed while the tools were on their way is not given up without a word.
  if (S.trail.at(-1) !== last && !(await settled())) return;
  const old = { ...S }, read = call('verify', p), sound = read.problem && text ? call('verify', asWritten(text)) : read, seals = [], stored = [];
  let demo, problem, drawn = false;
  // Everything is read, measured and drawn first. A project that fails anywhere leaves the open one as it was.
  S.all = new Map();
  try {
    const runs = p.runs.map((r, i) => {
      const [from, more, missing] = plan[i], bytes = more.demo != null ? null : (stored[from] ??= fromBase64(p.runs[from]?.data ?? '')), also = (r.also ?? []).map((x) => fromBase64(x.data));
      if (bytes && !bytes.length) throw new Error(missing);
      let run = bytes ? call('open', { name: r.file, time_unit: r.time_unit, injection: r.injection, beside: r.beside }, bytes) : structuredClone((demo ??= call('demo')).runs[r.demo].run);
      seals.push([r.file, r.sha256, run.sha256]);
      also.forEach((b, k) => { run = call('open', { name: r.also[k].file, join: run.id }, b); seals.push([r.also[k].file, r.also[k].sha256, run.also.at(-1).sha256, true]); });
      const reported = Array.isArray(r.vendor?.[0]);
      if (reported) { call('report', { run: run.id, vendor: r.vendor }); run.signals.forEach((s, k) => { s.vendor = r.vendor[k] ?? []; }); }
      fitBands({ run, bands: more.bands });
      return record(run, { bytes, also, reported, trace: signalAt(run, r.signal), ...more });
    });
    for (const r of runs) if (r.blank) r.blank = runs[r.blank - 1].id;
    const [method] = askRuns('workMethod', blank(), p.method), out = processed(method, runs), all = S.all;
    Object.assign(S, nothing(), { all, runs, method, out, name, place, trail: p.trail ?? [], at: runs[0]?.id ?? null });
    problem = askRuns('workSound', sound.problem, seals);
    // Written into the trail, so saving again cannot hide it.
    if (problem) log(PROBLEM, problem[0]);
    home(); S.dirty = false; drawn = true; render();
  } catch (e) { letGo(S.all); Object.assign(S, old); if (drawn) render(); throw e; }
  letGo(old.all);
  if (problem) toast(problem[1], problem[2]);
}

function loadMethod(p, name) {
  const [method, action] = askRuns('workMethod', blank(), p.method);
  change(action, name, () => { S.method = method; });
  toast(...askRuns('workLoaded', name, p.axis, S.runs.length, methodIn()));
}
export const saveMethod = () => withTools(() => { const [name, head] = askRuns('workMethodFile', S.name, S.out?.axis); return saveText(name, JSON.stringify({ ...head, method: S.method }, null, 1), 'application/json'); });

// Saving ----------------------------------------------------------------

export const toBase64 = (bytes) => { let s = ''; for (let i = 0; i < bytes.length; i += 32768) s += String.fromCharCode(...bytes.subarray(i, i + 32768)); return btoa(s); };
export const fromBase64 = (s) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));

/** Waits for the engine, which on a slow line arrives after the page, and says so when that is felt. */
export async function engineHere() {
  let note; const slow = setTimeout(() => { toast('The engine is still arriving, one moment', 60000); note = $('.toast'); }, 300);
  try { await ready; } finally { clearTimeout(slow); note?.remove(); }
}
/** True when it is fine to leave the open sequence: nothing to save, saved now, or let go on purpose. */
export async function settled() {
  await engineHere();
  if (!S.dirty) return true;
  const [title, text, yes, no, cancel] = blood('workLeave', S.name);
  const answer = native ? await native.dialog.message(text, { title, kind: 'warning', buttons: { yes, no, cancel } }) : await choose(title, text, [yes, no, cancel]);
  // What was changed while the file was written is not in it, and is asked about in turn.
  if (answer === 'Yes' || answer === yes) return (await saveProject()) && settled();
  return answer === 'No' || answer === no;
}

/**
 * The runs as a saved project holds them, with the words that go with saving. Blood says what of a run goes in and in which order.
 * The bytes are put there here, since a sequence can hold many millions of them, and only for a file: what is sealed and reviewed is the rest.
 */
export function savedRuns(bytes) {
  const [keys, more, ...words] = blood('workSave', S.runs.map((r) => (r.demo == null ? r.run.sha256 : null)), S.name);
  return [S.runs.map((r, i) => {
    const all = { ...pickOf(r, KEPT), ...pickOf(r.run, ['file', 'sha256', 'injection', 'beside']), time_unit: r.unit, signal: r.trace, blank: r.blank && S.runs.findIndex((x) => x.id === r.blank) + 1, demo: r.demo, vendor: r.reported ? r.run.signals.map((s) => s.vendor ?? []) : null, also: bytes ? r.run.also.map((x, k) => ({ ...x, data: toBase64(r.also[k]) })) : r.run.also, ...more[i] };
    all.data = all.data && bytes ? toBase64(r.bytes) : null;
    return Object.fromEntries(keys.flatMap(([k, how]) => (how === 1 || (how ? all[k]?.length : all[k] != null) ? [[k, all[k]]] : [])));
  }), ...words];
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
    const [runs, action, said] = savedRuns(true);
    log(action, '', call('seal', { method: S.method, runs }));
    const saved = S.trail.at(-1);
    await writeTo(place, JSON.stringify({ format: 'isocratic-project', version: 1, name: S.name, method: S.method, runs, trail: S.trail }), 'application/json');
    // What was changed while the file was written is not in it.
    if (S.trail.at(-1) === saved) S.dirty = false;
    render(); toast(said); return true;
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
// A table is a promise to make it, which saving and copying keep once the tools are here: as rows, as text to paste, or as a file.
const table = (name, of) => (...form) => { allWords(); return askRuns(name, S.runs.map(of), ...form); }, steadyOf = (r) => steadyIn(r)?.map((w) => [w.steady, w.spread_percent]);
export const amountRows = () => table('workAmounts', (r) => [nameOf(r), r.run.file, steadyOf(r)]);
export const peakRows = () => table('workPeaks', (r) => [nameOf(r), r.run.file, steadyOf(r), r.signal.name, r.signal.axis, r.signal.units, r.run.injection, r.run.sha256]);
export const saveTable = (rows, what) => withTools(() => saveText(...(typeof rows === 'function' ? rows(S.name, what) : askRuns('workTable', rows, S.name, what))));
export const copyTable = async (rows) => { await loadExtra(); return copyWords(typeof rows === 'function' ? rows() : toTabs(rows), 'Copied. Paste it into a spreadsheet'); };

/** Fills cells from a paste, starting at one row and column. Says what did not fit. */
export function pasteCells(text, row, col, columns) {
  const [cells, action, detail] = askRuns('workPaste', text, row, columns[col].head), bad = []; let n = 0;
  const ok = change(action, detail, () => cells.forEach((line, i) => line.forEach((t, j) => {
    const r = S.runs[row + i], c = columns[col + j];
    if (!r || !c) return;
    const why = c.set(r, t); if (why) bad.push([row + i + 1, why]); else n++;
  })));
  if (ok) toast(askRuns('workPasted', n, bad, cells.length - (S.runs.length - row)));
}

// Why a number can be used or not. Every missed limit and every cause is worded once, in Blood
// (apps/page/why.blood), so that Review, Results, Checks and the report say the same about the same
// amount. Here the answers get back the runs and checks they speak of, and a click is taken where it leads.
import { askRuns, patchState } from './acts.js';
import { blood } from './blood.js';
import { call } from './engine.js';
import { $, ask, grow, toast } from './view.js';
import { S, change, result } from './work.js';
import { go, pick, render } from './app.js';

const placeOf = (r) => S.runs.findIndex((x) => x.id === r.id);

/** Every limit that was missed, once: which check of which compound, by which runs, and what the others gave. */
const missedIn = new WeakMap(), saidIn = new WeakMap();
export function faults() {
  if (!S.out) return [];
  if (missedIn.has(S.out)) return missedIn.get(S.out);
  const at = ([i, j]) => ({ r: S.runs[i], c: result(S.runs[i]).checks[j] });
  const list = askRuns('faults').map((f) => { const { c } = at(f.list[0]); return { check: c.check, compound: c.compound, low: c.at_least, limit: c.limit, key: `${c.check}\n${c.compound}`, list: f.list.map(at), tried: f.tried.map(at), of: f.of, all: f.all, hard: f.hard, shared: f.shared }; });
  missedIn.set(S.out, list);
  return list;
}
/** The missed limit that a check of a run belongs to. */
export const faultIn = (r, check, compound) => faults().find((f) => f.check === check && f.compound === compound && f.list.some((x) => x.r === r));

/** What speaks against a sample, or against one compound of it: a state, and each cause once. */
export function against(r, name) {
  const res = result(r); if (!res?.verdict) return null;
  if (!saidIn.has(S.out)) saidIn.set(S.out, new Map());
  const said = saidIn.get(S.out), key = `${r.id}\n${name || ''}`; if (said.has(key)) return said.get(key);
  const a = askRuns('against', placeOf(r), name || null), all = faults(); if (!a) return null;
  const causes = a.causes.map((x) => { const c = res.causes[x.first]; return x.f == null ? { hard: c.hard, compounds: c.compounds, text: c.text } : { hard: c.hard, compounds: [x.who], f: all[x.f], list: x.list.map((k) => all[x.f].list[k]), hint: x.hint, ...x.said, detail: x.detail }; });
  said.set(key, { state: a.state, causes, whole: res.verdict });
  return said.get(key);
}
/** Whether a cause is this sample's own. What the standards of the whole sequence share is said once, for all. */
export const isOwn = (c) => !c.f?.shared;

/** Opens Checks at one missed limit. */
export function goToFault(f) {
  go('Checks');
  const card = $(`[data-fault="${faults().indexOf(f)}"]`); if (!card) return;
  card.scrollIntoView({ block: 'center' }); card.focus({ preventScroll: true });
}
const openAt = (r, name) => { S.tab = 'Review'; const c = S.method.compounds.findIndex((x) => x.name === name); if (c >= 0) S.last = c; pick(r.id); };
async function changeLimit(f, key, words) {
  const typed = await ask(...askRuns('workLimit', words, f.limit)); if (typed == null) return;
  const said = askRuns('workLimit', words, f.limit, key, typed);
  if (typeof said === 'string') toast(said); else if (said) change(said[0], said[1], () => said[2].forEach(patchState));
}
const unfolded = new Set();
// What a click on something Blood built does here. Blood names a run and a missed limit by their places.
export const WHY_DEEDS = {
  goToFault: (i) => goToFault(faults()[i]),
  openAt: (run, i) => openAt(S.runs[run], faults()[i].compound),
  changeLimit: (i, key, words) => changeLimit(faults()[i], key, words),
  unfold: (key) => { if (unfolded.has(key)) unfolded.delete(key); else unfolded.add(key); render(); },
};
/** Whether a warning says that an area may be wrong by more than a little. The others describe the peak. */
export const sizeInDoubt = (text, named) => blood('sizeInDoubt', text, !!named);
/** The warnings that deserve a sign beside a peak: about an amount, or about an area somebody would use. */
export const doubts = (r, k) => askRuns('doubts', placeOf(r), k);

let usual;
/** What the cards of missed limits rest on besides the engine's answer: which are unfolded, the limits a new method starts with, and what was changed. */
export const faultFacts = () => [[...unfolded], usual ??= call('defaults').limits, S.trail.filter((t) => t.entry.action === 'Change method').map((t) => t.entry.detail)];
/** What went wrong, counted by cause and not by run. */
export const troubleCount = () => (S.out ? askRuns('troubleCount') : 0);
/** The limits most runs miss, for the top of the list of runs, where they would otherwise colour every line. */
export const forEverybody = () => (S.out ? askRuns('forEverybody').map((b) => grow(b, WHY_DEEDS)) : []);

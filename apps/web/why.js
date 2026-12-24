// Why a number can be used or not. Every missed limit and every cause is worded once, here, so that
// Review, Results, Checks and the report say the same about the same amount.
import { call } from './engine.js';
import { fixed, plain, readNumber, signed } from './names.js';
import { $, ask, button, el, toast } from './view.js';
import { S, change, nameOf, result } from './work.js';
import { go, pick, render, sentence } from './app.js';

const valueText = (c, v = c.value) => (v == null ? 'not measurable' : c.check === 'Error %' ? signed(v) : fixed(v, c.check === 'Plates' || c.check === 'Signal to noise' ? 0 : 2));
const percentOf = (check) => (/%$/.test(check) ? '%' : '');

/** Every limit that was missed, once: which check of which compound, by which runs, and what the others gave. */
const missedIn = new WeakMap();
export function faults() {
  if (!S.out) return [];
  if (missedIn.has(S.out)) return missedIn.get(S.out);
  const tried = new Map(), missed = new Map();
  for (const r of S.runs) for (const c of result(r)?.checks ?? []) {
    const key = `${c.check}\n${c.compound}`; if (!tried.has(key)) tried.set(key, []); tried.get(key).push({ r, c });
    if (!c.pass) { const side = `${key}\n${c.at_least}`; if (!missed.has(side)) missed.set(side, { check: c.check, compound: c.compound, low: c.at_least, limit: c.limit, key, list: [] }); missed.get(side).list.push({ r, c }); }
  }
  const list = [...missed.values()].map((f) => {
    // A compound that was found leaves no word of it, so those runs are counted by their other checks.
    const all = f.check === 'Found' ? S.runs.filter((r) => result(r).checks.some((c) => c.compound === f.compound)) : tried.get(f.key).map((x) => x.r);
    return { ...f, tried: f.check === 'Found' ? [] : tried.get(f.key), of: all.length, all: f.list.length === all.length, hard: f.check === 'Error %' || f.check === 'Found', shared: f.list.length > 2 && f.list.length > all.length / 2 };
  }).sort((a, b) => b.hard - a.hard || b.list.length - a.list.length);
  missedIn.set(S.out, list);
  return list;
}
/** The missed limit that a check of a run belongs to. */
export const faultIn = (r, check, compound) => faults().find((f) => f.check === check && f.compound === compound && f.list.some((x) => x.r === r));

const SORTS = { standard: 'standard', check: 'check', unknown: 'sample', blank: 'blank' };
/** A run by name, with its number where another has the same name. */
export const oneRun = (r) => (S.runs.filter((x) => nameOf(x) === nameOf(r)).length > 1 ? `${nameOf(r)} (run ${S.runs.indexOf(r) + 1})` : nameOf(r));
/** "Check 10 mg/L", "all 10 standards and checks", "3 of 8 samples". */
function whose(f, list) {
  if (list.length === 1) return oneRun(list[0].r);
  const sorts = [...new Set(list.map((x) => SORTS[x.r.role]))].map((w) => `${w}s`).join(' and '), every = f.all && list.length === f.of;
  return `${every ? (list.length === 2 ? 'both' : `all ${list.length}`) : list.length} ${sorts}`;
}
export function rangeOf(f, list = f.list) {
  const v = list.map((x) => x.c.value).filter((x) => x != null).sort((a, b) => a - b), u = percentOf(f.check), gone = list.length - v.length;
  if (!v.length) return 'It could not be measured';
  const [a, b] = [valueText(f, v[0]), valueText(f, v.at(-1))];
  return `${a === b ? `${a}${u}` : `${a} to ${b}${u}`}${gone ? `, and not measurable in ${gone}` : ''}`;
}
const FAULT = {
  Plates: () => ['has fewer plates than the limit', 'few plates'],
  Tailing: (f) => (f.low ? ['leans forward more than the limit', 'a leaning peak'] : ['tails more than the limit', 'a tailing peak']),
  Resolution: () => ['stands closer to its neighbour than the limit', 'poor separation'],
  'Signal to noise': () => ['is weaker against the noise than the limit', 'a weak signal'],
  Found: () => ['was not found'],
};
/** One missed limit in words. `list` narrows it to the runs that matter to one sample. */
export function faultText(f, list = f.list) {
  const at = whose(f, list), one = list.length === 1, limit = `The limit is ${plain(f.limit)}${percentOf(f.check)}`, v = list[0].c.value;
  if (f.check === 'Error %') {
    if (one && v != null) { const off = `${fixed(Math.abs(v), 1)}% too ${v < 0 ? 'low' : 'high'}`; return { text: `${at} read ${f.compound} ${off}`, detail: limit, brief: `${at} read ${off}` }; }
    return { text: `${at} read ${f.compound} too far from the stated amount`, detail: `${rangeOf(f, list)}. ${limit}`, brief: `${at} read too far off` };
  }
  if (f.check === 'Total %') return { text: `All impurities together are above the limit in ${at}`, detail: `${rangeOf(f, list)}. ${limit}` };
  if (f.check === 'Impurity %') return { text: `${f.compound} is above its limit in ${at}`, detail: `${rangeOf(f, list)}. ${limit}` };
  const [long, short] = FAULT[f.check]?.(f) ?? [`missed the limit for ${f.check.toLowerCase()}`], where = one ? at : `the ${[...new Set(list.map((x) => `${SORTS[x.r.role]}s`))].join(' and ')}`;
  return { text: `${f.compound} ${long} in ${at}`, detail: f.check === 'Found' ? '' : `${rangeOf(f, list)}. ${limit}`, short: short && sentence(`${short} of ${f.compound} in ${where}`), brief: `${short ?? long} in ${where}` };
}

/** What speaks against a sample, or against one compound of it: a state, and each cause once. */
export function against(r, name) {
  const { verdict: v, causes: list = [] } = result(r) ?? {}; if (!v) return null;
  const by = new Map(), put = (key, make) => { if (!by.has(key)) by.set(key, make()); return by.get(key); };
  for (const c of list) {
    if (name && c.compounds.length && !c.compounds.includes(name)) continue;
    const from = c.check && c.compounds.length && S.runs[c.place - 1];
    if (!from) { put(c.text, () => ({ hard: c.hard, compounds: c.compounds, text: c.text })); continue; }
    for (const who of name ? [name] : c.compounds) {
      const f = faultIn(from, c.check, who);
      if (f) put(`${c.check}\n${who}\n${f.low}`, () => ({ hard: c.hard, compounds: [who], f, list: [] })).list.push(f.list.find((x) => x.r === from));
    }
  }
  const causes = [...by.values()].map((c) => (c.f ? { ...c, ...faultText(c.f, c.list) } : c));
  return { state: causes.some((c) => c.hard) ? 'not usable' : causes.length ? 'look' : 'usable', causes, whole: v };
}
/** The gravest cause in a few words, for a table, and how many more there are. */
export const inShort = (v) => { const [first, ...rest] = v.causes; return first ? `${first.short || first.text}${rest.length ? `, and ${rest.length} more` : ''}` : ''; };
/** Whether a cause is this sample's own. What the standards of the whole sequence share is said once, for all. */
export const isOwn = (c) => !c.f?.shared;

/** Opens Checks at one missed limit. */
export function goToFault(f) {
  go('Checks');
  const card = $(`[data-fault="${faults().indexOf(f)}"]`); if (!card) return;
  card.scrollIntoView({ block: 'center' }); card.focus({ preventScroll: true });
}
const seeIt = (c) => c.f && el('button', { type: 'button', className: 'link', onclick: () => goToFault(faults().find((f) => f.check === c.f.check && f.compound === c.f.compound && f.low === c.f.low)) }, 'See the check');
/** A cause as a sentence, with a way to the check behind it. */
export const causeLine = (c) => el('p', {}, `${c.text}.${c.detail ? ` ${c.detail}.` : ''} `, seeIt(c));

// The warning sign ------------------------------------------------------

// Warnings about the size of a peak, and how much it takes before the area is in doubt, in percent.
const SIZE = [/^Too few points/, /^Points are missing/, /^Flat top/, /negative dip/, /^Nothing above the baseline/, /^Cut off/, /^Hardly separated/, /hand baseline cuts/, /another shape than the fitted/, /^Shows only as a shoulder/, /^A peak .* times as large/, /wider than in the standards/];
const GROWS = [[/^Cut at a valley that is ([\d.]+)%/, 10], [/^The baseline bends .* differs by ([\d.]+)%/, 5]], ONCE = [/^Far wider/, /^Before the injection/];
/** Whether a warning says that an area may be wrong by more than a little. The others describe the peak. */
export function sizeInDoubt(text, named) {
  if (SIZE.some((q) => q.test(text)) || (named && ONCE.some((q) => q.test(text)))) return true;
  // A shoulder matters by how high it stands, and one that is only a slow tail does not.
  if (/shoulders? at/.test(text)) return /probably hidden/.test(text) && Math.max(0, ...[...text.matchAll(/([\d.]+)% of its height/g)].map((m) => +m[1])) >= 5;
  return GROWS.some(([q, most]) => +(text.match(q)?.[1] ?? 0) >= most);
}
/** The warnings that deserve a sign beside a peak: about an amount, or about an area somebody would use. */
export function doubts(r, k) {
  const res = result(r), p = res.peaks[k], a = res.amounts.find((x) => x.peak === k), some = S.method.compounds.length > 0;
  // With names given, the named peaks are the ones in use. Without any, that is every peak that is more than a trace.
  const counted = res.related?.peaks?.some((x) => x.peak === k && x.reported);
  if (!a && !counted && (some || Math.abs(p.area_percent) < 1)) return [];
  return (a?.flags ?? p.warnings).filter((w) => sizeInDoubt(w, !!a));
}

// On the Checks page ----------------------------------------------------

const LIMIT_OF = { Plates: ['min_plates', 'Plates at least'], Resolution: ['min_resolution', 'Resolution at least'], 'Signal to noise': ['min_signal_to_noise', 'Signal to noise at least'], 'Error %': ['max_error_percent', 'Error at most (%)'] };
const limitOf = (f) => (f.check === 'Tailing' ? (f.low ? ['min_tailing', 'Tailing at least'] : ['max_tailing', 'Tailing at most']) : LIMIT_OF[f.check]);
let usual;
/** Whether a limit is still the one a new method starts with. */
const untouched = (key, words) => { usual ??= call('defaults').limits; return S.method.limits[key] === usual[key] && !S.trail.some((t) => t.entry.action === 'Change method' && t.entry.detail.startsWith(words)); };
async function changeLimit(f) {
  const [key, words] = limitOf(f), t = await ask(`${words}. Empty means not tested`, plain(f.limit)); if (t == null) return;
  const v = t === '' ? null : readNumber(t); if (t && !(v >= 0)) { toast(`${words} needs a number, not “${t}”`); return; }
  if (v !== f.limit) change('Change method', `${words}: ${plain(v) || 'not tested'}`, () => { S.method.limits[key] = v; });
}
/** Every value beside its limit: red where it was missed, grey where it was kept. */
function dots(f) {
  const seen = f.tried.filter((x) => x.c.value != null); if (!seen.length) return null;
  const lines = f.check === 'Error %' ? [-f.limit, f.limit] : [f.limit], all = [...seen.map((x) => x.c.value), ...lines], lo = Math.min(...all), hi = Math.max(...all), wide = hi - lo || Math.abs(hi) || 1;
  const x = (v) => 4 + (92 * (v - lo)) / wide, rows = [], sorted = [...seen].sort((a, b) => a.c.value - b.c.value);
  // Dots that would cover each other stand on top of each other.
  const placed = sorted.map((q) => { const at = x(q.c.value); let k = 0; while (k < 5 && rows[k] != null && at - rows[k] < 1.9) k++; if (k === 5) k = 0; rows[k] = at; return { q, at, k }; });
  const ends = [placed[0], placed.at(-1)].filter((p, i, two) => !i || p.at - two[0].at > 11);
  return el('div', { className: 'against', role: 'img', 'aria-label': `${f.list.length} of ${seen.length} values miss the limit of ${plain(f.limit)}${percentOf(f.check)}`, style: `--rows:${Math.min(5, rows.length)}` },
    lines.map((l) => [el('i', { className: 'limit', style: `left:${x(l)}%` }), el('span', { className: 'limit', style: `left:${x(l)}%` }, `limit ${l < 0 ? '−' : ''}${plain(Math.abs(l))}${percentOf(f.check)}`)]),
    placed.map(({ q, at, k }) => el('i', { className: q.c.pass ? 'v' : 'v out', style: `left:${at}%;--k:${k}`, title: `${nameOf(q.r)}: ${valueText(q.c)}${percentOf(f.check)}`, onclick: () => openAt(q.r, f.compound) })),
    ends.map((p) => el('span', { className: 'end', style: `left:${p.at}%` }, `${valueText(p.q.c)}${percentOf(f.check)}`)));
}
const openAt = (r, name) => { S.tab = 'Review'; const c = S.method.compounds.findIndex((x) => x.name === name); if (c >= 0) S.last = c; pick(r.id); };
const unfolded = new Set();
/** One missed limit: a sentence, a small picture, and what can be done about it. */
export function faultCards() {
  return faults().map((f, i) => {
    const t = faultText(f), key = `${f.check}\n${f.compound}\n${f.low}`, on = unfolded.has(key), limit = limitOf(f), n = f.list.length;
    return el('article', { className: `fault${f.hard ? ' hard' : ''}`, 'data-fault': String(i), tabIndex: -1 },
      el('h2', {}, `${t.text}.`), t.detail && el('p', { className: 'soft' }, `${t.detail}${limit && untouched(...limit) ? '. It is the one Isocratic starts with: nobody has set it for this method' : ''}.`),
      dots(f),
      el('div', { className: 'row' }, limit && button('Change the limit', () => changeLimit(f)), n === 1 ? button('Look at the peak', () => openAt(f.list[0].r, f.compound), { className: 'btn quiet' }) : button(`The ${n} runs`, () => { if (on) unfolded.delete(key); else unfolded.add(key); render(); }, { className: 'btn quiet', 'aria-expanded': String(on) })),
      on && n > 1 && el('ul', { className: 'plainlist' }, f.list.map((x) => el('li', {}, el('button', { type: 'button', className: 'link', onclick: () => openAt(x.r, f.compound) }, oneRun(x.r)), el('span', {}, f.check === 'Found' ? 'not found' : `${valueText(x.c)}${percentOf(f.check)}`)))));
  });
}
/** What went wrong, counted by cause and not by run. */
export function troubleCount() { const o = S.out; return o?.failed ? Math.max(1, faults().length + o.problems.length + [...o.curves, ...(o.drift ?? []), ...o.repeats].filter((x) => x.pass === false).length + (o.uniformity?.pass === false)) : 0; }
/** The limits most runs miss, for the top of the list of runs, where they would otherwise colour every line. */
export const forEverybody = () => faults().filter((f) => f.shared).map((f) => el('button', { type: 'button', className: 'every', onclick: () => goToFault(f), title: `${faultText(f).text}. ${faultText(f).detail}` }, faultText(f).short || faultText(f).text));

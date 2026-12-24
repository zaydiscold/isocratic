// What an agent may do with an open window, once the person has let it in: ask what is open, turn
// to a place, see what is shown and suggest changes. Only a person's own click can accept one.
// The desktop app brings the questions here. The browser version has no way in, so it offers none.
// The assistant inside the page (assistant.js) uses the same functions, and the same rule holds for it.
import { call } from './engine.js';
import { fixed, short, signed } from './names.js';
import { $, button, choose, el, heads, say, toast } from './view.js';
import { colourAt, drawCurve, drawRun, fitCanvas, ink, under } from './plot.js';
import { curveNames, heightFor, home, png, single, zoomTo } from './chart.js';
import { S, change, compoundAt, compute, countsIn, log, methodIn, nameOf, native, now, restore, result, snapshot, toBase64, unit } from './work.js';
import { go, pick, render, shownPages } from './app.js';

const agentHere = !!native && !/Windows/.test(navigator.userAgent);
const A = { on: false, last: null, touched: 0, moves: new Map(), back: null, offer: null, list: [], count: 0, seen: null };
const MOST_OPEN = 3;

// Letting agents in and out ----------------------------------------------

/** The switch at the foot of the page. */
export const agentSwitch = () => agentHere && !A.on && el('button', { type: 'button', className: 'link', onclick: (e) => e.isTrusted && agentsIn() }, 'Let agents in');

async function agentsIn() {
  if (A.on || $('.veil')) return;
  const yes = 'Let agents in';
  if (await choose('Let agents see this window?', 'Agents on this Mac can then see what is open here, turn to a run or a peak, and suggest changes. Nothing changes until you accept it. This ends when you stop it or close Isocratic.', [yes, 'Cancel']) !== yes) return;
  try { await native.core.invoke('let_agents_in', { on: true }); } catch (e) { toast(String(e?.message ?? e)); return; }
  A.on = true; agentBar(); render();
}
async function agentsOut() {
  await native.core.invoke('let_agents_in', { on: false });
  for (const p of A.list) if (p.status === 'waiting' && !p.inside) settle(p, 'refused', 'The person shut agents out');
  for (const [who, n] of A.moves) if (S.runs.length) log('Agent turned the view', `${who}, ${n} time${n > 1 ? 's' : ''}`);
  Object.assign(A, { on: false, last: null, back: null, offer: null }); A.moves.clear();
  agentBar(); render();
}

export async function joinAgents() {
  if (!agentHere) return;
  // A window that was loaded again starts shut, whatever was open before.
  await native.core.invoke('let_agents_in', { on: false });
  for (const type of ['pointerdown', 'pointermove', 'keydown', 'wheel']) addEventListener(type, (e) => { if (e.isTrusted) A.touched = performance.now(); }, { capture: true, passive: true });
  await native.event.listen('menu', ({ payload }) => { if (payload === 'agents') { if (A.on) agentsOut(); else agentsIn(); } });
  await native.event.listen('agent-ask', async ({ payload }) => {
    const { id, ask, args = {}, agent = {} } = payload;
    try {
      if (!A.on || !Object.hasOwn(ANSWERS, ask)) throw new Error('the person has shut agents out');
      const who = { name: String(agent.name || 'unknown').slice(0, 60), version: String(agent.version || '').slice(0, 60) };
      if (A.last !== who.name) { A.last = who.name; agentBar(); }
      await native.core.invoke('agent_reply', { id, ok: await ANSWERS[ask](args, who) });
    } catch (e) { await native.core.invoke('agent_reply', { id, error: String(e?.message ?? e) }); }
  });
}

// The bar at the top, for as long as agents can look in.
function agentBar() {
  $('#agents')?.remove();
  if (!A.on) return;
  document.body.prepend(el('div', { id: 'agents', role: 'region', 'aria-label': 'Agents' }, el('span', { className: 'eye' }), el('span', {}, el('b', {}, A.last ?? 'Agents'), ' can see this window'),
    A.offer && button(`Show me ${A.offer.text}`, (e) => { if (!e.isTrusted) return; const { act } = A.offer; A.offer = null; act(); agentBar(); }, { className: 'btn' }),
    A.back && button('Back to my view', () => { const was = A.back; A.back = null; agentBar(); agentReturn(was); }, { className: 'btn' }),
    el('span', { className: 'grow' }), button('Stop', (e) => e.isTrusted && agentsOut(), { className: 'btn' })));
}

// Answers ---------------------------------------------------------------

/** A short name for the state of the sequence. Any change to it gives another. */
export const agentState = () => call('seal', { method: S.method, runs: S.runs.map(({ id, trace, role, amount, amounts, dilution, sample, edits, skip }) => ({ sha256: S.all.get(id).run.sha256, trace, role, amount, amounts, dilution, sample, edits, skip })) }).contents.slice(0, 12);
export const needRuns = () => { if (!S.runs.length) throw new Error('nothing is open in this window. Ask the person to open files first'); };
export const verdict = (o = S.out) => (!o || !(o.passed + o.failed) ? 'nothing was tested' : o.failed ? `${o.failed} of ${o.passed + o.failed} checks failed` : `all ${o.passed} checks passed`);
export const six = (v) => (typeof v === 'number' && Number.isFinite(v) ? Number(v.toPrecision(6)) : v ?? null);
export const amountWord = (a) => (a.amount != null ? six(a.amount) : a.note || 'no amount');

export function agentStatus() {
  if (!S.runs.length) return { project: null, note: 'Nothing is open in this window' };
  const r = now(), res = result(), p = res.peaks[S.peak], failed = S.runs.flatMap((x, i) => result(x).checks.filter((c) => !c.pass).map((c) => [i + 1, nameOf(x), c.compound, c.check, c.check === 'Found' ? 'not found' : c.value == null ? 'could not be measured' : six(c.value)]));
  return {
    project: S.name, saved: !S.dirty, state: agentState(), page: S.tab.toLowerCase(), shown_as: S.tab === 'Review' ? S.mode.toLowerCase() : undefined,
    run: S.runs.indexOf(r) + 1, sample: nameOf(r), signal: r.signal.name, view: S.view && S.tab === 'Review' ? { from: six(S.view.x0), to: six(S.view.x1), low: six(S.view.y0), high: six(S.view.y1) } : undefined,
    selected: p ? { peak: S.peak + 1, compound: res.amounts[compoundAt(res, S.peak)]?.compound, retention_min: six(p.retention_min) } : undefined,
    verdict: verdict(), failed_checks: failed.length ? { columns: ['run', 'sample', 'compound', 'check', 'value'], rows: failed.slice(0, 30), more: failed.length > 30 ? failed.length - 30 : undefined } : undefined,
    problems: S.out.problems.length ? S.out.problems.map((x) => ({ run: S.runs.findIndex((q) => q.id === x.run) + 1, problem: x.problem })) : undefined,
    compounds: S.method.compounds.map((c) => c.name), runs: { columns: ['run', 'sample', 'role', 'hand edits'], rows: S.runs.slice(0, 200).map((x, i) => [i + 1, nameOf(x), x.role, x.edits.length]), more: S.runs.length > 200 ? S.runs.length - 200 : undefined },
    suggestions_waiting: A.list.filter((x) => x.status === 'waiting' && !x.inside).map((x) => x.id),
  };
}

/** Finds a place by run, compound, peak, stretch or page: { text, turn, found }. Nothing moves until `turn` is called. */
export function agentPlace(args) {
  needRuns();
  const { page, run, compound, peak, from, to } = args, r = run == null ? now() : S.runs[run - 1], zoom = compound != null || peak != null || from != null || to != null;
  if (!r) throw new Error(`there is no run ${run}. This window has ${S.runs.length}`);
  if ((compound != null) + (peak != null) + (from != null || to != null) > 1) throw new Error('choose one: compound, peak, or a stretch with from and to');
  const tab = page == null ? null : shownPages().find((p) => p.name.toLowerCase() === page);
  if (page != null && !tab) throw new Error(`the page ${page} has nothing to show here. Open now: ${shownPages().map((p) => p.name.toLowerCase()).join(', ')}`);
  if (tab && tab.name !== 'Review' && zoom) throw new Error('compound, peak, from and to are places on the review page');
  const res = result(r), c = compound == null ? -1 : S.method.compounds.findIndex((x) => x.name === compound);
  if (compound != null && c < 0) throw new Error(`there is no compound ${compound}. The method has: ${S.method.compounds.map((x) => x.name).join(', ') || 'none'}`);
  const k = peak != null ? peak - 1 : c >= 0 ? res.amounts[c].peak : null;
  if (peak != null && !res.peaks[k]) throw new Error(`there is no peak ${peak}. Run ${S.runs.indexOf(r) + 1} has ${res.peaks.length}`);
  const s = r.signal, end = s.start_min + s.step_min * (s.values.length - 1), x0 = Math.max(s.start_min, from ?? s.start_min), x1 = Math.min(end, to ?? end);
  if (!(x1 - x0 > s.step_min * 12)) throw new Error(`that stretch is too short to show. The run goes from ${fixed(s.start_min, 2)} to ${fixed(end, 2)} ${countsIn(r)}`);
  const turn = () => {
    if (zoom && S.mode !== 'One') { S.mode = 'One'; home(); }
    if (run != null) pick(r.id);
    if (zoom || tab?.name === 'Review') S.tab = 'Review';
    if (c >= 0) S.last = c;
    if (zoom) S.peak = k;
    if (k != null && res.peaks[k]) zoomTo(res.peaks[k]);
    else if (c >= 0) { const { retention_min: t, window_min: w } = S.method.compounds[c], a = Math.max(s.start_min, t - 4 * w), b = Math.min(end, t + 4 * w); if (b > a) S.view = { x0: a, x1: b, ...heightFor(s, a, b, res) }; } else if (zoom) S.view = { x0, x1, ...heightFor(s, x0, x1, res) };
    if (tab) go(tab.name); else render();
  };
  const text = [run != null && `run ${run}`, compound ?? (peak != null && `peak ${peak}`), (from != null || to != null) && `${fixed(x0, 2)} to ${fixed(x1, 2)} ${countsIn()}`, tab && !zoom && `the page ${tab.name}`].filter(Boolean).join(', ') || 'this run';
  return { text, turn, missing: compound != null && k == null ? `${compound} was not found in this run. The view shows where it was looked for` : undefined };
}
/** Where the person is, to bring them back later. */
export const agentHold = () => ({ tab: S.tab, mode: S.mode, at: S.at, peak: S.peak, last: S.last, view: S.view && { ...S.view } });
export function agentReturn({ at, view, ...rest }) { Object.assign(S, rest, { view }); if (S.runs.some((r) => r.id === at)) S.at = at; if (!view) home(); render(); }

function agentShow(args, who) {
  const { text, turn, missing } = agentPlace(args), act = () => { A.back ??= agentHold(); A.moves.set(who.name, (A.moves.get(who.name) ?? 0) + 1); turn(); agentBar(); };
  // A person at work is never pulled away.
  if ($('.veil') || S.draft || S.tool || performance.now() - A.touched < 3000) { A.offer = { text, act }; agentBar(); return { shown: false, why: 'The person is working. A button to look was left at the top of the window' }; }
  act();
  return { shown: true, page: S.tab.toLowerCase(), run: S.runs.indexOf(now()) + 1, not_found: missing, view: S.view && S.tab === 'Review' ? { from: six(S.view.x0), to: six(S.view.x1) } : undefined };
}

async function agentLook() {
  if (!S.runs.length) return agentStatus();
  const { runs, ...o } = agentStatus();
  let blob;
  if (S.tab === 'Review') {
    blob = await png(1.25);
    if (S.mode === 'One') {
      const res = result(), r = now();
      o.peaks = { columns: ['peak', 'compound', 'retention_min', 'area', 'height', 'amount', 'by hand', 'warnings'], rows: res.peaks.map((p, k) => { const a = res.amounts[compoundAt(res, k)]; return [k + 1, a?.compound ?? null, six(p.retention_min), six(p.area), six(p.height), a ? amountWord(a) : null, !!p.manual, (a?.flags ?? p.warnings).join('. ')]; }).filter((x) => !S.view || (x[2] >= S.view.x0 && x[2] <= S.view.x1)).slice(0, 60) };
      o.edits = r.edits.length ? r.edits : undefined; o.notes = [...r.run.notes, ...res.notes];
    }
  } else {
    o.text = $('.main').innerText.replace(/[ \t]+/g, ' ').replace(/\n\s*\n+/g, '\n').slice(0, 6000);
    // The largest drawing on the page, on the colour of its card.
    const big = [...document.querySelectorAll('.main canvas')].sort((a, b) => b.width * b.height - a.width * a.height)[0];
    if (big?.width > 200 && big.height > 100) { const copy = Object.assign(document.createElement('canvas'), { width: big.width, height: big.height }), ctx = copy.getContext('2d'); ctx.fillStyle = ink('card'); ctx.fillRect(0, 0, copy.width, copy.height); ctx.drawImage(big, 0, 0); blob = await new Promise((done) => copy.toBlob(done, 'image/png')); }
  }
  if (blob) o.picture = toBase64(new Uint8Array(await blob.arrayBuffer()));
  return o;
}

// Suggestions -----------------------------------------------------------

const agentNumber = (v, what) => { if (typeof v !== 'number' || !Number.isFinite(v)) throw new Error(`${what} must be a number`); return v; };
const EDITS = { set: ['start_min', 'end_min'], split: ['at_min'], remove: ['start_min', 'end_min'] };
const PLACE = { fixed_windows: null, curve: 'calibration', weight: 'calibration', height: 'calibration', peak_width_min: 'integration', widening: 'integration', slope: 'integration', min_height: 'integration', from_min: 'integration', to_min: 'integration', overlap: 'integration', dips: 'integration' };
/** Makes the changes of a suggestion and says what each one is. The same words as try_changes. */
function agentApply(changes) {
  if (!Array.isArray(changes) || !changes.length || changes.length > 50) throw new Error('changes must be a list of 1 to 50');
  return changes.map((c, i) => {
    const at = `changes[${i}]`, acts = ['edit', 'clear_edit', 'leave_out', 'bring_back', 'compound', 'setting'].filter((k) => c?.[k] != null);
    if (acts.length !== 1) throw new Error(`${at} must do one thing: edit, clear_edit, leave_out, bring_back, compound or setting`);
    const [act] = acts, known = (name) => { const k = S.method.compounds.find((x) => x.name === name); if (!k) throw new Error(`${at} names ${name}, which is not in the method`); return k; };
    if (act === 'compound') {
      const k = known(c.compound), said = [];
      for (const [f, word] of [['retention_min', 'looked for at'], ['window_min', 'window']]) if (c[f] != null) { said.push(`${word} ${fixed(k[f], 3)} to ${fixed(agentNumber(c[f], `${at}.${f}`), 3)} ${methodIn()}`); k[f] = c[f]; }
      if (!said.length) throw new Error(`${at} needs retention_min or window_min`);
      return `${c.compound}: ${said.join(', ')}`;
    }
    if (act === 'setting') {
      if (!Object.hasOwn(PLACE, c.setting) || c.value === undefined) throw new Error(`${at} needs a setting and a value`);
      const of = (m) => (PLACE[c.setting] ? m[PLACE[c.setting]] : m), was = of(S.method)[c.setting];
      of(S.method)[c.setting] = c.value ?? of(call('defaults'))[c.setting] ?? (c.setting === 'dips' ? false : null);
      const word = (v) => (v == null ? 'automatic' : typeof v === 'boolean' ? (v ? 'on' : 'off') : String(v));
      return `${SETTING[c.setting]}: ${word(was)} to ${word(of(S.method)[c.setting])}`;
    }
    const r = S.runs[c.run - 1]; if (!r) throw new Error(`${at}: there is no run ${c.run}. This window has ${S.runs.length}`);
    if (act === 'edit') {
      const e = c.edit, want = Object.hasOwn(EDITS, e.kind) && EDITS[e.kind]; if (!want) throw new Error(`${at}.edit.kind can be set, split or remove`);
      r.edits.push({ kind: e.kind, ...Object.fromEntries(want.map((k) => [k, agentNumber(e[k], `${at}.edit.${k}`)])) });
      const span = `${fixed(e.start_min, 3)} to ${fixed(e.end_min, 3)} ${countsIn(r)}`;
      return `${nameOf(r)}: ${{ set: `draw the baseline from ${span}`, remove: `take out peaks from ${span}`, split: `split the peak at ${fixed(e.at_min, 3)} ${countsIn(r)}` }[e.kind]}`;
    }
    if (act === 'clear_edit') { const [e] = r.edits.splice(c.clear_edit - 1, 1); if (!e) throw new Error(`${at}: run ${c.run} has no hand edit ${c.clear_edit}`); return `${nameOf(r)}: take back the hand edit ${e.kind === 'split' ? `at ${fixed(e.at_min, 3)}` : `from ${fixed(e.start_min, 3)} to ${fixed(e.end_min, 3)}`} ${countsIn(r)}`; }
    const { name } = known(c[act]), out = act === 'leave_out'; if (r.skip.includes(name) === out) throw new Error(`${at}: ${name} is ${out ? 'left out of' : 'on'} its curve in run ${c.run} already`);
    r.skip = out ? [...r.skip, name] : r.skip.filter((n) => n !== name);
    return `${nameOf(r)}: ${out ? 'leave it out of' : 'put it back on'} the curve of ${name}`;
  });
}
const SETTING = { fixed_windows: 'Fixed time windows', curve: 'Curve', weight: 'Weight', height: 'Heights in place of areas', peak_width_min: 'Narrowest peak', widening: 'Widening', slope: 'Slope', min_height: 'Smallest height', from_min: 'Find peaks from', to_min: 'Find peaks to', overlap: 'Merged peaks', dips: 'Count dips' };

const agentMarks = () => S.runs.flatMap((r, i) => { const res = result(r); return [...res.notes, ...res.amounts.flatMap((a) => a.flags.map((f) => `${a.compound}: ${f}`)), ...res.peaks.flatMap((p, k) => (compoundAt(res, k) < 0 ? p.warnings.map((w) => `peak at ${fixed(p.retention_min, 2)} min: ${w}`) : []))].map((t) => `Run ${i + 1}, ${t}`); });

/** Works a suggestion through and puts everything back. The numbers are the engine's, never the agent's. */
export function agentTry(changes) {
  const text = snapshot(), { at, peak, last, out } = S, sums = () => S.runs.map((r) => result(r)), lone = (r, v) => ({ ...single(false, r, v), selected: null, hover: null, draft: null, theirs: null });
  const was = sums(), marks = agentMarks(), curves = S.out.curves;
  const first = changes?.find?.((c) => c?.run != null), id = (S.runs[first?.run - 1] ?? now()).id, runOf = () => S.runs.find((r) => r.id === id), n = S.runs.findIndex((r) => r.id === id);
  // What the drawing of today needs must be taken along before anything moves.
  const picture = { before: lone(runOf(), null) };
  try {
    const said = agentApply(changes); compute();
    const is = sums(), rows = [], other = [];
    S.runs.forEach((r, i) => {
      was[i].amounts.forEach((a) => {
        const b = is[i].amounts.find((x) => x.compound === a.compound), pa = was[i].peaks[a.peak], pb = is[i].peaks[b?.peak]; if (!b) return;
        if (a.amount !== b.amount || pa?.area !== pb?.area || a.note !== b.note) rows.push({ run: i + 1, sample: nameOf(r), compound: a.compound, before: amountWord(a), after: amountWord(b), percent: a.amount ? (b.amount / a.amount - 1) * 100 : null, area: [six(pa?.area), six(pb?.area)] });
      });
      const bare = (res) => res.peaks.filter((p, k) => compoundAt(res, k) < 0).map((p) => `${p.retention_min} ${p.area}`), [x, y] = [bare(was[i]), bare(is[i])];
      if (x.some((p) => !y.includes(p)) || y.some((p) => !x.includes(p))) other.push(i + 1);
    });
    const moved = JSON.stringify(curves.map((c) => c.fit)) !== JSON.stringify(S.out.curves.map((c) => c.fit));
    if (!rows.length && !other.length && !moved && verdict(out) === verdict()) throw new Error('these changes make no difference to any result, so there is nothing to suggest');
    // The stretch around the peaks that differ, or the whole run.
    const r = runOf(), s = r.signal, end = s.start_min + s.step_min * (s.values.length - 1), same = (p, l) => l.some((q) => q.start_min === p.start_min && q.end_min === p.end_min && q.area === p.area), odd = [...was[n].peaks.filter((p) => !same(p, is[n].peaks)), ...is[n].peaks.filter((p) => !same(p, was[n].peaks))];
    const lo = Math.min(...odd.map((p) => p.start_min)), hi = Math.max(...odd.map((p) => p.end_min)), pad = (hi - lo) * 0.35, near = odd.length && odd.length < 6, x0 = near ? Math.max(s.start_min, lo - pad) : s.start_min, x1 = near ? Math.min(end, hi + pad) : end;
    const [h0, h1] = [heightFor(s, x0, x1, was[n]), heightFor(s, x0, x1, is[n])], view = { x0, x1, y0: Math.min(h0.y0, h1.y0), y1: Math.max(h0.y1, h1.y1) };
    const c = !odd.length && moved ? curves.findIndex((x, i) => JSON.stringify(x.fit) !== JSON.stringify(S.out.curves[i].fit)) : -1, curve = (x) => ({ curve: x, colour: colourAt(c), names: curveNames(x), unknowns: [] });
    Object.assign(picture, c >= 0 ? { kind: 'curve', of: S.out.curves[c].compound, before: curve(curves[c]), after: curve(S.out.curves[c]) } : { kind: 'run', of: nameOf(r), before: { ...picture.before, view }, after: lone(r, view) });
    // A line drawn by hand that leaves the old baseline by much of the height cuts through a peak.
    const cuts = S.runs.flatMap((x, i) => is[i].peaks.filter((p) => p.manual && !same(p, was[i].peaks)).flatMap((p) => ['start', 'end'].map((side, e) => {
      const at = p[`${side}_min`], old = was[i].peaks.find((q) => at >= q.start_min && at <= q.end_min); if (!old) return null;
      const line = under(old), k = Math.max(1, line.findIndex((q) => q[0] >= at)), [a, b] = [line[k - 1], line[k]], off = p.baseline[e] - (b[0] > a[0] ? a[1] + (b[1] - a[1]) * (at - a[0]) / (b[0] - a[0]) : a[1]), tall = Math.max(p.height, ...was[i].peaks.filter((q) => q.retention_min >= p.start_min && q.retention_min <= p.end_min).map((q) => q.height));
      return Math.abs(off) > 0.05 * tall && `Run ${i + 1}: the ${side} of the suggested baseline lies ${short(Math.abs(off))} ${off > 0 ? 'above' : 'below'} the one there now, ${Math.round((Math.abs(off) / tall) * 100)}% of the height of the peak. It probably runs through a peak, and the area is then wrong`;
    }).filter(Boolean)));
    const fresh = cuts.concat(agentMarks().filter((m) => !marks.includes(m)));
    return { said, rows, other, picture, was: verdict(out), is: verdict(), fresh };
  } finally { restore(text); compute(); Object.assign(S, { at, peak, last }); }
}

export function agentPropose({ state, reason, changes }, who, inside = false) {
  needRuns();
  if (typeof reason !== 'string' || !reason.trim()) throw new Error('reason is empty. The person needs to know why');
  if (S.draft || document.activeElement?.matches?.('.main input')) throw new Error('the person is in the middle of a change. Try again in a moment');
  if (state !== agentState()) throw new Error('the sequence has changed since that state. Ask app_status again and look at what is there now');
  if (A.list.filter((p) => p.status === 'waiting').length >= MOST_OPEN) throw new Error(`${MOST_OPEN} suggestions are waiting already. Let the person answer them first`);
  const text = JSON.stringify(changes);
  if (A.list.some((p) => p.status === 'refused' && p.text === text && p.state === state)) throw new Error('the person has refused exactly this. Ask them before you suggest it again');
  const found = agentTry(changes), p = { id: `s${++A.count}`, status: 'waiting', note: '', who, inside, reason: reason.trim().slice(0, 300), changes: JSON.parse(text), text, state, found };
  A.list.push(p); if (A.list.length > 60) A.list.shift();
  agentCard(); say(`${who.name} suggests a change`);
  return { proposal: p.id, status: 'waiting', ...agentFound(found), next: 'It is on the screen. Only the person can accept it. Ask app_proposal what became of it' };
}
export const agentFound = ({ rows, other, was, is, fresh }) => ({ amounts: rows.length ? { columns: ['run', 'sample', 'compound', 'before', 'after', 'change_percent', 'area_before', 'area_after'], rows: rows.slice(0, 40).map((x) => [x.run, x.sample, x.compound, x.before, x.after, x.percent == null ? null : +x.percent.toFixed(2), ...x.area]), more: rows.length > 40 ? rows.length - 40 : undefined } : undefined, unnamed_peaks_differ_in_runs: other.length ? other : undefined, verdict_before: was, verdict_after: is, new_warnings: fresh.length ? fresh.slice(0, 20) : undefined, new_warnings_not_listed: fresh.length > 20 ? fresh.length - 20 : undefined });

function agentProposal({ proposal, withdraw }) {
  const p = A.list.find((x) => x.id === proposal && !x.inside); if (!p) throw new Error(`there is no suggestion ${proposal} in this window`);
  agentCheck();
  if (withdraw === true && p.status === 'waiting') settle(p, 'withdrawn');
  return { proposal: p.id, status: p.status, note: p.note || undefined, state: S.runs.length ? agentState() : undefined, verdict: S.runs.length ? verdict() : undefined };
}

/** What became of the suggestions made from inside the page. */
export const insideSuggestions = () => A.list.filter((p) => p.inside).map(({ id, status, note, reason, found }) => ({ id, status, note, reason, said: found.said }));

const ANSWERS = { status: agentStatus, show: agentShow, look: agentLook, propose: agentPropose, proposal: agentProposal };

const agentMark = (p) => ({ agent: { ...p.who, name_is: 'claimed' }, suggestion: p.id, reason: p.reason, changes: p.changes, ...(p.note && { note: p.note }) });
function settle(p, status, note = p.note) {
  Object.assign(p, { status, note });
  if (S.runs.length && status !== 'stale') log(status === 'withdrawn' ? 'Agent took a suggestion back' : 'Refuse agent suggestion', `${p.who.name}: ${p.found.said.join('. ')}`, agentMark(p));
  p.found.picture = null; agentCard(); if (p.inside) A.told?.();
}
/** Calls back whenever a suggestion from inside the page was answered or no longer fits. */
export const onSettled = (act) => { A.told = act; };
/** A suggestion fits only the sequence it was made for. Looked at after every change on the page. */
export function agentCheck() {
  const open = A.list.filter((p) => p.status === 'waiting'); if (!open.length) return;
  agentCard();
  const text = S.runs.length ? snapshot() : ''; if (text === A.seen) return;
  A.seen = text; const state = text && agentState();
  for (const p of open) if (p.state !== state) settle(p, 'stale');
}

function agentAccept(p, note) {
  p.note = note;
  agentCheck(); if (p.status !== 'waiting') { toast('The sequence has changed since this was suggested, so it no longer fits'); return; }
  const { rows, said } = p.found, sum = (k) => Object.fromEntries(rows.slice(0, 50).map((x) => [`Run ${x.run} ${x.compound}`, x[k]]));
  // Settled first, since the change itself makes every other suggestion out of date.
  p.status = 'accepted';
  if (!change('Accept agent suggestion', `${said.join('. ')}. Suggested by ${p.who.name}: “${p.reason}”`, () => agentApply(p.changes), { ...agentMark(p), before: sum('before'), after: sum('after') })) p.status = 'refused';
  p.found.picture = null; agentCard(); if (p.inside) A.told?.();
  if (p.status === 'accepted') toast('Accepted. Undo takes it back');
}

function agentCard() {
  const old = $('#suggested'), open = A.list.filter((p) => p.status === 'waiting'), [p] = open, look = `${open.length} ${document.documentElement.dataset.theme}`;
  if (!p) { old?.remove(); return; }
  if (old?.dataset.of === p.id && old.dataset.look === look) return;
  const { rows, other, said, was, is, fresh, picture } = p.found, typed = old?.dataset.of === p.id ? old.querySelector('input').value : '';
  const note = el('input', { value: typed, placeholder: `A note for the ${p.inside ? 'model' : 'agent'}, if you like`, 'aria-label': `Note for the ${p.inside ? 'model' : 'agent'}`, maxLength: 300 });
  // Only a real click or key counts. A script on the page cannot press these.
  const own = (act) => (e) => { if (e.isTrusted) act(note.value.trim()); };
  const canvas = (word) => el('figure', {}, el('figcaption', {}, word), el('canvas', { role: 'img', 'aria-label': `${word}: ${picture.of}` })), draws = [canvas('Now'), canvas('Suggested')];
  const word = (v) => (typeof v === 'number' ? short(v) : v);
  const card = el('section', { id: 'suggested', 'data-of': p.id, 'data-look': look, role: 'region', 'aria-label': 'Suggested change' },
    el('header', {}, el('h2', {}, `${p.who.name} suggests`), open.length > 1 && el('small', {}, `1 of ${open.length}`)),
    el('ul', { className: 'todo' }, said.slice(0, 6).map((t) => el('li', {}, t)), said.length > 6 && el('li', {}, `and ${said.length - 6} more changes`)),
    el('blockquote', {}, p.reason, el('footer', {}, `The ${p.inside ? 'model' : 'agent'}’s own words`)),
    el('div', { className: 'pair' }, draws), el('p', { className: 'soft small' }, `${picture.of}${picture.kind === 'curve' ? ', calibration curve' : ''}`),
    rows.length > 0 && el('table', {}, heads([['Sample', 'l'], ['Compound', 'l'], `Now${unit() && ` (${unit().trim()})`}`, 'Suggested', 'Change']), el('tbody', {}, rows.slice(0, 6).map((x) => el('tr', {}, el('td', { className: 'l', title: x.sample }, x.sample), el('td', { className: 'l' }, x.compound), el('td', {}, word(x.before)), el('td', {}, word(x.after)), el('td', {}, x.percent == null ? '' : `${signed(x.percent)}%`))))),
    el('p', { className: 'small' }, [rows.length > 6 && `${rows.length - 6} more amounts change.`, other.length && `Peaks without a name change in ${other.length === 1 ? `run ${other[0]}` : `${other.length} runs`}.`, `Checks: ${was}${is === was ? ', and that stays so' : ` now, ${is} then`}.`].filter(Boolean).join(' ')),
    fresh.length > 0 && el('div', { className: 'note' }, fresh.slice(0, 4).map((t) => el('div', {}, `New: ${t}`)), fresh.length > 4 && el('div', {}, `and ${fresh.length - 4} more new warnings`)),
    note, el('div', { className: 'row' }, button('Accept', own((t) => agentAccept(p, t)), { className: 'btn solid' }), button('Refuse', own((t) => settle(p, 'refused', t))), el('span', { className: 'grow' }), !p.inside && button('Refuse all and stop', own(agentsOut), { className: 'btn quiet' })));
  old?.remove(); document.body.append(card);
  draws.forEach((d, i) => { const { ctx, w, h } = fitCanvas(d.lastChild), o = i ? picture.after : picture.before; if (picture.kind === 'curve') drawCurve(ctx, w, h, o); else drawRun(ctx, w, h, o); });
}

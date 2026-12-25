// What an agent may do with an open window, once the person has let it in: ask what is open, turn
// to a place, see what is shown and suggest changes. Only a person's own click can accept one.
// The desktop app brings the questions here. The browser version has no way in, so it offers none.
// The assistant inside the page (assistant.js) uses the same functions, and the same rule holds for it.
import { blood } from './blood.js';
import { askRuns } from './acts.js';
import { hideKeys } from './wire.js';
import { call, ready } from './engine.js';
import { $, choose, el, grow, say, toast } from './view.js';
import { colourAt, drawCurve, drawRun, fitCanvas, ink } from './plot.js';
import { curveNames, heightFor, home, png, single, zoomTo } from './chart.js';
import { S, change, compute, countsIn, log, methodIn, nameOf, native, now, restore, result, snapshot, toBase64, unit } from './work.js';
import { go, pick, render, shownPages } from './app.js';

// A new desktop window has no method until the first file opens.
function agentAsk(name, ...args) {
  if (S.method) return askRuns(name, ...args);
  blood('see', { runs: [], compounds: 0, method: null }, null);
  return blood(name, ...args);
}

const agentHere = !!native && !/Windows/.test(navigator.userAgent);
const A = { on: false, last: null, touched: 0, moves: new Map(), back: null, offer: null, list: [], count: 0, seen: null };

// Letting agents in and out ----------------------------------------------

/** The switch at the foot of the page. */
export const agentSwitch = () => agentHere && !A.on && el('button', { type: 'button', className: 'link', onclick: (e) => e.isTrusted && agentsIn() }, 'Let agents in');

async function agentsIn() {
  if (A.on || $('.veil')) return;
  try { await ready; await loadExtra(); } catch (e) { toast(e.message); return; }
  if (A.on || $('.veil')) return;
  const [title, body, choices] = agentAsk('agentDoor');
  if (await choose(title, body, choices) !== choices[0]) return;
  try { await native.core.invoke('let_agents_in', { on: true }); } catch (e) { toast(String(e?.message ?? e)); return; }
  A.on = true; agentBar(); render();
}
async function agentsOut() {
  await native.core.invoke('let_agents_in', { on: false });
  for (const p of A.list) if (p.status === 'waiting' && !p.inside) settle(p, 'refused', agentAsk('agentStopped'));
  for (const [who, n] of A.moves) if (S.runs.length) log(...agentAsk('agentMoves', who, n));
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
      if (ask === 'propose') await loadExtra();
      await native.core.invoke('agent_reply', { id, ok: await ANSWERS[ask](args, who) });
    } catch (e) { await native.core.invoke('agent_reply', { id, error: String(e?.message ?? e) }); }
  });
}

// The bar at the top, for as long as agents can look in.
function agentBar() {
  $('#agents')?.remove();
  if (!A.on) return;
  const bar = grow(agentAsk('agentBar', A.last, A.offer?.text, !!A.back)), buttons = [...bar.querySelectorAll('button')];
  if (A.offer) buttons.shift().onclick = e => { if (!e.isTrusted) return; const { act } = A.offer; A.offer = null; act(); agentBar(); };
  if (A.back) buttons.shift().onclick = () => { const was = A.back; A.back = null; agentBar(); agentReturn(was); };
  buttons.shift().onclick = e => e.isTrusted && agentsOut();
  document.body.prepend(bar);
}

// Answers ---------------------------------------------------------------

/** A short name for the state of the sequence. Any change to it gives another. */
export const agentState = () => call('seal', { method: S.method, runs: S.runs.map(({ id, trace, role, amount, amounts, dilution, sample, edits, skip }) => ({ sha256: S.all.get(id).run.sha256, trace, role, amount, amounts, dilution, sample, edits, skip })) }).contents.slice(0, 12);
export const needRuns = () => { agentAsk('needRuns'); };
export const verdict = (o = S.out) => agentAsk('agentVerdict', o?.passed, o?.failed);
export const six = (v) => agentAsk('agentSix', v);
export const amountWord = (a) => agentAsk('amountWord', a.amount, a.note);

const agentList = () => A.list.map(({ id, status, inside }) => ({ id, status, inside }));
export const agentStatus = () => agentAsk('agentStatus', S.name, S.dirty, S.runs.length ? agentState() : null, now()?.signal.name, S.view, agentList(), ...S.runs.slice(0, 200).map((r) => r.edits.length));

/** Finds a place by run, compound, peak, stretch or page: { text, turn, found }. Nothing moves until `turn` is called. */
export function agentPlace(args) {
  const r = args.run == null ? now() : S.runs[args.run - 1], s = r?.signal, res = r && result(r);
  const [text, missing, acts] = agentAsk('agentPlace', args, args.page == null ? [] : shownPages().map(p => p.name), countsIn(), s && [s.start_min, s.step_min, s.values.length, countsIn(r)]);
  const ops = { one: () => { if (S.mode !== 'One') { S.mode = 'One'; home(); } }, pick: () => pick(r.id), review: () => { S.tab = 'Review'; },
    last: c => { S.last = c; }, peak: k => { S.peak = k; }, zoom: k => zoomTo(res.peaks[k]), span: (x0, x1) => { S.view = { x0, x1, ...heightFor(s, x0, x1, res) }; }, go, render };
  return { text, turn: () => { for (const [op, ...a] of acts) ops[op](...a); }, missing: missing ?? undefined };
}
/** Where the person is, to bring them back later. */
export const agentHold = () => ({ tab: S.tab, mode: S.mode, at: S.at, peak: S.peak, last: S.last, view: S.view && { ...S.view } });
export function agentReturn({ at, view, ...rest }) { Object.assign(S, rest, { view }); if (S.runs.some((r) => r.id === at)) S.at = at; if (!view) home(); render(); }

function agentShow(args, who) {
  const { text, turn, missing } = agentPlace(args), act = () => { A.back ??= agentHold(); A.moves.set(who.name, (A.moves.get(who.name) ?? 0) + 1); turn(); agentBar(); };
  // A person at work is never pulled away.
  const busy = agentAsk('agentBusy', !!($('.veil') || S.draft || S.tool), performance.now() - A.touched);
  if (busy) { A.offer = { text, act }; agentBar(); return busy; }
  act();
  return agentAsk('agentShown', missing, S.view);
}

async function agentLook() {
  if (!S.runs.length) return agentStatus();
  const { runs, ...o } = agentStatus();
  let blob;
  if (S.tab === 'Review') {
    blob = await png(1.25);
    if (S.mode === 'One') {
      const res = result(), r = now();
      o.peaks = agentAsk('agentPeaks', S.view);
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

function agentApply(changes) {
  agentAsk('agentCount', changes);
  return changes.map((c, i) => {
    const r = S.runs[c?.run - 1];
    const [said, patches] = agentAsk('agentApply', c, i, S.method, methodIn(), c?.setting != null && c.value === null ? call('defaults') : null, countsIn(r), r && { edits: r.edits, skip: r.skip });
    patches.forEach(patchState);
    return said;
  });
}

/** Works a suggestion through and puts everything back. The numbers are the engine's, never the agent's. */
export function agentTry(changes) {
  const text = snapshot(), { at, peak, last, out } = S, sums = () => S.runs.map((r) => result(r)), lone = (r, v) => ({ ...single(false, r, v), selected: null, hover: null, draft: null, theirs: null });
  const was = sums(), curves = S.out.curves;
  const first = changes?.find?.((c) => c?.run != null), id = (S.runs[first?.run - 1] ?? now()).id, runOf = () => S.runs.find((r) => r.id === id), n = S.runs.findIndex((r) => r.id === id);
  // What the drawing of today needs must be taken along before anything moves.
  const picture = { before: lone(runOf(), null) };
  try {
    const said = agentApply(changes); compute();
    const is = sums(), r = runOf(), s = r.signal, fits = list => list.map(x => JSON.stringify(x.fit));
    const [rows, other, fresh, x0, x1, c] = agentAsk('agentDiff', was.map(({ peaks, amounts, notes }) => ({
      notes, peaks: peaks.map(({ start_min, end_min, retention_min, area, warnings, baseline, baseline_curve, height }) => ({ start_min, end_min, retention_min, area, warnings, baseline, baseline_curve, height })),
      amounts: amounts.map(({ compound, peak, amount, note, flags }) => ({ compound, peak, amount, note, flags })),
    })), n, s.start_min, s.start_min + s.step_min * (s.values.length - 1), fits(curves), fits(S.out.curves), verdict(out), verdict());
    const [h0, h1] = [heightFor(s, x0, x1, was[n]), heightFor(s, x0, x1, is[n])], view = { x0, x1, y0: Math.min(h0.y0, h1.y0), y1: Math.max(h0.y1, h1.y1) };
    const curve = (x) => ({ curve: x, colour: colourAt(c), names: curveNames(x), unknowns: [] });
    Object.assign(picture, c >= 0 ? { kind: 'curve', of: S.out.curves[c].compound, before: curve(curves[c]), after: curve(S.out.curves[c]) } : { kind: 'run', of: nameOf(r), before: { ...picture.before, view }, after: lone(r, view) });
    return { said, rows, other, picture, was: verdict(out), is: verdict(), fresh };
  } finally {
    // The trial only replaced the result. The next askRuns sees the original object again.
    restore(text); S.turn++; Object.assign(S, { at, peak, last, out });
  }
}

export function agentPropose({ state, reason, changes }, who, inside = false) {
  const text = JSON.stringify(changes), list = A.list.map(({ state, text, status }) => ({ state, text, status }));
  const [id, status, why, message, next, keep] = agentAsk('agentPropose', reason, !!(S.draft || document.activeElement?.matches?.('.main input')), state, S.runs.length ? agentState() : null, list, text, A.count, who.name);
  const found = agentTry(changes), p = { id, status, note: '', who, inside, reason: why.slice(0, 300), changes: JSON.parse(text), text, state, found };
  A.count++; A.list.push(p); if (A.list.length > keep) A.list.shift();
  agentCard(); say(message);
  return { proposal: id, status, ...agentFound(found), next };
}
export const agentFound = (found) => agentAsk('agentFound', found.rows.slice(0, 40), found.rows.length, found.other, found.was, found.is, found.fresh.slice(0, 20), found.fresh.length);

function agentProposal({ proposal, withdraw }) {
  const p = A.list[agentAsk('agentFind', agentList(), ...proposal === undefined ? [] : [proposal])];
  agentCheck();
  if (agentAsk('agentWithdraw', withdraw, p.status)) settle(p, 'withdrawn');
  return { proposal: p.id, status: p.status, note: p.note || undefined, state: S.runs.length ? agentState() : undefined, verdict: S.runs.length ? verdict() : undefined };
}

/** What became of the suggestions made from inside the page. */
export const insideSuggestions = () => agentAsk('insideSuggestions', A.list.map(({ id, status, note, reason, inside, found }) => ({ id, status, note, reason, inside, said: found.said })));

const ANSWERS = { status: agentStatus, show: agentShow, look: agentLook, propose: agentPropose, proposal: agentProposal };

const agentMark = (p) => ({ agent: { ...p.who, name_is: 'claimed' }, suggestion: p.id, reason: p.reason, changes: p.changes, ...(p.note && { note: p.note }) });
function settle(p, status, note = p.note) {
  Object.assign(p, { status, note });
  if (S.runs.length && status !== 'stale') log(...agentAsk('agentAudit', status, p.who.name, p.found.said), agentMark(p));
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
  for (const id of agentAsk('agentStale', open.map(({id, state, status}) => ({id, state, status})), state)) settle(open.find(p => p.id === id), 'stale');
}

function agentAccept(p, note) {
  p.note = note;
  agentCheck(); if (p.status !== 'waiting') { toast(agentAsk('agentChanged')); return; }
  const [label, detail, before, after, message] = agentAsk('agentAudit', 'accepted', p.who.name, p.found.said, p.reason, p.found.rows.slice(0, 50));
  // Settled first, since the change itself makes every other suggestion out of date.
  p.status = 'accepted';
  if (!change(label, detail, () => agentApply(p.changes), { ...agentMark(p), before, after })) p.status = 'refused';
  p.found.picture = null; agentCard(); if (p.inside) A.told?.();
  if (p.status === 'accepted') toast(message);
}

function agentCard() {
  const old = $('#suggested'), open = A.list.filter((p) => p.status === 'waiting'), [p] = open, look = `${open.length} ${document.documentElement.dataset.theme}`;
  if (!p) { old?.remove(); return; }
  if (old?.dataset.of === p.id && old.dataset.look === look) return;
  const { rows, other, said, was, is, fresh, picture } = p.found, typed = old?.dataset.of === p.id ? hideKeys(old.querySelector('input').value) : '';
  const data = { id: p.id, inside: p.inside, name: p.who.name, reason: p.reason, rows: rows.slice(0, 6), count: rows.length, other, said, was, is, fresh, of: picture.of, kind: picture.kind };
  const card = grow(agentAsk('agentCard', data, open.length, look, typed, unit()));
  const actions = [t => agentAccept(p, t), t => settle(p, 'refused', t), agentsOut];
  card.querySelectorAll('button').forEach((b, i) => { b.onclick = e => { if (e.isTrusted) actions[i](hideKeys(card.querySelector('input').value.trim())); }; });
  old?.remove(); document.body.append(card);
  card.querySelectorAll('canvas').forEach((canvas, i) => { const { ctx, w, h } = fitCanvas(canvas), o = i ? picture.after : picture.before; if (picture.kind === 'curve') drawCurve(ctx, w, h, o); else drawRun(ctx, w, h, o); });
}

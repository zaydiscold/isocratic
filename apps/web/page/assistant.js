// Ask: an optional assistant in a panel beside the results. It is off until the person sets it up,
// and until then nothing is asked of any network. It answers from the engine's own numbers, through
// a few tools that can read, show and suggest. None of them can change, save or send anything, and
// only a person's own click accepts a suggestion. What a model writes lands in text nodes only: no
// links to outside, no pictures, no HTML. How it is built and tested: docs/assistant.md.
import { call, ready } from './engine.js';
import { readNumber } from './names.js';
import { $, button, el, morph, overlay, say, toast } from './view.js';
import { S, asked, countsIn, methodIn, nameOf, native, now, result, unit } from './work.js';
import { agentFound, agentHold, agentPlace, agentPropose, agentReturn, agentState, agentStatus, agentTry, insideSuggestions, needRuns, onSettled } from './agent.js';
import { render } from './app.js';
import { FORMATS, Fault, HELPERS, aboutModel, askModel, hasKey, hideKeys, holdKey, keyFor, listModels, localAddress, roomOf, withoutKeys } from './wire.js';

/** What one question may take at most: rounds of tools, tools in one round, minutes, and letters in a question or in what a tool answers. */
const LIMITS = { rounds: 12, atOnce: 8, minutes: 10, minutesLocal: 40, question: 4000, result: 24_000 };
const CHOICE = 'isocratic-ask', CLOUD = ['anthropic', 'openai', 'openrouter'], NEAR_HOME = ['ollama', 'lmstudio', 'llamacpp'];
// The conversation. It is kept in this closure, never in a project, the audit trail or storage, and ends with the window.
const H = { open: false, on: false, from: 'ollama', at: {}, model: '', away: false, unfit: '', models: null, finding: null, trouble: null, needsKey: false, narrow: '', kept: {}, keep: false, turns: [], history: [], sent: [], earlier: 0, known: new Set(), used: { read: 0, wrote: 0 }, running: null, seen: null, last: null, told: new Set(), room: null, back: null };
const smallScreen = () => matchMedia('(max-width: 720px)').matches;
const homeOf = (id = H.from) => (HELPERS[id].local ? H.at[id] ?? `http://localhost:${HELPERS[id].port}` : HELPERS[id].base);
const farAway = () => !HELPERS[H.from].local || H.away;
/** Who gets the questions, in a word or two. */
const goesTo = () => (H.away ? 'ollama.com' : HELPERS[H.from].local ? 'this computer' : HELPERS[H.from].name);
const macKeys = !!native && /Mac/.test(navigator.userAgent);

// Only what is no secret is remembered: who answered last, which model, and the address on this computer.
function recallChoice() {
  try {
    const c = JSON.parse(localStorage.getItem(CHOICE)) ?? {};
    if (Object.hasOwn(HELPERS, c.from)) H.from = c.from;
    if (typeof c.model === 'string') H.model = c.model.slice(0, 200); H.away = c.away === true;
    for (const id of NEAR_HOME) if (localAddress(c.at?.[id])) H.at[id] = localAddress(c.at[id]);
    for (const id of CLOUD) if (c.kept?.[id] === true) H.kept[id] = true;
  } catch { /* Nothing was remembered, or something else wrote there. */ }
}
const rememberChoice = () => localStorage.setItem(CHOICE, JSON.stringify({ from: H.from, model: H.model, away: H.away, at: H.at, kept: H.kept }));

// What the model can look at ----------------------------------------------

const runAt = (n) => { const r = S.runs[n - 1]; if (!r) throw new Error(`there is no run ${n}. ${S.runs.length} are open`); return r; };
/** A compound as the method spells it. */
const spelled = name => agentAsk('askSpelled', String(name));
const engineBatch = (more) => ({ method: S.method, runs: S.runs.map(asked), peak_width_min: S.out.peak_width_min, widening: S.out.widening, ...more });
// Everything a model can do here. Each tool answers with the engine's numbers. None changes a result.
let askGuide;
const askTools = [
  { name: 'overview', do: ({from_run = 1}) => agentAsk('askOverview', from_run, agentStatus(), methodIn(), S.runs.map(r => r.edits.length)) },
  { name: 'read_run', do: ({run}) => {
    const r = runAt(run), s = r.signal;
    return agentAsk('askReadRun', run, r.amount, r.dilution, s.name, s.units, countsIn(r), s.start_min, s.step_min, s.values.length, r.run.notes, r.edits, r.skip);
  } },
  { name: 'read_curve', do: ({compound}) => agentAsk('askCurve', compound) },
  { name: 'read_checks', do: ({run}) => agentAsk('askChecks', run) },
  { name: 'explain', do: ({run,compound,peak}) => {
    const k = agentAsk('askPeak', run, compound, peak);
    const v = call('explain', engineBatch({run: runAt(run).id, peak:k}));
    return agentAsk('askExplanation', run, k, v);
  } },
  { name: 'compare_runs', do: () => {
      agentAsk('askCompareReady');
      const chosen = S.runs.filter((r) => r.reference === true), o = call('together', { method: { integration: S.method.integration }, runs: S.runs.map((r) => ({ id: r.id, signal: r.trace, role: r.role, sample: nameOf(r), edits: r.edits })), ...(chosen.length && { reference: chosen.map((r) => r.id) }) });
      return agentAsk('askCompared', o);
    } },
  { name: 'read_trace', do: ({ run, from, to }) => {
      const r = runAt(run), s = r.signal;
      return agentAsk('assistantTrace', s.start_min, s.step_min, from, to, Array.from(s.values), run, countsIn(r), s.units, result(r).noise);
    } },
  { name: 'try_changes', do: ({ changes }) => { const f = agentTry(tidyChanges(changes)); return { this_would: f.said, ...agentFound(f), nothing_was_changed: true }; } },
  { name: 'propose', do: ({ changes, reason }, turn) => {
      agentAsk('askPropose', H.seen, H.seen && agentState());
      const { proposal, next, ...rest } = agentPropose({ state: H.seen, reason: withoutKeys(reason), changes: tidyChanges(changes) }, claimed(), true);
      turn.suggested.push(proposal);
      return agentAsk('askProposed', proposal, rest);
    } },
  { name: 'show', do: (args) => {
      const place = agentPlace({ ...args, ...(args.compound && { compound: spelled(args.compound) }), ...(args.page && { page: args.page.toLowerCase() }) });
      const reply = agentAsk('askShow', !!(smallScreen() || $('.veil') || S.draft || S.tool), performance.now() - handAt, place.text, place.missing);
      if (reply.shown) { H.back ??= agentHold(); place.turn(); }
      return reply;
    } },
];
/** Compounds in changes, spelled as the method has them. */
const tidyChanges = (list) => list.map((c) => (c && typeof c === 'object' ? { ...c, ...Object.fromEntries(['leave_out', 'bring_back', 'compound'].filter((k) => typeof c[k] === 'string').map((k) => [k, spelled(c[k])])) } : c));
/** Whom the audit trail names as the author of a suggestion. It is what the provider and the person's choice say, not proof. */
const claimed = () => ({ name: `${H.model} (${goesTo() === 'this computer' ? `${HELPERS[H.from].name} on this computer` : goesTo()})`, provider: H.away ? 'ollama.com' : HELPERS[H.from].name, model: H.model });

/** Holds a call to what the tool takes. A model that writes 9 as "9" is understood. */
// The native parser rejects malformed JSON before any change reaches the store.
export function heldTo(tool, args) {
  const fields = args && Object.fromEntries(Object.entries(args).map(([k, v]) => {
    if (tool.takes.properties[k]?.type === 'array' && typeof v === 'string') {
      try { const parsed = JSON.parse(v); if (Array.isArray(parsed)) return [k, parsed]; } catch {}
    }
    return [k, v];
  }));
  return agentAsk('heldTo', tool.name, tool.takes, fields);
}
// Marks that turn text around or hide in it could make a name read as something it is not.
const UNSEEN = /[\u0000-\u0008\u000b-\u001f\u007f-\u009f\u200b-\u200f\u202a-\u202e\u2060-\u2069\ufeff]/g;
/** What a tool says, made small: six digits, no hidden marks, no endless names. */
const small6 = v => agentAsk('askSmall', v);
// Check decoded names and values too, including JSON nested in a string argument.
function checkedCall(value) {
  if (typeof value === 'string' && hideKeys(value) !== value) throw new Fault('key', 'The answer repeated part of a key.');
  if (value && typeof value === 'object') for (const [k,v] of Object.entries(value)) { checkedCall(k); checkedCall(v); }
  return value;
}
function answerCall(c, turn, tooMany, last) {
  let out, failed = false;
  try {
    if (c.name === 'propose' && typeof c.args?.reason === 'string') c = { ...c, args: { ...c.args, reason: hideKeys(c.args.reason) } };
    checkedCall(c);
    const tool = askTools.find((t) => t.name === c.name); if (!tool) throw new Error(`there is no tool ${String(c.name).slice(0, 60)}. There are: ${askTools.map((t) => t.name).join(', ')}`);
    if (tooMany) throw new Error(`only ${LIMITS.atOnce} tools can be used at once`);
    const args = checkedCall(heldTo(tool, c.args)); needRuns();
    out = small6(tool.do(args, turn)); if (tool.name !== 'show') H.seen = agentState();
    const said = agentAsk('askSaid', tool.name, args, S.runs.indexOf(now()) + 1); if (!turn.looked.includes(said)) turn.looked.push(said);
  } catch (e) { out = { error: hideKeys(e?.message ?? e).slice(0, 600) }; failed = true; }
  if (JSON.stringify(out).length > LIMITS.result) { out = { error: 'that is too much to answer at once. Ask for one run or one compound' }; failed = true; }
  learnNumbers(out);
  return { id: c.id, text: JSON.stringify(last ? { ...out, now: 'This was the last look for this question. Answer with what you have' } : out), failed };
}

// What the model is told. It never changes during a conversation, since the providers refuse one whose start was altered.


/** What the app itself says with every question: where the person is and what changed. No names, so nothing in it comes from a file. */
function aboutNow() {
  const state = S.runs.length ? agentState() : '', runs = S.runs.map((r) => r.id).join();
  const text = agentAsk('askNow', S.tab, S.runs.indexOf(now()) + 1, S.peak == null ? null : S.peak + 1, state, runs, H.last?.state, H.last?.runs, insideSuggestions().filter(p => !H.told.has(p.id)));
  return { text, state, runs };
}

// A question and its answer -----------------------------------------------

let handAt = -1e9;
/** The last time the person did something outside this panel. They are not pulled away while they work. */
const watchHands = () => { for (const type of ['pointerdown', 'keydown', 'wheel']) addEventListener(type, (e) => { if (e.isTrusted && !e.target?.closest?.('#ask')) handAt = performance.now(); }, { capture: true, passive: true }); };

const ANOTHER_WAY = /^\s*(<tool_call>|<\|?python_tag|<function=|(```(json)?\s*)?\{\s*"(name|function|tool)"\s*:)/;
async function askQuestion(question) {
  const h = HELPERS[H.from], format = FORMATS[h.format], stop = new AbortController(), mark = H.history.length, about = aboutNow(), minutes = h.local ? LIMITS.minutesLocal : LIMITS.minutes;
  const turn = { question, text: '', thinking: false, state: 'running', looked: [], suggested: [], places: new Map(), fault: null };
  let late = false, done = ''; const timer = setTimeout(() => { late = true; stop.abort(); }, minutes * 60_000);
  H.turns.push(turn); H.running = { turn, stop }; learnNumbers(question); drawAsk(true); render();
  try {
    H.history.push(...format.question([about.text, question]));
    for (let round = 1; ; round++) {
      const a = await askModel({ id: H.from, base: homeOf(), model: H.model, system: askGuide[0], tools: askGuide[1], history: H.history, signal: stop.signal, sent: noteSent, tell: (text, thinking) => { turn.text = done + text; turn.thinking = thinking; drawSoon(); } });
      H.used.read += a.used.read; H.used.wrote += a.used.wrote; H.lastRead = a.used.read;
      if (a.text.trim()) done += `${a.text.trim()}\n\n`; turn.text = done;
      const fault = agentAsk('askStop', a.stop, ANOTHER_WAY.test(cleanAnswer(a.text)), !!cleanAnswer(done), round, LIMITS.rounds);
      if (fault) throw new Fault(...fault);
      if (a.stop === 'end') { H.history.push(...a.keep); break; }
      const results = a.calls.map((c, i) => answerCall(c, turn, i >= LIMITS.atOnce, round === LIMITS.rounds));
      H.history.push(...a.keep, ...format.results(results));
      turn.thinking = true; drawAsk(); await new Promise((go) => setTimeout(go));
      if (stop.signal.aborted) throw new Fault('stopped', 'Stopped.');
    }
    H.last = about; for (const p of insideSuggestions()) if (p.status !== 'waiting') H.told.add(p.id);
    turn.state = 'done'; turn.blind = !turn.looked.length;
  } catch (e) {
    const fault = e instanceof Fault ? e : new Fault('other', `Something went wrong in the page: ${withoutKeys(e?.message ?? e).slice(0, 200)}`);
    // What stays in the conversation must be whole, so the broken round is taken out and only the words are kept.
    H.history.length = mark; const words = cleanAnswer(turn.text);
    if (words && fault.kind !== 'declined') H.history.push(...format.question([question]), ...format.said(`${words}\n(This answer was broken off.)`));
    turn.fault = late ? new Fault('cut', `This took longer than ${minutes} minutes and was stopped.`) : fault; turn.state = 'broken';
  }
  clearTimeout(timer); H.running = null;
  if (h.local && !H.away) H.room = await roomOf(H.from, homeOf(), H.model);
  drawAsk(); render(); if (!turn.fault) say('The answer is ready');
}

// Keeps a readable record of every request. It is made from the exact text that leaves, so it cannot say less than was sent.
let lastPieces = [];
function noteSent(body) {
  const b = JSON.parse(body), list = [...(b.messages ?? b.input ?? [])], start = b.system ?? b.instructions, pieces = [...(start ? [{ what: 'Instructions', text: start }] : []), { what: 'The tools and what they do', text: b.tools.map((t) => { const f = t.function ?? t; return `${f.name}: ${f.description}`; }).join('\n\n') }, ...list.map(pieceOf)].map((p) => ({ ...p, key: `${p.what} ${p.text}` }));
  let same = 0; while (same < pieces.length && lastPieces[same] === pieces[same].key) same++;
  lastPieces = pieces.map((p) => p.key);
  H.sent.push({ when: new Date(), to: new URL(homeOf()).host, model: b.model, letters: body.length, fresh: same < 3, pieces: pieces.slice(same).map(({ what, text }) => ({ what, text: hideKeys(text) })) }); if (H.sent.length > 200) { H.sent.shift(); H.earlier++; }
  H.exact = hideKeys(body);
}
function pieceOf(m) {
  const parts = Array.isArray(m.content) ? m.content : [m.content ?? m.output ?? ''], text = parts.map((p) => (typeof p === 'string' ? p : p.text ?? p.content ?? JSON.stringify(p, null, 1))).filter(Boolean).join('\n\n');
  const what = m.role === 'system' ? 'Instructions' : m.role === 'tool' || m.type === 'function_call_output' || parts[0]?.type === 'tool_result' ? 'What a tool answered' : m.role === 'user' ? 'Your question, with a line about where you are' : 'What the model said before, sent back to it';
  return { what, text: m.tool_calls ? `${text}\n${m.tool_calls.map((c) => `${c.function.name} ${c.function.arguments}`).join('\n')}`.trim() : m.type === 'function_call' ? `${m.name} ${m.arguments}` : text || JSON.stringify(m, null, 1) };
}

// Numbers in an answer -----------------------------------------------------

const NUMBER = /(?<![\w.,^])\d(?:[\d,.]*\d)?(?:e[-+]?\d+)?/gi;
/** Every number a tool gave or the person typed. */
function learnNumbers(v) {
  if (H.known.size > 60_000) return;
  if (typeof v === 'number') H.known.add(Math.abs(v)); else if (typeof v === 'string') { for (const [t] of v.matchAll(NUMBER)) { const n = readNumber(t); if (n != null) H.known.add(Math.abs(n)); } } else if (v && typeof v === 'object') for (const x of Object.values(v)) learnNumbers(x);
}
/** True when this number, rounded as it is written, is one of them. Small whole numbers only count things, so they pass. */
export const isKnown = (text, known = H.known) => agentAsk('isKnown', text, [...known]);

// Showing an answer --------------------------------------------------------

const cleanAnswer = (text) => hideKeys(text).replace(/<think>[\s\S]*?(<\/think>|$)/g, '').replace(UNSEEN, '').trim();
const PIECE = /(`[^`\n]+`)|(\*\*[^\n]+?\*\*)|((?<![\w*])\*[^\s*][^*\n]*\*(?![\w*]))|(\[[^\][\n]*\brun\s+\d+[^\][\n]{0,140}\])/gi;
/** Bold, slanted, code and marks. Everything else is text, whatever it looks like. */
function inLine(text, turn) {
  const out = []; let from = 0;
  const loose = (t) => { let at = 0; if (turn.state !== 'running') for (const m of t.matchAll(NUMBER)) { const n = m[0]; if (isKnown(n)) continue; turn.strange = true; out.push(t.slice(at, m.index), ['number', n]); at = m.index + n.length; } out.push(t.slice(at)); };
  for (const m of text.matchAll(PIECE)) {
    loose(text.slice(from, m.index)); from = m.index + m[0].length;
    if (m[1]) out.push(['code', m[0].slice(1, -1)]); else if (m[2]) out.push(['bold', inLine(m[0].slice(2, -2), turn)]); else if (m[3]) out.push(['em', inLine(m[0].slice(1, -1), turn)]);
    // A model may put two places in one pair of brackets.
    else out.push(...m[0].slice(1, -1).split(/[,;\s]*(?:\band\s+)?(?=\brun\s+\d)/i).filter((t) => t.trim()).map((t) => (/^run\s/i.test(t) ? markOfPlace(t.trim(), turn) : t)));
  }
  loose(text.slice(from));
  return out;
}
/** A mark such as "run 9 Caffeine" becomes a button, once it is sure that there is such a place. */
function markOfPlace(text, turn) {
  if (!turn.places.has(text)) turn.places.set(text, findPlace(text));
  const p = turn.places.get(text);
  return ['place', text, p];
}
function findPlace(text) {
  const m = text.match(/^run\s+(\d+)\s*[,:;]?\s*(?:peak\s+(\d+)|(.*))$/i), r = m && S.runs[m[1] - 1]; if (!r) return null;
  return agentAsk('askPlace', m[1], m[2], m[3]?.trim().toLowerCase(), countsIn(r), unit());
}
/** Goes to a place of an answer. It is held by run and time, so it still fits after runs were sorted or peaks were edited. */
function goThere(p) {
  const target = agentAsk('askGo', p);
  if (typeof target === 'string') { toast(target); return; }
  if (smallScreen()) shutAsk();
  agentPlace(target).turn();
}

/** Turns the few marks of plain writing into elements: paragraphs, lists, tables and code. */
function written(text, turn) {
  const lines = cleanAnswer(text).split('\n'), out = [], LIST = /^(\s*)([-*•]|\d+[.)])\s+/, cells = (l) => l.trim().replace(/^\||\|$/g, '').split('|').map((c) => c.trim()), rule = (l) => /-/.test(l ?? '') && /^[\s|:-]+$/.test(l) && /\|/.test(l);
  for (let i = 0; i < lines.length;) {
    const l = lines[i];
    if (!l.trim() || /^\s*([-*_])(\s*\1){2,}\s*$/.test(l)) i++;
    else if (/^\s*```/.test(l)) { const body = []; for (i++; i < lines.length && !/^\s*```/.test(lines[i]); i++) body.push(lines[i]); i++; out.push(['code', body.join('\n')]); } else if (/\|/.test(l) && rule(lines[i + 1])) {
      const head = cells(l), rows = []; for (i += 2; i < lines.length && /\|/.test(lines[i]); i++) rows.push(cells(lines[i]));
      const right = head.map((_, k) => rows.length > 0 && rows.every((r) => !r[k] || /^[\s*−+-]*[\d.,]+\s*%?[\s*]*$/.test(r[k])));
      out.push(['table', head.map(h => h.replace(/\*\*/g, '')), right, rows.slice(0,200).map(r => head.map((_,k) => inLine(r[k] ?? '', turn)))]);
    } else if (LIST.test(l)) {
      const ordered = /\d/.test(l.match(LIST)[2]), first = parseInt(l.trim(), 10), items = [];
      for (; i < lines.length && lines[i].trim(); i++) { const m = lines[i].match(LIST); if (m) items.push({ text: lines[i].slice(m[0].length), deep: m[1].length > 1 }); else items.at(-1).text += ` ${lines[i].trim()}`; }
      out.push(['list', ordered, ordered ? first : null, items.map(x => [x.deep, inLine(x.text, turn)])]);
    } else if (/^\s*#{1,6}\s/.test(l)) { out.push(['heading', inLine(l.replace(/^\s*#+\s*/, ''), turn)]); i++; } else {
      const part = []; for (; i < lines.length && lines[i].trim() && !/^\s*(```|#{1,6}\s)/.test(lines[i]) && !(part.length && LIST.test(lines[i])) && !rule(lines[i + 1]); i++) part.push(lines[i].trim().replace(/^>\s?/, ''));
      if (!part.length) part.push(lines[i++].trim());
      out.push(['paragraph', inLine(part.join(' '), turn)]);
    }
  }
  return askElement(agentAsk('askWritten', out), { place: (_, text) => goThere(turn.places.get(text)) });
}

function turnPart(turn) {
  turn.strange = false;
  const body = written(turn.text, turn), { state, question, looked, suggested, thinking, blind, strange, fault } = turn;
  const tree = agentAsk('assistantTurn', { state, question, looked, suggested, thinking, blind, strange, body: body.length, kind: fault?.kind, message: fault?.message, again: turn === H.turns.at(-1) && !H.running }, insideSuggestions());
  const article = askElement(tree, { new: newTalk, setup: setUpAgain, again: () => { H.turns.pop(); askQuestion(question); } });
  article.querySelector('.answer').append(...body);
  return article;
}

// The panel ------------------------------------------------------------------

let askDue = 0;
const drawSoon = () => { askDue ||= setTimeout(() => { askDue = 0; drawAsk(); }, 50); };
function drawAsk(down = false) {
  const old = $('#ask'); if (!H.open) { old?.remove(); return; }
  const list = old?.querySelector('.talk'), low = down || !list || list.scrollHeight - list.scrollTop - list.clientHeight < 60, next = askPanel();
  if (old) morph(old, next); else document.body.append(next);
  const box = $('#ask .talk'); if (box && low) box.scrollTop = box.scrollHeight;
}
/** The button in the header. */
// The first paint precedes the engine and cannot ask for the tools.
const toggleAsk = () => H.open ? shutAsk() : openAsk();
export const askButton = () => askGuide ? askElement(agentAsk('askButton', H.open, !!H.running), {toggle:toggleAsk}) : button('Ask', openAsk, { id:'ask-button', 'aria-expanded':'false', title:'Ask a question about these results' });
export const staysHere = () => H.on ? agentAsk('staysHere', farAway(), goesTo()) : 'Files stay on this computer';
export async function openAsk() {
  if (H.open) { $('#ask textarea, #ask button.btn')?.focus(); return; }
  try { await ready; await loadExtra(); } catch (e) { toast(e.message); return; }
  if (H.open) return;
  if (!askGuide) {
    askGuide = agentAsk('assistantGuide');
    for (const t of askTools) t.takes = askGuide[1].find(x => x.name === t.name).takes;
  }
  H.open = true; drawAsk(true); render(); $(H.on ? '#ask textarea' : '#ask input:checked')?.focus();
  if (!H.on) await keyFromKeychain();
}
function shutAsk() { H.open = false; const inside = $('#ask')?.contains(document.activeElement); drawAsk(); render(); if (inside) $('#ask-button')?.focus(); }
function newTalk() {
  H.running?.stop.abort();
  Object.assign(H, { turns: [], history: [], known: new Set(), used: { read: 0, wrote: 0 }, seen: null, last: null, room: null, back: null }); for (const p of insideSuggestions()) H.told.add(p.id);
  drawAsk(true); $('#ask textarea')?.focus();
}
// Another helper must not be handed what was said to this one, so a new choice begins a new conversation.
function setUpAgain() { newTalk(); H.on = false; H.trouble = null; drawAsk(); render(); $('#ask input:checked')?.focus(); keyFromKeychain(); }

// Like grow, with access to the keyboard event, the local input and the live request.
function askElement(tree, actions) {
  if (!Array.isArray(tree)) return tree;
  if (tree[0] === 'turns') return H.turns.map(turnPart);
  if (tree[0] === 'piece') return H.sent[tree[1]].pieces[tree[2]].text;
  if (tree[0] === 'originHelp') return originHelp();
  const [tag, props, ...children] = tree, kids = children.map(child => askElement(child, actions));
  if (!tag) return kids;
  for (const [key, value] of Object.entries(props)) if (key.startsWith('on')) {
    const [name, ...args] = Array.isArray(value) ? value : [value];
    props[key] = event => actions[name](event, ...args);
  }
  return el(tag, props, kids);
}
function askPanel() {
  const panel = askElement(agentAsk('assistantPanel', H.on, H.model, goesTo(), H.turns.length), {
    escape: e => { if (e.key === 'Escape') { e.preventDefault(); shutAsk(); } if (!(e.metaKey || e.ctrlKey)) e.stopPropagation(); },
    new: newTalk, setup: setUpAgain, close: shutAsk,
  });
  panel.append(...[H.on ? talkPart() : setUpPart()].flat(9).filter(x => x != null && x !== false && x !== ''));
  return panel;
}
function talkPart() {
  const tree = agentAsk('assistantTalk', H.turns.length, H.room, H.lastRead, HELPERS[H.from].name, !!H.back, !!H.running, farAway(), goesTo(), H.used.read, H.used.wrote, H.sent.length, LIMITS.question);
  return askElement(tree, {
    starter: (_, q) => sendQuestion(q), back: () => { const was = H.back; H.back = null; agentReturn(was); drawAsk(); },
    stay: () => { H.back = null; drawAsk(); }, stop: () => H.running?.stop.abort(), sent: sentPage,
    send: () => { const t = $('#ask textarea'); sendQuestion(t.value, t); },
    enter: e => { if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); sendQuestion(e.target.value, e.target); } },
  });
}
function sendQuestion(text, box) {
  const q = String(text).trim(); if (!q || H.running) return;
  if (!S.runs.length) { toast('Open files first, then ask about them'); return; }
  if (box) box.value = '';
  askQuestion(q.slice(0, LIMITS.question)); $('#ask textarea')?.focus();
}
// Setting up -------------------------------------------------------------------

function chooseHelper(id) { H.finding?.abort(); if (id !== H.from) Object.assign(H, { from: id, model: '', models: null, trouble: null, away: false, unfit: '', needsKey: false, narrow: '', keep: !!H.kept[id] }); drawAsk(); keyFromKeychain(); }
function setUpPart() {
  const { from, model, away, needsKey, narrow, models, unfit, keep } = H;
  const state = { from, model, away, needsKey, narrow, models, unfit, keep, home: homeOf(), has: hasKey(from), kept: !!H.kept[from], mac: macKeys, finding: !!H.finding, trouble: H.trouble?.message };
  const tree = agentAsk('assistantSetup', state, HELPERS, H.trouble?.kind === 'origin' ? ['originHelp', {}] : null);
  return askElement(tree, {
    choose: (_, id) => chooseHelper(id), program: (_, id) => { if (id !== H.from) chooseHelper(id); },
    find: enterFinds, list: findModels, resume: goOn, start: startAsk, select: e => chooseModel(e.target.value),
    search: e => { H.narrow = e.target.value; drawAsk(); }, forget: forgetKey, remember: e => { H.keep = e.target.checked; },
  });
}
const enterFinds = (e) => { if (e.key === 'Enter') { e.preventDefault(); findModels(); } };
async function findModels() {
  if (H.finding) return;
  const id = H.from, h = HELPERS[id], box = $('#ask-key'), typed = box?.value ?? '', at = $('#ask-at')?.value, had = H.model, finding = new AbortController();
  if (box) box.value = ''; H.trouble = null; H.models = null;
  try {
    if (typed) holdKey(id, typed);
    if (h.local) { const ok = localAddress(at); if (!ok) throw new Fault('address', `Only an address on this computer works here, such as http://localhost:${h.port}.`); H.at[id] = ok; } else if (!hasKey(id)) throw new Fault('key', 'Enter your key first.');
    H.finding = finding; drawAsk();
    const list = await listModels(id, homeOf(id), finding.signal); if (H.from !== id) return;
    if (!list.length) throw new Fault('none', h.local ? `${h.name} runs, but it has no model yet. Get one there first.` : `${h.name} lists no model for this key.`);
    H.models = list; H.finding = null;
    if (typed && H.keep && macKeys && !h.local) await native.core.invoke('remember_key', { from: id, key: keyFor(id) }).then(() => { H.kept[id] = true; }, (e) => { H.trouble = new Fault('keychain', `The Keychain did not take the key: ${withoutKeys(e?.message ?? e)}. It is kept in memory for now.`); });
    await chooseModel(list.some((m) => m.id === had) ? had : list.length === 1 ? list[0].id : '');
  } catch (e) {
    if (H.from !== id) return;
    H.trouble = e instanceof Fault ? e : new Fault('other', `The models could not be listed: ${withoutKeys(e?.message ?? e)}`);
    if (H.trouble.kind === 'key') { if (h.local) H.needsKey = true; else if (typed || hasKey(id)) holdKey(id, ''); }
  } finally { if (H.finding === finding) H.finding = null; drawAsk(); }
}
async function chooseModel(id) {
  const m = H.models?.find((x) => x.id === id), from = H.from;
  Object.assign(H, { model: id, away: !!m?.away, unfit: '' }); drawAsk();
  if (!m || !HELPERS[from].local) return;
  const d = await aboutModel(from, homeOf(), id); if (!d || H.model !== id || H.from !== from) return;
  H.away ||= d.away; if (d.tools === false) H.unfit = 'This model cannot use tools, so it could not see your results. Choose another one.'; drawAsk();
}
/** Checks that the model of last time is still there and still where it was, then starts. If not, the set-up says what changed. */
async function goOn() { const { from, model, away } = H; await findModels(); if (H.from === from && H.models && H.model === model && H.away === away && !H.trouble) startAsk(); }
function startAsk() { if (!H.models?.some((m) => m.id === H.model)) return; if (H.unfit) { $('#ask select')?.focus(); return; } rememberChoice(); H.on = true; newTalk(); render(); }

/** What to do when a server on this computer refuses this page. It must be told which pages it may answer. */
function originHelp() {
  return askElement(agentAsk('askOrigin', H.from, location.origin, /Windows/.test(navigator.userAgent)), {
    copy: (_, text) => navigator.clipboard.writeText(text).then(() => toast('Copied'), () => toast('Select the text to copy it')),
  });
}

// The Keychain of the Mac app. It is only opened when the person opens Ask and had asked for it before.
async function keyFromKeychain() {
  const id = H.from; if (!macKeys || !H.kept[id] || hasKey(id)) return;
  const key = await native.core.invoke('remembered_key', { from: id }).catch(() => null);
  if (key) holdKey(id, key); else delete H.kept[id];
  drawAsk();
}
async function forgetKey() {
  const id = H.from; holdKey(id, '');
  if (H.kept[id]) { delete H.kept[id]; H.keep = false; rememberChoice(); await native?.core.invoke('forget_key', { from: id }).catch((e) => toast(`The Keychain still has it: ${withoutKeys(e?.message ?? e)}`)); }
  H.models = null; H.trouble = null; drawAsk(); $('#ask-key')?.focus();
}

// What was sent -----------------------------------------------------------------

function sentPage() {
  if ($('.veil')) return;
  const exact = H.exact;
  const rows = H.sent.map(({when, to, model, letters, fresh, pieces}) => ({
    time: when.toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit', second: '2-digit' }),
    to, model, letters, fresh, labels: pieces.map(p => p.what),
  }));
  const box = askElement(agentAsk('askSent', rows, H.earlier), {
    copy: () => navigator.clipboard.writeText(JSON.stringify(JSON.parse(exact), null, 2)).then(() => toast('Copied, exactly as it was sent'), () => toast('The browser did not allow copying')),
    close: () => close(),
  });
  const close = overlay(box);
}

recallChoice(); watchHands();
onSettled(() => { if (H.open) drawAsk(); });

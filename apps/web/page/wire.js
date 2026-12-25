import { readFileSync as wireFile, existsSync as wireExists } from 'node:fs';
import { blood, bloodIn } from './blood.js?wire';

// The only place in Isocratic that talks to a network, and only once a person has set up Ask. It
// knows who can answer, what each of them expects to be sent, how an answer comes back in pieces,
// and what every failure means in plain words. It never touches the page, so it is tested by itself.
// The formats follow the official documentation. docs/assistant.md names each page that was read.

/** Everyone who can answer. The built page may connect to these addresses and to no other (scripts/pack.mjs). */
export const HELPERS = {
  ollama: { name: 'Ollama', port: 11434, format: 'chat', local: true },
  lmstudio: { name: 'LM Studio', port: 1234, format: 'chat', local: true },
  llamacpp: { name: 'llama.cpp', port: 8080, format: 'chat', local: true },
  anthropic: { name: 'Anthropic', base: 'https://api.anthropic.com/v1', format: 'messages', site: 'platform.claude.com' },
  openai: { name: 'OpenAI', base: 'https://api.openai.com/v1', format: 'responses', site: 'platform.openai.com' },
  openrouter: { name: 'OpenRouter', base: 'https://openrouter.ai/api/v1', format: 'chat', site: 'openrouter.ai' },
};
/** What one answer may cost at most: tokens written, characters shown, and minutes. A model on a slow computer gets longer. */
export const BOUNDS = { tokens: 8000, letters: 40_000, quiet: 3 * 60_000, quietLocal: 10 * 60_000 };

/** Something that went wrong, in words for the person. `kind` is for the page, to offer the right next step. */
export class Fault extends Error { constructor(kind, text) { super(text); this.kind = kind; } }

// Keys --------------------------------------------------------------------

// Keys live in this variable and nowhere else, one for each helper, until the window closes. They are
// never put in localStorage: every page under one github.io name shares that storage, so any other
// page of the same owner could read them. A key leaves only in a header, to the helper it belongs to.
const heldKeys = new Map();
export const holdKey = (id, text) => { const t = String(text ?? '').trim(); if (!t) { heldKeys.delete(id); return; } if (!/^[\x21-\x7e]{8,600}$/.test(t)) throw new Fault('key', 'That does not look like a key. A key is one long word without spaces.'); heldKeys.set(id, t); };
export const hasKey = (id) => heldKeys.has(id);
/** Only for the Keychain of the Mac app, which is asked to keep it. */
export const keyFor = (id) => heldKeys.get(id) ?? '';
// This many letters of a key in a row are a piece of it. Shorter ones stand in ordinary words too.
const KEY_PIECE = 8, KEY_GAP = /[\s\u0000-\u001f\u007f-\u009f\u200b-\u200f\u2028-\u202e\u2060-\u2069\ufeff]/;
/** Nothing on the page may show a key or a piece of one, not even when a provider or a model sends it back, on one line or over two. */
export function hideKeys(text) {
  const t = String(text ?? '');
  if (!heldKeys.size) return t;
  const pieces = new Set(), at = [];
  for (const k of heldKeys.values()) for (let i = 0; i + KEY_PIECE <= k.length; i++) pieces.add(k.slice(i, i + KEY_PIECE));
  // The text without its gaps, and where each of its letters stands.
  let bare = '', out = '', done = 0;
  for (let i = 0; i < t.length; i++) if (!KEY_GAP.test(t[i])) { at.push(i); bare += t[i]; }
  for (let i = 0; i + KEY_PIECE <= bare.length; i++) if (pieces.has(bare.slice(i, i + KEY_PIECE))) {
    let end = i + KEY_PIECE;
    while (end < bare.length && pieces.has(bare.slice(end + 1 - KEY_PIECE, end + 1))) end++;
    out += `${t.slice(done, at[i])}…`; done = at[end - 1] + 1; i = end - 1;
  }
  return out + t.slice(done);
}
/** The same for errors, which can repeat a key in part. Anything that looks like a piece of one goes too. */
export function withoutKeys(text) {
  return hideKeys(text).replace(/\b(sk|key|pk)-[\w*.-]{4,}/gi, '…').replace(/bearer\s+\S+/gi, '…').replace(/[\u0000-\u001f\u007f-\u009f\u200b-\u200f\u202a-\u202e\u2066-\u2069]+/g, ' ').trim();
}

/** An address on this computer, or nothing. No other address is ever taken. */
export function localAddress(text) {
  const m = String(text ?? '').trim().replace(/\/+$/, '').replace(/\/v1$/i, '').match(/^(?:http:\/\/)?(localhost|127\.0\.0\.1):(\d{1,5})$/i);
  return m && +m[2] > 0 && +m[2] < 65536 ? `http://${m[1].toLowerCase()}:${+m[2]}` : null;
}

function reach(id, base, path, { body, signal, plain } = {}) {
  const heads = body ? { 'content-type': 'application/json' } : {}, key = heldKeys.get(id);
  if (key && !plain) { if (id === 'anthropic') heads['x-api-key'] = key; else heads.authorization = `Bearer ${key}`; }
  // The second one is what Anthropic asks of a page that carries the person's own key.
  if (id === 'anthropic') Object.assign(heads, { 'anthropic-version': '2026-10-21', 'anthropic-dangerous-direct-browser-access': 'true' });
  // A redirect could carry the key to another place, so none is followed.
  return fetch(base + path, { method: body ? 'POST' : 'GET', headers: heads, body, signal, redirect: 'error', credentials: 'omit', referrerPolicy: 'no-referrer', cache: 'no-store' });
}

// What went wrong ---------------------------------------------------------

const readWords = (body) => { const e = body?.error ?? body; const t = typeof e === 'string' ? e : e?.message ?? body?.message ?? body?.detail; return typeof t === 'string' ? withoutKeys(t).slice(0, 220) : ''; };
// Standalone callers use a private instance, independent of any open page.
if (typeof wireFile === 'function') {
  const file = new URL('./isocratic.wasm', import.meta.url);
  const bytes = wireFile(wireExists(file) ? file : new URL('../../../target/bench/combined.wasm', import.meta.url));
  bloodIn(new WebAssembly.Instance(new WebAssembly.Module(bytes), {}).exports);
}
const wireAsk = typeof document === 'undefined' ? blood : agentAsk;
if (typeof document === 'undefined') blood('see', {runs: [], compounds: 0, method: null}, null);

export function faultOf(id, status, body, { model = '', wait = null } = {}) {
  const e = body?.error ?? {}, code = [e.code, e.type, e.details?.error_code, e.metadata?.error_type].filter(x => typeof x === 'string').join(' ');
  const [kind, text] = wireAsk('wireFault', HELPERS[id], status, readWords(body), hideKeys(code), hideKeys(model), wait);
  return new Fault(kind, hideKeys(text));
}
async function refusal(id, reply, model) {
  const text = (await reply.text().catch(() => '')).slice(0, 20_000), after = Number(reply.headers.get('retry-after'));
  let body; try { body = JSON.parse(text); } catch { body = { message: /^\s*</.test(text) ? '' : text }; }
  return faultOf(id, reply.status, body, { model, wait: Number.isFinite(after) && after > 0 && after < 86_400 ? after : null });
}

/** The browser only says "failed" when it cannot reach an address. This finds out why. */
export async function whyUnreachable(id, base) {
  const { name, local } = HELPERS[id];
  const explain = (why, address) => new Fault(...wireAsk('wireConnection', name, why, hideKeys(address)));
  if (!local) return navigator.onLine === false ? explain('offline') : explain('network', new URL(base).host);
  // Without asking to read the reply, a server that refuses this page still answers, and one that is not there does not.
  const there = await fetch(`${base}/v1/models`, { mode: 'no-cors', cache: 'no-store', credentials: 'omit' }).then(() => true, () => false);
  if (there) return explain('origin');
  for (const permission of ['loopback-network', 'local-network-access']) {
    const state = await navigator.permissions?.query?.({ name: permission }).then((p) => p.state, () => null);
    if (state === 'denied') return explain('denied');
  }
  // Safari stops every such request from a page of the web, and gives no reason to the page.
  if (globalThis.location?.protocol === 'https:' && /Safari/.test(navigator.userAgent) && !/Chrom|Edg|Android/.test(navigator.userAgent)) return explain('safari');
  return explain('silent', base);
}

// Which models there are --------------------------------------------------

// OpenAI lists everything it has, with no word on what each is for. These cannot hold a conversation, by their names.
const plainText = (v, most = 160) => (typeof v === 'string' ? withoutKeys(v).slice(0, most) : '');

/** Asks a helper what it has: [{ id, name, away }]. `away` marks a model that a local server runs on the internet. */
export async function listModels(id, base, signal) {
  const h = HELPERS[id], path = wireAsk('wirePath', id, h.local);
  let reply;
  try { reply = await reach(id, base, path, { signal }); } catch (e) { if (signal?.aborted) throw e; throw await whyUnreachable(id, base); }
  if (!reply.ok) throw await refusal(id, reply);
  const list = await reply.json().then((d) => d?.data, () => null);
  // Only the fields used for display cross the bridge, after removing any echoed key.
  const models = Array.isArray(list) ? list.filter(m => typeof m?.id === 'string' && m.id.length <= 200).slice(0, 2000).map(m => ({ id: hideKeys(m.id), name: plainText(m.display_name) || plainText(m.name) || plainText(m.id), made: Number(m.created) || 0 })) : null;
  const tags = h.local && models ? await reach(id, base, '/api/tags', { signal, plain: true }).then(r => r.ok ? r.json() : null).catch(() => null) : null;
  const result = wireAsk('wireModels', id, h, models, Array.isArray(tags?.models) ? tags.models.map(m => ({name: m?.name, model: m?.model, remote_host: !!m?.remote_host, remote_model: !!m?.remote_model})) : null);
  if (typeof result === 'string') throw new Fault('other', result);
  return result;
}

/** What Ollama says of one of its models: can it use tools, and does it run elsewhere. Nothing when the server is not Ollama. */
export async function aboutModel(id, base, model, signal) {
  const d = await reach(id, base, '/api/show', { body: JSON.stringify({ model }), signal, plain: true }).then((r) => (r.ok ? r.json() : null)).catch(() => null);
  return wireAsk('wireAbout', d);
}
/** How many tokens Ollama lets the loaded model hold. It drops the start of what does not fit and says nothing. */
export async function roomOf(id, base, model) {
  const d = await reach(id, base, '/api/ps', { plain: true }).then((r) => (r.ok ? r.json() : null)).catch(() => null);
  return wireAsk('wireRoom', d, model);
}

// Answers in pieces -------------------------------------------------------

/** The events of a streamed answer, one at a time, wherever the network happens to cut them. */
export async function* eventsOf(stream, alive = () => {}) {
  const reader = stream.getReader(), decoder = new TextDecoder();
  let text = '', all = 0;
  try {
    for (;;) {
      const { done, value } = await reader.read(); alive();
      all += value?.length ?? 0; if (all > 30e6) throw wireStopped('bytes');
      text += done ? decoder.decode() : decoder.decode(value, { stream: true });
      const parts = text.split(/\r\n\r\n|\n\n|\r\r/); text = done ? '' : parts.pop();
      for (const part of parts) {
        // A line that starts with a colon is only there to keep the connection open.
        const data = wireAsk('wireData', part.split(/\r\n|\n|\r/));
        if (data) yield data;
      }
      if (done) return;
    }
  } finally { reader.cancel().catch(() => {}); }
}
const wireStopped = (...args) => new Fault(...wireAsk('wireStopped', ...args));
const fromJson = (text) => { try { return JSON.parse(text); } catch { throw wireStopped('json'); } };
/** What a model wants to call a tool with. Damaged text is told to the model, not to the person. */
const readArguments = (text) => { try { const v = JSON.parse(text || '{}'); return v && typeof v === 'object' && !Array.isArray(v) ? v : null; } catch { return null; } };

async function wireRead(format, events, tell, fail) {
  let state = {}, text = '', length = 0;
  const items = new Map(), thought = [];
  for await (const data of events) {
    if (format === 'chat' && data.trim() === '[DONE]') { state.done = true; break; }
    const d = fromJson(data);
    // Standalone readers observe the native property error for a JSON null event.
    if (d === null) throw new TypeError(`Cannot read properties of null (reading '${format === 'chat' ? 'choices' : format === 'messages' ? 'index' : 'type'}')`);
    const [next, piece, notify, thinking, newline, slot, block] = wireAsk('wireEvent', format, d, state, items.get(Number(d?.index)), length, !!text);
    if (!next) throw fail(piece, notify);
    state = next;
    if (slot != null && Number.isInteger(+slot) && +slot >= 0 && +slot < 0xffffffff) {
      items.set(+slot, block); length = Math.max(length, +slot + 1);
    } else if (format === 'chat') for (const item of block) thought.push(item);
    text += piece;
    if (notify) { if (format === 'chat' || thinking) tell(text, thinking); else tell(text); }
    if (newline && !text.endsWith('\n')) text += '\n\n';
  }
  const ordered = format === 'chat' ? thought : [...items.keys()].sort((a,b) => a-b).map(i => items.get(i));
  const answer = wireAsk('wireFinish', format, state, ordered, text.length, format === 'chat' ? text.replace(/<think>[\s\S]*?(<\/think>|$)/g, '').trim() : null);
  if (!answer) throw wireStopped('early');
  const [stop, raw, used, keep] = answer;
  if (!stop) throw fail(raw, used);
  const calls = raw.map(([id, name, json, input, index], i) => {
    const args = index != null && !json ? input ?? {} : readArguments(json);
    if (index != null) { const b = keep[0].content[index]; delete b.json; b.input = args ?? {}; }
    if (format === 'chat' && (!json || !args)) keep[0].tool_calls[i].function.arguments = '{}';
    return { id, name, args };
  });
  return { text, calls, used, stop, keep };
}

// Every format answers the same four questions: what to send, how to add a question or the results of
// tools to the conversation, and how to read an answer. An answer is { text, calls, stop, used, keep }:
// `stop` is end, tools, cut or refused, and `keep` is what must be sent back unchanged the next time.
// The conversation only ever grows at its end. Anthropic and OpenAI refuse one whose past was altered.
const wireBuilder = format => ({
  body: ({model, system, tools, history}) => wireAsk('wireBuild', format, 'body', { model, system, tools: tools.map(({name, about, takes}) => ({name, about, takes})), history }),
  question: parts => wireAsk('wireBuild', format, 'question', parts),
  said: text => wireAsk('wireBuild', format, 'said', text),
  results: list => wireAsk('wireBuild', format, 'results', list),
});
export const FORMATS = {
  messages: { path: '/messages', ...wireBuilder('messages'), read: (...args) => wireRead('messages', ...args) },
  responses: { path: '/responses', ...wireBuilder('responses'), read: (...args) => wireRead('responses', ...args) },
  chat: { path: '/chat/completions', ...wireBuilder('chat'), read: (...args) => wireRead('chat', ...args) },
};

/** One request and its answer. `tell` gets the text so far, and whether the model is only thinking. `sent` gets the exact text that leaves. */
export async function askModel({ id, base, model, system, tools, history, signal, tell = () => {}, sent = () => {} }) {
  const h = HELPERS[id], format = FORMATS[h.format], body = JSON.stringify(format.body({ model, system, tools, history })), watch = new AbortController(), fail = (status, b) => faultOf(id, status, b, { model });
  let why = null, timer; const stop = (reason) => { why ??= reason; watch.abort(); }, stopped = () => stop('person');
  const alive = () => { clearTimeout(timer); timer = setTimeout(() => stop('quiet'), h.local ? BOUNDS.quietLocal : BOUNDS.quiet); };
  if (signal.aborted) stopped(); else signal.addEventListener('abort', stopped);
  alive(); let shown = '';
  try {
    sent(body);
    const reply = await reach(id, h.local ? `${base}/v1` : base, format.path, { body, signal: watch.signal });
    alive(); if (!reply.ok) throw await refusal(id, reply, model);
    // An error before the first word can come as plain JSON although a stream was asked for.
    const whole = /json/.test(reply.headers.get('content-type') ?? '') && reply.text().then((t) => [t]);
    return await format.read(whole ? await whole : eventsOf(reply.body, alive), (text, thinking) => {
      shown = text; if (text.length > BOUNDS.letters) { stop('large'); throw wireStopped('large'); }
      tell(text, !!thinking);
    }, fail);
  } catch (e) {
    if (why === 'person') throw wireStopped('person');
    if (why === 'quiet') throw wireStopped('quiet', h.name, h.local ? BOUNDS.quietLocal : BOUNDS.quiet);
    if (e instanceof Fault) throw e;
    throw shown ? wireStopped('early') : await whyUnreachable(id, base);
  } finally { clearTimeout(timer); signal.removeEventListener('abort', stopped); watch.abort(); }
}

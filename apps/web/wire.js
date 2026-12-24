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
const itSays = (words) => (words ? ` It says: “${words}”` : '');

/** Turns a refusal into words. `status` is the number of the reply, or of an error inside a stream. */
export function faultOf(id, status, body, { model = '', wait = null } = {}) {
  const { name, local } = HELPERS[id], e = body?.error ?? {}, words = readWords(body), code = [e.code, e.type, e.details?.error_code, e.metadata?.error_type].filter((x) => typeof x === 'string').join(' ').toLowerCase(), any = `${code} ${words.toLowerCase()}`;
  const F = (kind, text) => new Fault(kind, text);
  if (/cors requests are not allowed/.test(any)) return F('key', 'The key may be fine, but the organisation behind it does not let a page or an app like this one talk to Anthropic directly, and no setting changes that. Use a key of another organisation, or a model on this computer.');
  if (/does not support tools|requires --jinja|tool use is not supported|no endpoints found that support tool/.test(any)) return F('tools', `${model || 'This model'} cannot use tools, and without them it cannot see your results. Choose another model.`);
  if (/context_length|context length|context window|context size|prompt is too long|exceeds the available context|context_window/.test(any) || status === 413) return F('long', `This conversation has become too long for the model. Start a new one${local ? ', or give the model more context where it is loaded' : ''}.`);
  if (status === 401 || /authentication|invalid_api_key/.test(code)) return F('key', local ? `${name} asks for a key. Enter the one you set there.` : `${name} does not accept this key. Check that all of it was pasted and that it was not deleted or expired.`);
  if (status === 402 || /insufficient_quota|credit_balance|billing|spend_limit|usage_limit|payment/.test(code) || /credit balance|spend limit|insufficient credits|out of credits|more credits/.test(words.toLowerCase())) return F('money', `${name} will not answer: the credit is used up, or a spending limit was reached. Add credit or raise the limit at ${HELPERS[id].site}, then ask again.`);
  if (status === 429 || /rate_limit|slow_down/.test(code)) return F('wait', `Too many questions in a short time for this key. Wait ${wait > 0 ? (wait < 90 ? `${Math.ceil(wait)} seconds` : `${Math.ceil(wait / 60)} minutes`) : 'a minute'} and ask again.`);
  if (status === 404 || /model_not_found/.test(code)) return F('model', `${name} does not have the model ${model || 'you chose'}, or this key may not use it. Choose another.`);
  if (status === 403) return F('refused', local ? `${name} runs, but it refuses this page.` : `${name} refuses this, because of the key, the country or its rules.${itSays(words)}`);
  if (status >= 500 || status === 408 || /overloaded|server_error|unavailable|api_error|timeout/.test(code)) return F('busy', `${name} has a fault or is overloaded.${local ? itSays(words) : ' Try again in a few minutes.'}`);
  return F('other', `${name} could not answer${status ? ` (${status})` : ''}.${itSays(words)}`);
}
async function refusal(id, reply, model) {
  const text = (await reply.text().catch(() => '')).slice(0, 20_000), after = Number(reply.headers.get('retry-after'));
  let body; try { body = JSON.parse(text); } catch { body = { message: /^\s*</.test(text) ? '' : text }; }
  return faultOf(id, reply.status, body, { model, wait: Number.isFinite(after) && after > 0 && after < 86_400 ? after : null });
}

/** The browser only says "failed" when it cannot reach an address. This finds out why. */
export async function whyUnreachable(id, base) {
  const { name, local } = HELPERS[id];
  if (!local) return navigator.onLine === false ? new Fault('offline', `This computer is offline, so ${name} cannot be reached.`) : new Fault('offline', `${name} cannot be reached. Check the connection. A company network may also block ${new URL(base).host}.`);
  // Without asking to read the reply, a server that refuses this page still answers, and one that is not there does not.
  const there = await fetch(`${base}/v1/models`, { mode: 'no-cors', cache: 'no-store', credentials: 'omit' }).then(() => true, () => false);
  if (there) return new Fault('origin', `${name} runs, but it refuses this page.`);
  for (const permission of ['loopback-network', 'local-network-access']) {
    const state = await navigator.permissions?.query?.({ name: permission }).then((p) => p.state, () => null);
    if (state === 'denied') return new Fault('blocked', 'This browser was told not to let the page reach programs on this computer. Allow it in the settings of this site, beside the address, and try again.');
  }
  // Safari stops every such request from a page of the web, and gives no reason to the page.
  if (globalThis.location?.protocol === 'https:' && /Safari/.test(navigator.userAgent) && !/Chrom|Edg|Android/.test(navigator.userAgent)) return new Fault('blocked', 'Safari does not let a page from the web reach a program on this computer. Use the Mac app, or open this page in Chrome or Firefox.');
  return new Fault('silent', `Nothing answers at ${base}. Is ${name} running?`);
}

// Which models there are --------------------------------------------------

// OpenAI lists everything it has, with no word on what each is for. These cannot hold a conversation, by their names.
const NO_TALK = /embed|whisper|tts|dall-e|image|audio|realtime|moderation|transcribe|sora|babbage|davinci|instruct|translate/i;
const plainText = (v, most = 160) => (typeof v === 'string' ? withoutKeys(v).slice(0, most) : '');

/** Asks a helper what it has: [{ id, name, away }]. `away` marks a model that a local server runs on the internet. */
export async function listModels(id, base, signal) {
  const h = HELPERS[id], path = h.local ? '/v1/models' : id === 'anthropic' ? '/models?limit=100' : id === 'openrouter' ? '/models?supported_parameters=tools' : '/models';
  let reply;
  try { reply = await reach(id, base, path, { signal }); } catch (e) { if (signal?.aborted) throw e; throw await whyUnreachable(id, base); }
  if (!reply.ok) throw await refusal(id, reply);
  const list = await reply.json().then((d) => d?.data, () => null);
  if (!Array.isArray(list)) { if (h.local) return []; throw new Fault('other', `${h.name} sent a list of models that cannot be read.`); }
  let models = list.filter((m) => typeof m?.id === 'string' && m.id.length <= 200).slice(0, 2000).map((m) => ({ id: m.id, name: plainText(m.display_name) || plainText(m.name) || plainText(m.id), made: Number(m.created) || 0 }));
  if (id === 'openai') models = models.filter((m) => !NO_TALK.test(m.id)).sort((a, b) => b.made - a.made);
  if (h.local) {
    models = models.filter((m) => !/embed/i.test(m.id));
    // Ollama also lists models that run on its own servers. Any local server is asked, since the address may be Ollama's whatever was chosen.
    const tags = await reach(id, base, '/api/tags', { signal, plain: true }).then((r) => (r.ok ? r.json() : null)).catch(() => null), far = new Set((Array.isArray(tags?.models) ? tags.models : []).filter((m) => m?.remote_host || m?.remote_model).flatMap((m) => [m.name, m.model]));
    for (const m of models) m.away = far.has(m.id) || /[:-]cloud$/i.test(m.id);
  }
  return models.map(({ made, ...m }) => m);
}

/** What Ollama says of one of its models: can it use tools, and does it run elsewhere. Nothing when the server is not Ollama. */
export async function aboutModel(id, base, model, signal) {
  const d = await reach(id, base, '/api/show', { body: JSON.stringify({ model }), signal, plain: true }).then((r) => (r.ok ? r.json() : null)).catch(() => null);
  return d && { tools: Array.isArray(d.capabilities) ? d.capabilities.includes('tools') : null, away: !!(d.remote_host || d.remote_model) };
}
/** How many tokens Ollama lets the loaded model hold. It drops the start of what does not fit and says nothing. */
export async function roomOf(id, base, model) {
  const d = await reach(id, base, '/api/ps', { plain: true }).then((r) => (r.ok ? r.json() : null)).catch(() => null), m = (Array.isArray(d?.models) ? d.models : []).find((x) => x.name === model || x.model === model);
  return Number.isFinite(m?.context_length) ? m.context_length : null;
}

// Answers in pieces -------------------------------------------------------

/** The events of a streamed answer, one at a time, wherever the network happens to cut them. */
export async function* eventsOf(stream, alive = () => {}) {
  const reader = stream.getReader(), decoder = new TextDecoder();
  let text = '', all = 0;
  try {
    for (;;) {
      const { done, value } = await reader.read(); alive();
      all += value?.length ?? 0; if (all > 30e6) throw new Fault('cut', 'The answer was far too large and was stopped.');
      text += done ? decoder.decode() : decoder.decode(value, { stream: true });
      const parts = text.split(/\r\n\r\n|\n\n|\r\r/); text = done ? '' : parts.pop();
      for (const part of parts) {
        // A line that starts with a colon is only there to keep the connection open.
        const data = part.split(/\r\n|\n|\r/).filter((l) => l.startsWith('data:')).map((l) => l.slice(5).replace(/^ /, '')).join('\n');
        if (data) yield data;
      }
      if (done) return;
    }
  } finally { reader.cancel().catch(() => {}); }
}
const early = () => new Fault('cut', 'The answer broke off before its end. What came is not complete.');
const fromJson = (text) => { try { return JSON.parse(text); } catch { throw new Fault('cut', 'The answer came damaged and could not be read to its end.'); } };
/** What a model wants to call a tool with. Damaged text is told to the model, not to the person. */
const readArguments = (text) => { try { const v = JSON.parse(text || '{}'); return v && typeof v === 'object' && !Array.isArray(v) ? v : null; } catch { return null; } };
const count = (v) => (Number.isFinite(v) && v > 0 ? v : 0);

// Every format answers the same four questions: what to send, how to add a question or the results of
// tools to the conversation, and how to read an answer. An answer is { text, calls, stop, used, keep }:
// `stop` is end, tools, cut or refused, and `keep` is what must be sent back unchanged the next time.
// The conversation only ever grows at its end. Anthropic and OpenAI refuse one whose past was altered.
export const FORMATS = {
  // Anthropic, Messages.
  messages: {
    path: '/messages',
    body: ({ model, system, tools, history }) => ({ model, max_tokens: BOUNDS.tokens, stream: true, cache_control: { type: 'ephemeral' }, system, tools: tools.map((t) => ({ name: t.name, description: t.about, input_schema: t.takes })), messages: history }),
    question: (parts) => [{ role: 'user', content: parts.map((text) => ({ type: 'text', text })) }],
    said: (text) => [{ role: 'assistant', content: [{ type: 'text', text }] }],
    results: (list) => [{ role: 'user', content: list.map((r) => ({ type: 'tool_result', tool_use_id: r.id, content: r.text, ...(r.failed && { is_error: true }) })) }],
    async read(events, tell, fail) {
      const blocks = []; let text = '', stop = null, done = false; const used = { read: 0, wrote: 0 };
      const usage = (u = {}) => { used.read = Math.max(used.read, count(u.input_tokens) + count(u.cache_creation_input_tokens) + count(u.cache_read_input_tokens)); used.wrote = Math.max(used.wrote, count(u.output_tokens)); };
      for await (const data of events) {
        const d = fromJson(data), b = blocks[d.index], x = d.delta ?? {};
        if (d.type === 'error') throw fail(0, d);
        else if (d.type === 'message_start') usage(d.message?.usage);
        else if (d.type === 'content_block_start') { blocks[d.index] = { ...d.content_block }; if (d.content_block?.type === 'tool_use') blocks[d.index].json = ''; if (d.content_block?.text) tell(text += d.content_block.text); } else if (d.type === 'content_block_delta' && b) {
          if (x.type === 'text_delta') { b.text += x.text; tell(text += x.text); } else if (x.type === 'input_json_delta') b.json += x.partial_json; else if (x.type === 'thinking_delta') { b.thinking = (b.thinking ?? '') + x.thinking; tell(text, true); } else if (x.type === 'signature_delta') b.signature = (b.signature ?? '') + x.signature;
        } else if (d.type === 'content_block_stop' && b?.type === 'text' && blocks.length) { if (!text.endsWith('\n')) text += '\n\n'; } else if (d.type === 'message_delta') { stop = x.stop_reason ?? stop; usage(d.usage); } else if (d.type === 'message_stop') done = true;
      }
      if (!done || !stop) throw early();
      const calls = [];
      for (const b of blocks) if (b?.type === 'tool_use') { const args = b.json ? readArguments(b.json) : b.input ?? {}; delete b.json; b.input = args ?? {}; calls.push({ id: b.id, name: b.name, args }); }
      if (stop === 'model_context_window_exceeded') throw fail(413, {});
      return { text, calls, used, stop: stop === 'tool_use' ? 'tools' : stop === 'max_tokens' ? 'cut' : stop === 'refusal' ? 'refused' : 'end', keep: [{ role: 'assistant', content: blocks.filter((b) => b && !(b.type === 'text' && !b.text)) }] };
    },
  },
  // OpenAI, Responses. Nothing is kept there for later, so what the model thought comes back sealed and is sent along.
  responses: {
    path: '/responses',
    body: ({ model, system, tools, history }) => ({ model, instructions: system, input: history, tools: tools.map((t) => ({ type: 'function', name: t.name, description: t.about, parameters: t.takes, strict: false })), max_output_tokens: BOUNDS.tokens, store: false, stream: true }),
    question: (parts) => [{ role: 'user', content: parts.map((text) => ({ type: 'input_text', text })) }],
    said: (text) => [{ role: 'assistant', content: text }],
    results: (list) => list.map((r) => ({ type: 'function_call_output', call_id: r.id, output: r.text })),
    async read(events, tell, fail) {
      const items = []; let text = '', end = null, no = false;
      for await (const data of events) {
        const d = fromJson(data);
        if (d.type === 'error') throw fail(0, { error: d.error ?? d });
        else if (d.type === 'response.failed') throw fail(0, { error: d.response?.error ?? {} });
        else if (d.type === 'response.output_text.delta') tell(text += d.delta);
        else if (d.type === 'response.refusal.delta') { no = true; tell(text += d.delta); } else if (/^response\.reasoning/.test(d.type)) tell(text, true);
        else if (d.type === 'response.output_item.done') { items[d.output_index ?? items.length] = d.item; if (d.item?.type === 'message' && !text.endsWith('\n')) text += '\n\n'; } else if (d.type === 'response.completed' || d.type === 'response.incomplete') end = d.response ?? {};
      }
      if (!end) throw early();
      const keep = items.filter(Boolean).length ? items.filter(Boolean) : end.output ?? [], why = end.incomplete_details?.reason, u = end.usage ?? {};
      const calls = keep.filter((i) => i.type === 'function_call').map((i) => ({ id: i.call_id, name: i.name, args: readArguments(i.arguments) }));
      return { text, calls, used: { read: count(u.input_tokens), wrote: count(u.output_tokens) }, stop: end.status === 'incomplete' || why ? (why === 'content_filter' ? 'refused' : 'cut') : calls.length ? 'tools' : no ? 'refused' : 'end', keep };
    },
  },
  // Chat Completions: OpenRouter and every server on this computer.
  chat: {
    path: '/chat/completions',
    body: ({ model, system, tools, history }) => ({ model, messages: [{ role: 'system', content: system }, ...history], tools: tools.map((t) => ({ type: 'function', function: { name: t.name, description: t.about, parameters: t.takes } })), max_tokens: BOUNDS.tokens, stream: true, stream_options: { include_usage: true } }),
    question: (parts) => [{ role: 'user', content: parts.join('\n\n') }],
    said: (text) => [{ role: 'assistant', content: text }],
    results: (list) => list.map((r) => ({ role: 'tool', tool_call_id: r.id, content: r.text })),
    async read(events, tell, fail) {
      const calls = [], thought = []; let text = '', stop = null, done = false; const used = { read: 0, wrote: 0 };
      for await (const data of events) {
        if (data.trim() === '[DONE]') { done = true; break; }
        const d = fromJson(data), c = d.choices?.[0], x = c?.delta ?? c?.message ?? {}, wrong = d.error ?? c?.error;
        if (wrong) throw fail(Number(wrong.code) || 0, { error: wrong });
        if (d.usage) { used.read = count(d.usage.prompt_tokens); used.wrote = count(d.usage.completion_tokens); }
        if (typeof x.content === 'string' && x.content) text += x.content;
        if (Array.isArray(x.reasoning_details)) thought.push(...x.reasoning_details);
        for (const [i, t] of (Array.isArray(x.tool_calls) ? x.tool_calls : []).entries()) {
          // Some servers number every call 0 and tell them apart only by name or id.
          let at = calls.findLast((q) => q.index === (t.index ?? i)); if (!at || (t.id && at.id && t.id !== at.id)) calls.push(at = { index: t.index ?? i, id: '', name: '', json: '' });
          at.id ||= t.id ?? ''; at.name += t.function?.name ?? ''; const a = t.function?.arguments; at.json += typeof a === 'string' ? a : a ? JSON.stringify(a) : '';
        }
        tell(text, !text && !x.content);
        stop = c?.finish_reason ?? stop;
      }
      if (!stop && !done) throw early();
      if (stop === 'error') throw fail(0, {});
      calls.forEach((c, i) => { c.id ||= `call_${i + 1}_${text.length}`; });
      const keep = { role: 'assistant', content: text.replace(/<think>[\s\S]*?(<\/think>|$)/g, '').trim(), ...(calls.length && { tool_calls: calls.map((c) => ({ id: c.id, type: 'function', function: { name: c.name, arguments: readArguments(c.json) ? c.json || '{}' : '{}' } })) }), ...(thought.length && { reasoning_details: thought }) };
      // Some servers say stop although they ask for a tool.
      return { text, calls: calls.map((c) => ({ id: c.id, name: c.name, args: readArguments(c.json) })), used, stop: stop === 'length' ? 'cut' : stop === 'content_filter' ? 'refused' : calls.length ? 'tools' : 'end', keep: [keep] };
    },
  },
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
      shown = text; if (text.length > BOUNDS.letters) { stop('large'); throw new Fault('cut', 'The answer became too long and was stopped.'); }
      tell(text, !!thinking);
    }, fail);
  } catch (e) {
    if (why === 'person') throw new Fault('stopped', 'Stopped.');
    if (why === 'quiet') throw new Fault('cut', `${h.name} sent nothing for ${(h.local ? BOUNDS.quietLocal : BOUNDS.quiet) / 60_000} minutes, so the question was dropped.`);
    if (e instanceof Fault) throw e;
    throw shown ? early() : await whyUnreachable(id, base);
  } finally { clearTimeout(timer); signal.removeEventListener('abort', stopped); watch.abort(); }
}

// Stand-ins for everyone who can answer under Ask. No test talks to a real provider or uses a real
// key. The events are built like the examples in the official documentation, down to the pings and
// the comments that only keep a connection open.
import { createServer } from 'node:http';

const sse = (type, data) => `event: ${type}\ndata: ${JSON.stringify({ type, ...data })}\n\n`;
const pieces = (text, n = 7) => text.match(new RegExp(`[\\s\\S]{1,${n}}`, 'g')) ?? [];
let made = 0;

/** What a model says, in the words of each provider. An answer is { text, calls: [[name, args]], stop, used: [read, wrote], thought }. */
export const speak = {
  // platform.claude.com/docs/en/build-with-claude/streaming
  messages({ text = '', calls = [], stop, used = [1200, 80], thought }) {
    let i = 0; const out = [sse('message_start', { message: { id: 'msg_01', type: 'message', role: 'assistant', content: [], model: 'claude-fake', stop_reason: null, stop_sequence: null, usage: { input_tokens: 25, cache_creation_input_tokens: 0, cache_read_input_tokens: used[0] - 25, output_tokens: 1 } } })];
    const block = (start, deltas) => { out.push(sse('content_block_start', { index: i, content_block: start }), sse('ping', {}), ...deltas.map((delta) => sse('content_block_delta', { index: i, delta })), sse('content_block_stop', { index: i })); i++; };
    if (thought) block({ type: 'thinking', thinking: '', signature: '' }, [{ type: 'thinking_delta', thinking: thought }, { type: 'signature_delta', signature: 'EqQBCgIYAhIM1gbcDa9GJwZA2b3h' }]);
    if (text) block({ type: 'text', text: '' }, pieces(text).map((t) => ({ type: 'text_delta', text: t })));
    for (const [name, args] of calls) block({ type: 'tool_use', id: `toolu_${++made}`, name, input: {} }, ['', ...pieces(JSON.stringify(args))].map((partial_json) => ({ type: 'input_json_delta', partial_json })));
    // An event nobody has heard of yet must be passed over.
    out.push(sse('something_new', { index: 0 }), sse('message_delta', { delta: { stop_reason: stop ?? (calls.length ? 'tool_use' : 'end_turn'), stop_sequence: null }, usage: { output_tokens: used[1] } }), sse('message_stop', {}));
    return out;
  },
  // developers.openai.com/api/docs/guides/function-calling and /streaming-responses
  responses({ text = '', calls = [], stop, used = [1200, 80], thought }) {
    const out = [sse('response.created', { response: { id: 'resp_1', status: 'in_progress' } })], items = [], item = (start, deltas, end) => { const output_index = items.length; items.push(end); out.push(sse('response.output_item.added', { output_index, item: start }), ...deltas.map(([type, delta]) => sse(type, { output_index, delta })), sse('response.output_item.done', { output_index, item: end })); };
    if (thought) item({ type: 'reasoning', id: 'rs_1', summary: [] }, [], { type: 'reasoning', id: 'rs_1', summary: [], encrypted_content: `gAAAA-${thought.length}` });
    if (text) item({ type: 'message', id: 'msg_1', role: 'assistant', content: [] }, pieces(text).map((t) => ['response.output_text.delta', t]), { type: 'message', id: 'msg_1', status: 'completed', role: 'assistant', content: [{ type: 'output_text', text, annotations: [] }] });
    for (const [name, args] of calls) { const id = ++made, json = JSON.stringify(args); item({ type: 'function_call', id: `fc_${id}`, call_id: `call_${id}`, name, arguments: '' }, pieces(json).map((t) => ['response.function_call_arguments.delta', t]), { type: 'function_call', id: `fc_${id}`, call_id: `call_${id}`, name, arguments: json, status: 'completed' }); }
    const incomplete = stop === 'cut'; out.push(sse(incomplete ? 'response.incomplete' : 'response.completed', { response: { id: 'resp_1', status: incomplete ? 'incomplete' : 'completed', incomplete_details: incomplete ? { reason: 'max_output_tokens' } : null, output: items, usage: { input_tokens: used[0], output_tokens: used[1] } } }));
    return out;
  },
  // openrouter.ai/docs/api/reference/streaming, and what Ollama, LM Studio and llama.cpp answer
  chat({ text = '', calls = [], stop, used = [1200, 80], thought }) {
    const chunk = (delta, finish_reason = null) => `data: ${JSON.stringify({ id: 'gen-1', object: 'chat.completion.chunk', created: 1, model: 'fake', choices: [{ index: 0, delta, finish_reason }] })}\n\n`;
    return [': OPENROUTER PROCESSING\n\n', ...(thought ? [chunk({ content: '', reasoning_details: [{ type: 'reasoning.text', text: thought, signature: null, index: 0 }] })] : []), ...pieces(text).map((t) => chunk({ role: 'assistant', content: t })),
      ...calls.flatMap(([name, args], index) => { const [first = '', ...more] = pieces(JSON.stringify(args), 12); return [chunk({ tool_calls: [{ index, id: `call_${++made}`, type: 'function', function: { name, arguments: first } }] }), ...more.map((t) => chunk({ tool_calls: [{ index, function: { arguments: t } }] }))]; }),
      chunk({ content: '' }, stop ?? (calls.length ? 'tool_calls' : 'stop')), `data: ${JSON.stringify({ id: 'gen-1', choices: [], usage: { prompt_tokens: used[0], completion_tokens: used[1] } })}\n\n`, 'data: [DONE]\n\n'];
  },
};

/**
 * A server on this computer that answers like Ollama. `script` gets each request and says what comes
 * back: an answer, or { status, body }, or { raw: [...] }, or { hold: true } to say one word and wait.
 */
export async function localServer(script, { models = ['fake-model:latest'], tags = null, show = { capabilities: ['completion', 'tools'] }, ps = null, allow = '*' } = {}) {
  const seen = [], log = { seen, closed: 0, allow, script };
  const server = createServer((q, a) => {
    const heads = log.allow ? { 'access-control-allow-origin': log.allow, 'access-control-allow-headers': '*, authorization', 'access-control-allow-methods': '*' } : {};
    if (!log.allow && q.headers.origin) { a.writeHead(403); a.end(); return; }
    if (q.method === 'OPTIONS') { a.writeHead(204, heads); a.end(); return; }
    let text = ''; q.on('data', (d) => { text += d; }); q.on('end', async () => {
      const body = text ? JSON.parse(text) : null; seen.push({ path: q.url, method: q.method, headers: q.headers, body });
      const json = (value, status = 200) => { a.writeHead(status, { ...heads, 'content-type': 'application/json' }); a.end(JSON.stringify(value)); };
      if (q.url === '/v1/models') return json({ object: 'list', data: models.map((id) => ({ id, object: 'model', created: 1, owned_by: 'library' })) });
      if (q.url === '/api/tags') return tags ? json({ models: tags }) : json({ error: 'not found' }, 404);
      if (q.url === '/api/show') return show ? json(show) : json({ error: 'not found' }, 404);
      if (q.url === '/api/ps') return ps ? json({ models: ps }) : json({ error: 'not found' }, 404);
      const say = await log.script(body, seen.filter((s) => s.path === '/v1/chat/completions').length);
      if (say.status) return json(say.body, say.status);
      a.writeHead(200, { ...heads, 'content-type': 'text/event-stream' }); a.on('close', () => { if (!a.writableEnded) log.closed++; });
      for (const part of say.raw ?? speak.chat(say)) { a.write(part); if (say.slow) await new Promise((go) => setTimeout(go, say.slow)); }
      if (!say.hold) a.end();
    });
  });
  await new Promise((ready) => server.listen(0, '127.0.0.1', ready));
  return Object.assign(log, { server, at: `http://127.0.0.1:${server.address().port}`, asked: () => seen.filter((s) => s.path === '/v1/chat/completions').map((s) => s.body), stop: () => new Promise((done) => { server.closeAllConnections(); server.close(done); }) });
}

/** Stands in for a provider on the internet, inside the browser. Nothing gets out. Gives back every request. */
export async function cloud(page, id, script, { models } = {}) {
  const at = { anthropic: 'https://api.anthropic.com/v1', openai: 'https://api.openai.com/v1', openrouter: 'https://openrouter.ai/api/v1' }[id], format = { anthropic: 'messages', openai: 'responses', openrouter: 'chat' }[id], seen = [];
  const lists = { anthropic: { data: [{ type: 'model', id: 'claude-new', display_name: 'Claude New', created_at: '2026-10-01T00:00:00Z' }, { type: 'model', id: 'claude-old', display_name: 'Claude Old', created_at: '2025-01-01T00:00:00Z' }], has_more: false }, openai: { object: 'list', data: [{ id: 'gpt-older', created: 1 }, { id: 'text-embedding-9', created: 5 }, { id: 'gpt-newer', created: 9 }, { id: 'gpt-image-3', created: 8 }] }, openrouter: { data: [{ id: 'some/model', name: 'Some: Model', context_length: 200000 }] } };
  await page.route(`${at}/**`, async (route) => {
    const q = route.request(), heads = { 'access-control-allow-origin': '*', 'access-control-allow-headers': '*, authorization' };
    if (q.method() === 'OPTIONS') return route.fulfill({ status: 204, headers: heads });
    const body = q.postDataJSON(), path = q.url().slice(at.length); seen.push({ path, method: q.method(), headers: await q.allHeaders(), body, url: q.url() });
    if (q.method() === 'GET') { const list = models ?? lists[id]; return list.status ? route.fulfill({ status: list.status, headers: heads, contentType: 'application/json', body: JSON.stringify(list.body) }) : route.fulfill({ headers: heads, contentType: 'application/json', body: JSON.stringify(list) }); }
    const say = await script(body, seen.filter((s) => s.method === 'POST').length);
    if (say.offline) return route.abort('internetdisconnected');
    if (say.status) return route.fulfill({ status: say.status, headers: { ...heads, ...say.headers }, contentType: 'application/json', body: JSON.stringify(say.body) });
    return route.fulfill({ headers: heads, contentType: 'text/event-stream', body: (say.raw ?? speak[format](say)).join('') });
  });
  return { seen, asked: () => seen.filter((s) => s.method === 'POST').map((s) => s.body) };
}

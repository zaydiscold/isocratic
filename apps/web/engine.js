// Talks to the Rust engine. Text goes in and out as JSON.
//
// An engine that ran out of memory, or that failed on a file, answers nothing any more. So this file
// remembers what was opened in it. When an engine dies, a new one takes its place and gets the same
// runs under the same numbers, and only the step that failed is refused.
let wasm, spare, built;

const freshEngine = () => new WebAssembly.Instance(built, {}).exports;
// One stands ready, because a browser may refuse to start one while it is being waited for.
const prepareSpare = () => WebAssembly.instantiate(built, {}).then((made) => { spare = made.exports; }, () => {});

/** Starts the engine. It travels inside the page, or stands beside it as a file of its own that the browser keeps. */
async function start() {
  const packed = document.getElementById('engine-bytes'), beside = document.querySelector('link[data-engine]')?.href;
  let made;
  if (packed) made = await WebAssembly.instantiate(Uint8Array.from(atob(packed.textContent.trim()), (c) => c.charCodeAt(0)), {});
  else {
    const get = async () => { const r = await fetch(beside ?? new URL('./isocratic.wasm', import.meta.url)).catch(() => ({ ok: false })); if (!r.ok) throw new Error(beside ? location.protocol === 'file:' ? 'This copy was saved without its engine. The one that works offline is https://isocratic.zayd.wtf/isocratic.html: open it and save that' : 'The engine could not be fetched. Load the page again' : 'The engine file is missing. Run scripts/build-web.sh first.'); return r; };
    const reply = await get();
    // Made ready while it is still arriving, where the server says what kind of file it is.
    if (/^application\/wasm/.test(reply.headers.get('content-type') ?? '')) made = await WebAssembly.instantiateStreaming(reply, {});
    else made = await WebAssembly.instantiate(await reply.arrayBuffer(), {});
  }
  built = made.module; wasm = made.instance.exports;
  prepareSpare();
}
/** Kept once the engine answers. The page is drawn before that. */
export const ready = start();
export const awake = () => Boolean(wasm);

function put(bytes) {
  const at = wasm.iso_alloc(bytes.length);
  new Uint8Array(wasm.memory.buffer, at, bytes.length).set(bytes);
  return at;
}

function engineReply(op, params, data) {
  const request = new TextEncoder().encode(JSON.stringify({ op, params }));
  const a = put(request);
  const b = data.length ? put(data) : 0;
  const packed = BigInt.asUintN(64, wasm.iso_call(a, request.length, b, data.length));
  const at = Number(packed & 0xffffffffn);
  const len = Number(packed >> 32n);
  const text = new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, at, len));
  wasm.iso_free(a, request.length);
  if (b) wasm.iso_free(b, data.length);
  wasm.iso_free(at, len);
  return JSON.parse(text);
}

// What the engine holds ---------------------------------------------------

// Every step that put something into it, in order, with the numbers of the runs it is about. The bytes
// of a file are the ones the page keeps anyway, not a copy.
let heldSteps = [], lastRun = 0;
const NOTHING = new Uint8Array();

function rememberStep(op, given, data, ok) {
  // A copy, since the page goes on working with what it handed over.
  const params = ['open', 'demo', 'bands', 'report', 'close'].includes(op) ? structuredClone(given) : null;
  if (op === 'open') {
    // A file that joins a run is opened as a run of its own first, and that takes a number too.
    lastRun = params.join == null ? ok.id : lastRun + 1;
    heldSteps.push({ op, params, data, at: lastRun, runs: [params.join ?? ok.id] });
  } else if (op === 'demo') {
    const runs = ok.runs.map((r) => r.run.id);
    lastRun = Math.max(...runs);
    heldSteps.push({ op, params, data, at: Math.min(...runs), runs });
  } else if (op === 'bands' || op === 'report') {
    // Each of these replaces what the one before it did to the same run.
    heldSteps = heldSteps.filter((s) => s.op !== op || s.runs[0] !== params.run);
    heldSteps.push({ op, params, data, runs: [params.run] });
  } else if (op === 'close') {
    heldSteps = heldSteps.map((s) => ({ ...s, runs: s.runs.filter((id) => id !== params.id) })).filter((s) => s.runs.length);
  }
}

/** Puts a new engine in the place of a dead one. */
function reviveEngine() {
  wasm = spare ?? freshEngine();
  spare = null; prepareSpare();
  // Numbers go up by one with every run. The page knows its runs by them, so numbers of runs that
  // are gone are used up with a small one, and never given to another.
  let n = 0;
  const upTo = (id) => { while (n < id) { n = engineReply('open', { name: 'gap.csv' }, GAP).ok.id; engineReply('close', { id: n }, NOTHING); } };
  for (const s of heldSteps) {
    if (s.at) upTo(s.at - 1);
    const { ok } = engineReply(s.op, s.params, s.data);
    if (s.op === 'open') n = s.at;
    if (s.op === 'demo') { n = s.at + ok.runs.length - 1; for (const { run } of ok.runs) if (!s.runs.includes(run.id)) engineReply('close', { id: run.id }, NOTHING); }
  }
  upTo(lastRun);
}
const GAP = new TextEncoder().encode(`Time (min),mAU\n${Array.from({ length: 40 }, (_, i) => `${i / 10},${i % 2}`).join('\n')}\n`);

export function call(op, params = {}, data = NOTHING) {
  let reply;
  try { reply = engineReply(op, params, data); } catch {
    // Whatever is thrown here comes from an engine that stopped in the middle, never from an answer.
    try { reviveEngine(); } catch { throw new Error('the engine stopped and could not be started again, most likely because the memory is full. Save your work, close other pages and open it again'); }
    throw new Error(op === 'open' || op === 'inside' || op === 'raw_pack' ? 'this file could not be read. It is damaged, or it needs more memory than there is. Everything else that is open is unchanged' : 'this step needs more memory than there is, or Isocratic failed on it. Nothing was changed');
  }
  if (reply.error) throw new Error(reply.error);
  rememberStep(op, params, data, reply.ok);
  return reply.ok;
}

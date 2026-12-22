// Talks to the Rust engine. Text goes in and out as JSON.
let wasm;

export async function start() {
  const packed = document.getElementById('engine-bytes');
  let bytes;
  if (packed) bytes = Uint8Array.from(atob(packed.textContent.trim()), (c) => c.charCodeAt(0));
  else {
    const reply = await fetch(new URL('./isocratic.wasm', import.meta.url));
    if (!reply.ok) throw new Error('The engine file is missing. Run scripts/build-web.sh first.');
    bytes = await reply.arrayBuffer();
  }
  wasm = (await WebAssembly.instantiate(bytes, {})).instance.exports;
}

function put(bytes) {
  const at = wasm.iso_alloc(bytes.length);
  new Uint8Array(wasm.memory.buffer, at, bytes.length).set(bytes);
  return at;
}

export function call(op, params = {}, data = new Uint8Array()) {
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
  const reply = JSON.parse(text);
  if (reply.error) throw new Error(reply.error);
  return reply.ok;
}

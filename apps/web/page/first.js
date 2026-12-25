// The two hosted pages use the same admission test. Only inspect the file header. For a
// project, leave the stored bytes and metadata out of the batch sent across the wasm boundary.
const immediate = new Set(['version', 'defaults', 'demo', 'close', 'compare', 'report', 'record', 'seal', 'verify',
  'raw_files', 'raw_pack', 'picture', 'spectrum', 'bands', 'thirty', 'two_demos', 'two_demo', 'trace']);
const storedFields = new Set(['file', 'sha256', 'time_unit', 'reference', 'kept', 'bands', 'vendor', 'demo',
  'injection', 'beside', 'data_from', 'data', 'also', 'path']);
function firstInput(wasm, bytes, file) {
  const n = bytes.length, at = wasm.iso_alloc(n);
  try {
    new Uint8Array(wasm.memory.buffer, at, n).set(bytes);
    return file ? wasm.iso_first(0, 0, at, n) : wasm.iso_first(at, n, 0, 0);
  } finally { wasm.iso_free(at, n); }
}
export function extraOperation(wasm, op, params, data) {
  if (immediate.has(op)) return false;
  if (op === 'open' || op === 'inside') return !firstInput(wasm, data.subarray(0, 4096), true);
  if (!['process', 'steady', 'explain'].includes(op)) return true;
  if (op === 'process' && Object.keys(params ?? {}).some(k => !['runs', 'method', 'saved'].includes(k))) return true;
  return !firstInput(wasm, new TextEncoder().encode(JSON.stringify({ method: params?.method, runs: params?.runs })), false);
}
export function extraProject(wasm, p) {
  const runs = [];
  for (const r of p.runs ?? []) {
    for (const f of [r, ...(r.also ?? [])]) {
      if (f.data && !firstInput(wasm, Uint8Array.from(atob(f.data.slice(0, 5464)), c => c.charCodeAt(0)), true)) return true;
    }
    runs.push(Object.fromEntries(Object.entries(r).filter(([k]) => !storedFields.has(k))));
  }
  return extraOperation(wasm, 'process', { method: p.method, runs });
}

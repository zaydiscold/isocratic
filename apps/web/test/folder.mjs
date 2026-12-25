// The two operations for a Waters folder, which no recording holds: do two builds of the engine take the
// same files, pack them to the same bytes and refuse in the same words?
//
//   node apps/web/test/folder.mjs ENGINE OTHER [how many made-up folders, 4000]
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';
const at = (p) => fileURLToPath(new URL(`../../../${p}`, import.meta.url));
const files = [process.argv[2] ?? at('bin/isocratic.wasm'), process.argv[3]];
let seed = 20261224;
const roll = (n) => { seed = (Math.imul(seed, 1103515245) + 12345) >>> 0; return (seed >>> 8) % n; };
const pick = (list) => list[roll(list.length)];
const names = ['_FUNCTNS.INF', '_functns.inf', '_CHROMS.INF', '_HEADER.TXT', '_header.txt', '_CHRO001.DAT', '_chro012.dat', '_CHRO000.DAT', '_CHRO.DAT', '_CHRO+1.DAT', '_CHRO-1.DAT', '_CHRO1x.DAT', '_FUNC001.DAT', '_FUNC001.IDX', '_FUNC002.DAT', '_FUNC002.IDX',
  '_func003.idx', '_FUNC003.DAT', '_FUNC03.DAT', '_FUNC99999999999999999999.DAT', '_FUNC999.IDX', '_FUNC001.STS', 'notes.txt', '', '/', 'é.DAT', '_CHROé.DAT', '\u0130_CHRO001.DAT', '\u0131.inf', '_\u017fUNC001.IDX', '_FUNC٣.DAT', '_FUNC 1.DAT'];
const asks = ['{}', '{"files":null}', '{"files":3}', '{"files":{}}', '{"files":[3]}', '{"files":[[]]}', '{"files":[["a"]]}', '{"files":[["a",1,2]]}', '{"files":[["a",1,2,3]]}', '{"files":[[1,2]]}', '{"files":[["a","b"]]}', '{"files":[["a",-1]]}', '{"files":[["a",1.0]]}', '{"files":[["a",1e3]]}', '{"files":[["a",4294967295]]}', '{"files":[["a",3],["b",4294967295]]}', '{"files":[]}', '{"files":[{"0":"a","1":2}]}', '{"files":["ab"]}']
  .flatMap((params) => ['raw_files', 'raw_pack'].map((op) => [`{"op":"${op}","params":${params}}`, new Uint8Array(4)]));
for (let i = 0; i < (process.argv[4] ?? 4000); i++) {
  const op = pick(['raw_files', 'raw_pack']), list = Array.from({ length: roll(9) }, () => [pick(['', 'a.raw/', 'day\\tea.raw\\', 'x/y/']) + pick(names), op === 'raw_pack' ? roll(40) : pick([0, 22, 43, 44, 66, 120, 1320, 2640, 24000, roll(100000)])]);
  const sum = list.reduce((n, f) => n + f[1], 0), data = Uint8Array.from({ length: op === 'raw_pack' ? Math.max(0, sum + pick([0, 0, 0, 1, -1])) : pick([0, 1, 2, 416, 418, 832, 1248, 5000]) }, () => pick([0, 12, 12, 44, roll(256)]));
  asks.push([JSON.stringify({ op, params: { files: list } }), data]);
}
const said = [];
for (const file of files) {
  const module = await WebAssembly.compile(fs.readFileSync(file)), out = [];
  let w = new WebAssembly.Instance(module, {}).exports;
  for (const [text, data] of asks) {
    const put = (b) => { const p = w.iso_alloc(b.length); new Uint8Array(w.memory.buffer, p, b.length).set(b); return p; };
    try {
      const req = new TextEncoder().encode(text), a = put(req), b = put(data), big = BigInt.asUintN(64, w.iso_call(a, req.length, b, data.length));
      out.push(new TextDecoder().decode(new Uint8Array(w.memory.buffer, Number(big & 0xffffffffn), Number(big >> 32n))));
    } catch (e) { out.push(`stops (${e.constructor.name})`); w = new WebAssembly.Instance(module, {}).exports; }
  }
  said.push(out);
}
let different = 0, refused = 0;
asks.forEach(([text], i) => {
  if (said[1][i].startsWith('{"error')) refused++;
  if (said[0][i] === said[1][i]) return;
  if (++different <= 12) console.log(`DIFFERENT ${text.slice(0, 260)}\n  first ${said[0][i].slice(0, 200)}\n  other ${said[1][i].slice(0, 200)}`);
});
console.log(`${asks.length} requests, ${refused} of them refused, ${different} different`);
process.exit(different ? 1 : 0);

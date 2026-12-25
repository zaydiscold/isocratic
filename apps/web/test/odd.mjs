// Requests no page sends: do two builds of the engine say the same, and stop at the same ones?
//
//   node apps/web/test/odd.mjs ENGINE OTHER
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';
const at = (p) => fileURLToPath(new URL(`../../../${p}`, import.meta.url));
const files = [process.argv[2] ?? at('bin/isocratic.wasm'), process.argv[3]];
const asks = ['[1]', '7', '"x"', 'true', 'null', '{', '', '{"op":1}', '{"params":{}}', '{"op":"version","params":[1,2]}', '{"op":"close","params":{"id":1e99}}', '{"op":"close","params":{"id":4294967297}}',
  '{"op":"defaults"} x', '{"op":"nonsense","params":null}', '{"op":"open","params":{"name":"a.csv","time_unit":"hours"}}', '{"op":"seal","params":{"runs":[]}}', '{"op":"verify","params":null}', '{"op":"record","params":{}}', '\ufeff{}'];
const said = [];
for (const file of files) {
  const module = await WebAssembly.compile(fs.readFileSync(file));
  const out = [];
  for (const text of asks) {
    const w = new WebAssembly.Instance(module, {}).exports;
    const put = (b) => { const p = w.iso_alloc(b.length); new Uint8Array(w.memory.buffer, p, b.length).set(b); return p; };
    try {
      const req = new TextEncoder().encode(text), big = BigInt.asUintN(64, w.iso_call(put(req), req.length, 0, 0));
      out.push(new TextDecoder().decode(new Uint8Array(w.memory.buffer, Number(big & 0xffffffffn), Number(big >> 32n))));
    } catch (e) { out.push(`stops (${e.constructor.name})`); }
  }
  const w = new WebAssembly.Instance(module, {}).exports;
  out.push(`no bytes are at ${w.iso_alloc(0)}`);
  said.push(out);
}
let different = 0;
asks.push('iso_alloc(0)');
for (let i = 0; i < asks.length; i++) {
  const same = said[0][i] === said[1][i] || (asks[i].includes('"version"') && said[0][i].replace('2.0.0', '1.0.0') === said[1][i]);
  if (!same) different++;
  console.log(`${same ? 'same     ' : 'DIFFERENT'} ${JSON.stringify(asks[i]).slice(0, 60).padEnd(62)} ${said[0][i].slice(0, 90)}${same ? '' : `\n          the Rust engine: ${said[1][i].slice(0, 120)}`}`);
}
console.log(`${asks.length} requests, ${different} different`);
process.exit(different ? 1 : 0);

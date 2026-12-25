// Exercise both sides of every hosted door with the real linked modules.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { extraOperation, extraProject } from '../page/first.js';

const moduleOf = name => new WebAssembly.Module(readFileSync('target/bench/' + name + '.wasm'));
const whole = moduleOf('combined'), first = moduleOf('first-out'), more = moduleOf('more-out');
const instance = m => new WebAssembly.Instance(m).exports;
const tools = 'Load the analysis tools first.';
function answer(w, op, params, data) {
  const bytes = Buffer.from(JSON.stringify({ op, params }));
  const put = b => {
    const at = w.iso_alloc(b.length);
    new Uint8Array(w.memory.buffer, at, b.length).set(b);
    return at;
  };
  const a = put(bytes), b = put(data);
  const reply = BigInt.asUintN(64, w.iso_call(a, bytes.length, b, data.length));
  const at = Number(reply & 0xffffffffn), n = Number(reply >> 32n);
  const result = Buffer.from(w.memory.buffer, at, n).toString();
  w.iso_free(at, n); w.iso_free(b, data.length); w.iso_free(a, bytes.length);
  return result;
}

const source = readFileSync('engine/all/operations.blood', 'utf8');
const wire = JSON.parse(source.match(/priv const WIRE: .*? = (\[[^\]]*\])/s)[1]);
const rows = source.match(/^    \[".*\]/gm).map(s => JSON.parse(s));
assert.equal(wire.length, Number(source.match(/WIRE: \[str; (\d+)/)[1]));
assert.equal(rows.length, Number(source.match(/ROWS: \[\[str; 8\]; (\d+)/)[1]));
const cases = new Map([...wire.map(op => [op, {}]), ...rows.map(([op,,,,,,example]) => [op, JSON.parse(example)])]);
assert.equal(cases.size, wire.length + rows.length);
const csv = readFileSync('target/bench/sample.csv'), empty = Buffer.alloc(0);
let later = 0;
function check(op, params, data = empty, mustWait = false) {
  const w = instance(first), full = instance(whole);
  const wait = extraOperation(w, op, params, data);
  if (mustWait) assert.ok(wait, JSON.stringify(params));
  const actual = answer(w, op, params, data), expected = answer(full, op, params, data);
  if (wait) {
    assert.deepEqual(JSON.parse(actual), { error: tools }, op);
    new WebAssembly.Instance(more, { primary: w });
    assert.ok(answer(w, op, params, data) === expected, op + ' after loading');
    later++;
  } else assert.ok(actual === expected, op + ' before loading');
}
for (const [op, params] of cases) check(op, params, op === 'open' ? csv : empty);
console.log(cases.size, 'operations,', later, 'asked for tools, all matched the combined module');

const compound = { name: 'A', retention_min: 1, window_min: 0.1 };
const methods = [
  { tests: [] }, { columns: [] }, { rules: [] }, { plan: {} }, { future: true },
  { limits: { max_factor_rsd_percent: 5 } }, { integration: { future: 1 } },
  ...['basis', 'replicates', 'source', 'future'].map(k => ({ calibration: { [k]: 'area' } })),
  ...['inverse_variance', 'inverse_rsd'].map(weight => ({ calibration: { weight } })),
  ...['reference_spectrum', 'group', 'qualifiers', 'internal', 'curve', 'factor', 'future'].map(k =>
    ({ compounds: [{ ...compound, [k]: k === 'qualifiers' ? [] : 'B' }] })),
];
const w = instance(first);
for (const method of methods) {
  const project = { method, runs: [{ id: 1 }] };
  assert.ok(extraProject(w, project), JSON.stringify(method));
  for (const op of ['process', 'steady', 'explain']) check(op, project, empty, true);
}
for (const params of [{ rules: [] }, { future: true }, { runs: [{ id: 1, blank: 2 }] }, { runs: [{ future: true }] }]) {
  check('process', params, empty, true);
}
for (const header of [Buffer.from('PK\x03\x04'), Buffer.from('<mzML'), Buffer.from('d0cf11e0a1b11ae1', 'hex'), Buffer.from('{"$asm.manifest":"liquid-chromatography"}')]) {
  check('open', { name: 'renamed.csv' }, header, true);
  assert.ok(extraProject(w, { runs: [{ data: header.toString('base64') }] }));
}
assert.equal(extraProject(w, { method: { compounds: [compound] }, runs: [{ file: 'a.csv', data: csv.toString('base64') }] }), false);
console.log(methods.length, 'extended methods checked in projects, process, steady and explain');

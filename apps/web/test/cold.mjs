// These operations must work before the hosted page requests the tools module.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
const dir = resolve('target/bench');
for (const which of ['combined', 'first-out']) {
  const { instance } = await WebAssembly.instantiate(readFileSync(dir + '/' + which + '.wasm'), {});
  const w = instance.exports;
  assert.equal(w.iso_alloc(0), 1);
  w.iso_free(1, 0);
  for (const length of [1, 7, 64, 65537, 1048577]) {
    for (let i = 0; i < 3; i++) {
      const address = w.iso_alloc(length);
      const bytes = new Uint8Array(w.memory.buffer, address, length);
      assert.ok(bytes.every(x => x === 0), which + ' must clear recycled memory');
      bytes.fill(0xa5);
      w.iso_free(address, length);
    }
  }
}
const requests = [];
function add(op, params, file = '-') {
  requests.push([op, JSON.stringify(params), file].join('\t'));
}
for (const [name, height] of [['blank.csv', 0], ['sample.csv', 30]]) {
  const file = dir + '/' + name;
  let csv = 'time (min),signal (mAU)\n';
  for (let i = 0; i <= 600; ++i) {
    const t = i / 200;
    csv += t + ',' + (2*t + height*Math.max(0, 1 - 2*Math.abs(t-1.5))) + '\n';
  }
  writeFileSync(file, csv);
  add('open', { name, time_unit:'min' }, file);
}
const method = {blank:'latest', integration:{peak_width_min:0.3, widening:0}};
add('process', {method, runs:[{id:1,role:'blank'},{id:2}]});
add('trace', {run:2, steps:[{do:'subtract',run:1},{do:'scale',by:2}], keep:'twice'});
add('two_demos', {});
add('two_demo', {});
add('thirty', {});
const script = dir + '/cold.tsv';
writeFileSync(script, requests.join('\n')+'\n');
function replies(which) {
  const data = execFileSync(process.execPath, ['bench/wasm.mjs',dir+'/'+which+'.wasm',script], {maxBuffer:32*1024*1024});
  return data.toString().trimEnd().split('\n').map(line => line.slice(line.indexOf('\t')+1));
}
const expected = replies('combined');
const cold = replies('first-out');
assert.equal(cold.length, requests.length);
for (const [i,reply] of cold.entries()) assert.ok(reply === expected[i], requests[i]);
assert.ok(Math.abs(JSON.parse(cold[2]).runs[1].peaks[0].area - 900) < 1);
console.log('Cold engine matches blank subtraction, trace steps and comparison examples');

// Every rule for reading what people write.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { clock, convert, guess, inOrder, merge, plain, readCells, readNumber, readRole, short, signed, size, toCsv, toTabs, when } from '../names.js';
import './blood.mjs';

// The command line reads names too, and is tested with the same list.
const NAMES = JSON.parse(readFileSync(new URL('./names.json', import.meta.url), 'utf8'));

test('numbers keep their meaning in every notation', () => {
  for (const [t, v] of [['1,000', 1000], ['31,25', 31.25], ['1.234,5', 1234.5], ['1,234.5', 1234.5], ['1.234.567', 1234567], ['0,125', 0.125], ['.5', 0.5], ['1e-3', 0.001], ['−2', -2], ['12 500', 12500], ['1.000', 1], ['', null], ['abc', null], ['1,2,3', null], ['0x10', null], ['Infinity', null]]) assert.equal(readNumber(t), v, t);
});

test('names say what a run is for, and no more than that', () => {
  for (const [name, role, amount, unit] of NAMES.roles) assert.deepEqual(guess(name), { role, amount, unit }, name);
});

// What a chemist would read. A wrong unit is worse than none, so the second list has to stay empty.
const SPELLINGS = NAMES.standards;
const NO_AMOUNT = NAMES['standards without an amount'];

test('a unit in a name is read in every way people write it', () => {
  for (const [name, amount, unit] of SPELLINGS) assert.deepEqual(guess(name), { role: 'standard', amount, unit }, name);
});

test('a unit that could mean two things stays empty', () => {
  for (const name of NO_AMOUNT) { const g = guess(name); assert.deepEqual([g.role, g.amount, g.unit], ['standard', null, null], name); }
  // A bare weight is an amount in a standard, whatever word follows it.
  for (const name of ['Std 5 mg LC', 'Std 1 mg Lot 5', 'Std 1 mg Lysine', 'Std 1 mg LOD']) assert.deepEqual(guess(name), { role: 'standard', amount: 1 * name.match(/\d/)[0], unit: 'mg' }, name);
  for (const name of ['5 mg LC', 'Tablet 200 mg', 'Lot 5 mg', 'B12 5 mg tablet', '10 mL']) assert.deepEqual(guess(name), { role: 'unknown', amount: null, unit: null }, name);
  // Where a weight was read but not what it is per, the page can say so.
  for (const name of ['Std 5 mg per tablet', 'Std 5 mg L5', 'Std 5 mg/min']) assert.ok(guess(name).doubt, name);
  assert.equal(guess('Std 3').doubt, undefined);
  // The same amount twice, in two units, is one amount.
  assert.deepEqual(guess('Std 1 mg/L (1000 ng/mL)'), { role: 'standard', amount: 1, unit: 'mg/L' });
  // Hostile names end quickly and quietly.
  for (const name of ['', ' ', '\u0000', '1'.repeat(5000), 'mg/'.repeat(4000), '1 mg per '.repeat(3000), '1 000 '.repeat(3000), ',.'.repeat(5000)]) { const t = performance.now(); guess(name); assert.ok(performance.now() - t < 500, `${name.slice(0, 12)} took too long`); }
});

test('units convert only where that is sound', () => {
  assert.equal(convert(1000, 'ppb', 'ppm'), 1);
  assert.equal(convert(25, 'µg/mL', 'mg/L'), 25);
  assert.equal(convert(0.1, 'mg/mL', 'µg/mL'), 100);
  assert.equal(convert(5, 'mM', 'mg/L'), null);
  assert.equal(convert(5, null, 'mg/L'), 5);
});

test('small amounts never read as nothing', () => {
  for (const [v, t] of [[0.0004567, '0.0004567'], [0.0000001234, '1.234 × 10^-7'], [48.2351, '48.24'], [4823.51, '4,824'], [0, '0'], [null, ''], [1, '1.000'], [1000, '1,000'], [NaN, '']]) assert.equal(short(v), t);
  assert.equal(size(1234.567), '1,234.57'); assert.equal(size(0.02566), '0.0257'); assert.equal(plain(0.1 + 0.2), '0.3'); assert.equal(signed(-1.25), '−1.3'); assert.equal(signed(2), '+2.0');
});

test('files sort the way a person counts', () => {
  assert.deepEqual(['Std 10', 'Std 2', 'Std 1,000', 'Blank', 'std 2.5'].sort(inOrder), ['Blank', 'Std 2', 'std 2.5', 'Std 10', 'Std 1,000']);
});

test('dates read as dates', () => {
  assert.equal(when('20261222120000-0800'), '22 Dec 2026, 12:00');
  assert.equal(when('2018-08-13T09:05:11'), '13 Aug 2018, 09:05');
  assert.equal(when('11-Aug-05, 07:58:32'), '11 Aug 2005, 07:58');
  assert.equal(when('8/11/2005 7:58:32 AM'), '8/11/2005 7:58:32 AM', 'August or November, so it stays as written');
  assert.ok(clock('11-Aug-05, 07:58:32') < clock('20050812000000')); assert.equal(clock('yesterday'), null);
  assert.equal(when(''), '');
});

test('nothing in a table can run as a formula', () => {
  const rows = [['=1+1', '+cmd', '@x', '-2+3', '\tq', '\rq', 'a"b,c', -5, '-5', '−']];
  assert.equal(toCsv(rows), '\'=1+1,\'+cmd,\'@x,\'-2+3,\'\tq,"\'\rq","a""b,c",-5,-5,−');
  assert.equal(toTabs([['a\tb', 1], ['=x', null]]), 'a b\t1\n\'=x\t');
});

test('cells paste with their quotes, tabs and line ends', () => {
  assert.deepEqual(readCells('a\t"b ""x""\nc"\r\n1,5\t\r\n'), [['a', 'b "x"\nc'], ['1,5', '']]);
  assert.deepEqual(['Std', 'QC low', 'blank', 'Unknown', 'whatever'].map(readRole), ['standard', 'check', 'blank', 'unknown', null]);
});

test('a file cannot reach into the language through its settings', () => {
  const m = merge({ a: { b: 1, c: 2 }, l: [1] }, JSON.parse('{"__proto__":{"evil":1},"constructor":{"x":1},"a":{"b":3},"l":[2]}'));
  assert.deepEqual(m, { a: { b: 3, c: 2 }, l: [2] }); assert.equal({}.evil, undefined); assert.equal(m.evil, undefined);
});

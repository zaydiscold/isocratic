// Files for other programs, taken from the menus and read back by readers of their own.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { inflateRawSync } from 'node:zlib';
import { REAL, check, cli, command, download, open, out, pick, tab, table } from './page.mjs';
import { assay } from './sums.projects.mjs';

/** The files inside a zip, by its own list of contents. */
function unzip(file) {
  const b = readFileSync(file), end = b.lastIndexOf(Buffer.from('PK\x05\x06')), files = {}; let at = b.readUInt32LE(end + 16);
  for (let i = 0; i < b.readUInt16LE(end + 10); i++) {
    const [how, size, n, x, c, from] = [b.readUInt16LE(at + 10), b.readUInt32LE(at + 20), b.readUInt16LE(at + 28), b.readUInt16LE(at + 30), b.readUInt16LE(at + 32), b.readUInt32LE(at + 42)], start = from + 30 + b.readUInt16LE(from + 26) + b.readUInt16LE(from + 28), body = b.subarray(start, start + size);
    files[b.toString('utf8', at + 46, at + 46 + n)] = (how ? inflateRawSync(body) : body).toString(); at += 46 + n + x + c;
  }
  return files;
}

check('a workbook leaves with formulas and their results', '', async (page) => {
  await open(page, assay()); await tab(page, 'Results');
  const parts = unzip(await download(page, () => pick(page, 'Export', /Excel workbook/), 'assay.xlsx')), sheets = Object.entries(parts).filter(([k]) => /worksheets/.test(k)).map(([, v]) => v).join('');
  // 61.3227 in one tablet, 98.1163% of its label: NumPy's numbers, beside the formulas that give them.
  assert.match(sheets, /<f>J7\*250\*50\/5\*305\.8\/612\.4<\/f><v>6\.1322/); assert.match(sheets, /<f>[^<]+<\/f><v>9\.8116/);
  const rows = table(await download(page, () => pick(page, 'Export', /One table/), 'assay.csv')).filter((r) => Object.keys(r).length && Object.values(r)[1] !== undefined);
  assert.equal(rows.length, 7);
  assert.ok(Object.values(rows[5]).some((v) => Math.abs(+v - 98.1163) < 1e-3), JSON.stringify(rows[5]));
});

check('a run leaves as an AIA file and comes back the same', '', async (page) => {
  await open(page, REAL); await page.waitForSelector('#chart');
  const file = await download(page, () => pick(page, 'Figure', /Save the run/), 'back.cdf');
  assert.equal(readFileSync(file).toString('latin1', 0, 3), 'CDF');
  const [a, b] = [REAL, file].map((f) => JSON.parse(cli('read', f, '--json')));
  for (const key of ['points', 'highest', 'lowest']) assert.equal(b.signals[0][key], a.signals[0][key], key);
  await download(page, () => command(page, 'Export this run as AIA'), 'again.cdf');
  assert.ok(readFileSync(`${out}/again.cdf`).equals(readFileSync(file)));
});

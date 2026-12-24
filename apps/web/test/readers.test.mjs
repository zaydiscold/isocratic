// Files as they come off instruments: opened by picker and by drop, and named in their own units.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { cpSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { crc32 } from 'node:zlib';
import { at, big, check, cli, download, open, out, pick, press, rows, save, tab, toast, trace } from './page.mjs';

const file = (name) => at(`crates/core/tests/fixtures/${name}`);
/** A saved table, with cells that hold commas in quotes. */
const table = (path) => { const [head, ...body] = readFileSync(path, 'utf8').replace(/^\ufeff/, '').trim().split('\r\n').map((l) => [...l.matchAll(/(?:^|,)(?:"((?:[^"]|"")*)"|([^,]*))/g)].map((m) => m[1] ?? m[2])); return body.map((r) => Object.fromEntries(head.map((h, i) => [h, r[i]]))); };
const everything = (page) => page.evaluate(() => {
  const own = [...document.querySelectorAll('#app *')].flatMap((n) => [n.title, n.placeholder, n.getAttribute('aria-label')]);
  return [document.querySelector('#app').innerText, ...own.filter(Boolean)].join('\n');
});
/** Lets files and folders fall on the page the way a browser hands them over. `tree` maps paths to files on disk. */
const drop = (page, tree) => page.evaluate((list) => {
  const top = {};
  for (const [path, data] of list) { const parts = path.split('/'), name = parts.pop(); let d = top; for (const p of parts) d = d[p] ??= {}; d[name] = new File([Uint8Array.from(atob(data), (c) => c.charCodeAt(0))], name); }
  const entry = (name, x) => (x instanceof File ? { isFile: true, name, file: (ok) => ok(x) } : { isFile: false, name, createReader: () => { let left = Object.entries(x).map(([n, y]) => entry(n, y)); return { readEntries: (ok) => { ok(left); left = []; } }; } });
  const e = new Event('drop', { cancelable: true, bubbles: true });
  e.dataTransfer = { items: Object.entries(top).map(([n, x]) => ({ webkitGetAsEntry: () => entry(n, x) })) };
  document.body.dispatchEvent(e);
}, Object.entries(tree).map(([path, from]) => [path, readFileSync(from).toString('base64')]));

check('a UNICORN run is in millilitres everywhere, and in minutes nowhere', '', async (page) => {
  await open(page, file('unicorn.zip'));
  await page.waitForSelector('#chart');
  // It starts on the UV at 280 nm, and the other detectors are a choice away.
  assert.deepEqual(await page.locator('.trace option').allInnerTexts(), ['UV 1_280', 'UV 2_295', 'Conc B', 'pH']);
  await page.locator('.table tbody tr').first().click();
  assert.equal(await big(page), '-12.227ml');
  const head = await page.locator('.table thead').innerText();
  assert.match(head, /Retention \(ml\)/); assert.match(head, /Area \(mAU × ml\)/);
  // 3.3915 mAU ml by UNICORN, which draws the baseline a little lower here.
  const area = +(await rows(page))[0].split('\t')[3];
  assert.ok(Math.abs(area / 3.3915 - 1) < 0.015, `${area}`);
  const facts = await page.locator('.info').innerText();
  assert.match(facts, /Area \(mAU × ml\)/); assert.match(facts, /Volumes count from the injection/);
  await page.locator('.table tbody tr', { hasText: '0.86' }).first().click();
  assert.match(await page.locator('.info').innerText(), /Fraction marks\s+Frac/);
  await page.locator('.table tbody tr').first().click();
  await press(page, 'Name this peak'); await page.keyboard.type('Pulse'); await page.keyboard.press('Enter');
  await page.locator('#chart').hover(); await page.locator('#chart').press('z');
  for (const name of ['Review', 'Sequence', 'Calibration', 'Results', 'Checks', 'Method', 'Audit trail']) {
    await tab(page, name);
    const words = (await everything(page)).match(/.*\b(min|minutes?)\b.*/gi) ?? [];
    assert.deepEqual(words, [], name);
  }
  await tab(page, 'Method');
  assert.match(await everything(page), /Start integrating at \(ml\)/);
  await tab(page, 'Results'); await press(page, 'Against the instrument');
  assert.match(await page.locator('.page').innerText(), /Retention \(ml\)/);
  const [peak] = table(await download(page, () => pick(page, 'Export', 'Every peak as CSV'), 'ml.csv'));
  assert.equal(peak['Counted in'], 'ml'); assert.equal(peak['Unit of area'], 'mAU × ml'); assert.ok(+peak['Retention (ml)'] < -12);
  await tab(page, 'Review');
  await press(page, 'Show all');
  const svg = readFileSync(await download(page, () => pick(page, 'Figure', 'Save as SVG'), 'ml.svg'), 'utf8');
  assert.match(svg, />ml</); assert.match(svg, />Injection</); assert.match(svg, />Frac</); assert.doesNotMatch(svg, />minutes</);
  await page.evaluate(() => { window.print = () => {}; });
  await press(page, 'Report'); await page.getByLabel('Every peak of every run').check(); await press(page, 'Continue');
  const paper = await page.locator('#report').evaluate((n) => n.textContent);
  assert.match(paper, /Retention \(ml\)/); assert.match(paper, /Narrowest peak \(ml\)/); assert.doesNotMatch(paper, /\bmin\b|\bminutes?\b/);
  // The command line says the same about the saved project.
  const said = JSON.parse(cli('process', await save(page, 'ml.isocratic'), '--json'));
  assert.equal(said.axis ?? said.measured_in, 'ml');
});

check('a LabSolutions file opens with its detectors, in minutes', '', async (page) => {
  await drop(page, { 'run.lcd': file('labsolutions.lcd') });
  await page.waitForSelector('#chart');
  assert.deepEqual(await page.locator('.trace option').allInnerTexts(), ['Detector A-Ch1, 260 nm', 'Detector A-Ch2, 210 nm', 'Detector B-Ch1']);
  await page.locator('.trace').selectOption('Detector A-Ch2, 210 nm');
  const tall = (await rows(page)).map((r) => r.split('\t')).sort((a, b) => +b[5].replace(',', '') - +a[5].replace(',', ''))[0];
  // LabSolutions prints 187.273 mV at 15.36 min for the top of this trace.
  assert.ok(Math.abs(+tall[1] - 15.36) < 0.01 && Math.abs(+tall[5] - 187.27) < 0.5, tall.join(' '));
  assert.match(await page.locator('.info').innerText(), /Shimadzu LabSolutions/);
});

check('the runs of a Chromeleon archive are chosen, saved once and come back', '', async (page) => {
  await open(page, file('chromeleon.cmbx'));
  const box = page.locator('.choice');
  assert.match(await box.innerText(), /holds 2 runs[\s\S]*1 more holds no signal/);
  await box.getByLabel('All of them').uncheck();
  await box.getByLabel(/50-fold/).check();
  await box.getByRole('button', { name: 'Open', exact: true }).click();
  await page.waitForSelector('#chart');
  assert.equal(await page.locator('.run').count(), 1);
  // The same file again brings the other one, and says the first is there already.
  await open(page, file('chromeleon.cmbx'));
  await box.getByRole('button', { name: 'Open', exact: true }).click();
  await page.waitForFunction(() => document.querySelectorAll('.run').length === 2);
  assert.match(await toast(page), /injection 3 is already open/);
  const saved = await save(page, 'sugars.isocratic'), text = JSON.parse(readFileSync(saved, 'utf8'));
  assert.deepEqual(text.runs.map((r) => [r.injection, !!r.data, r.data_from ?? null]), [[3, true, null], [2, false, 0]]);
  assert.match(cli('verify', saved), /intact|unbroken|true/i);
  await page.reload(); await page.waitForSelector('.start');
  await open(page, saved); await page.waitForSelector('#chart');
  assert.equal(await page.locator('.run').count(), 2);
  assert.equal(await page.locator('.toast').count() ? /Careful/.test(await toast(page)) : false, false);
});

check('a run folder brings its traces, and what else lies in it is named', '', async (page) => {
  const ch = file('chemstation/DAD1A.ch'), csv = file('chemstation/REPORT01.CSV');
  await drop(page, { 'day/ba_1.D/DAD1A.ch': ch, 'day/ba_1.D/REPORT01.CSV': csv, 'day/ba_1.D/MSD1.MS': csv, 'day/ba_1.D/RUN.LOG': csv, 'day/notes.pdf': csv });
  await page.waitForSelector('#chart');
  assert.equal(await page.locator('.run').count(), 1);
  assert.equal(await page.locator('.choice').count(), 0);
  assert.match(await page.locator('.info').innerText(), /also holds mass spectra, which are not shown/);
});

check('a folder is opened by the picker, and a peak table on its own is refused with a way out', '', async (page) => {
  const dir = join(out, 'week', 'ba_1.D'); mkdirSync(dir, { recursive: true });
  for (const f of ['DAD1A.ch', 'REPORT01.CSV']) cpSync(file(`chemstation/${f}`), join(dir, f));
  const [picker] = await Promise.all([page.waitForEvent('filechooser'), press(page, 'Open folder')]);
  await picker.setFiles(join(out, 'week'));
  await page.waitForSelector('#chart');
  assert.equal(await page.locator('.run').count(), 1);
  await open(page, file('chemstation/REPORT01.CSV'));
  await page.waitForSelector('.toast');
  assert.match(await toast(page), /peak table[\s\S]*\.ch/);
  assert.equal(await page.locator('.run').count(), 1);
});

check('runs counted in minutes and in millilitres are not mixed without a word', '', async (page) => {
  await open(page, [file('unicorn.zip'), trace('lc.csv', [[3, 100], [6, 50]])]);
  await page.waitForSelector('#chart');
  assert.match(await toast(page), /not measured along the same axis: 1 in min, 1 in ml/);
  await page.locator('.run', { hasText: 'Pulse' }).click();
  assert.match(await page.locator('.info').innerText(), /Measured in ml, while the method counts in min/);
  await press(page, 'Overlay');
  assert.match(await page.locator('.corner').innerText(), /1 counted in min, not drawn/);
  await page.locator('.run', { hasText: 'lc' }).click();
  assert.match(await page.locator('.corner').innerText(), /1 counted in ml, not drawn/);
  const list = table(await download(page, async () => { await tab(page, 'Results'); await pick(page, 'Export', 'Every peak as CSV'); }, 'both.csv'));
  assert.deepEqual([...new Set(list.map((r) => r['Counted in']))].sort(), ['min', 'ml']);
});

check('what was refused stays on the page until it was read', '', async (page) => {
  const pdf = join(out, 'report.pdf'); writeFileSync(pdf, '%PDF-1.7\n');
  await page.clock.install();
  await open(page, pdf);
  await page.waitForSelector('.toast');
  await page.clock.runFor(60000);
  assert.match(await toast(page), /report\.pdf: This is a PDF[\s\S]*AIA\/ANDI/);
  await page.locator('.toast').getByRole('button', { name: 'Close' }).click();
  assert.equal(await page.locator('.toast').count(), 0);
});

check('a Waters folder is one run, with its spectra, and its mass spectra are not even read', '', async (page) => {
  execFileSync('unzip', ['-qo', file('masslynx.zip'), '-d', out]);
  const home = join(out, 'masslynx.raw'), of = (name) => join(home, name), masses = join(out, 'masses.dat'), functions = join(out, 'functions.inf');
  // Function 1 is the diode array, function 2 says that it is a mass spectrometer.
  writeFileSync(functions, Uint8Array.from({ length: 832 }, (_, i) => (i === 0 ? 0x0c : 0))); writeFileSync(masses, new Uint8Array(5000).fill(7));
  await page.evaluate(() => { const read = File.prototype.arrayBuffer; window.seen = []; File.prototype.arrayBuffer = function () { window.seen.push(this.name); return read.call(this); }; });
  await drop(page, { 'day/tea.raw/_FUNC001.DAT': of('_FUNC001.DAT'), 'day/tea.raw/_FUNC001.IDX': of('_FUNC001.IDX'), 'day/tea.raw/_FUNCTNS.INF': functions, 'day/tea.raw/_FUNC002.DAT': masses, 'day/tea.raw/_FUNC002.IDX': masses, 'day/tea.raw/_extern.inf': masses });
  await page.waitForSelector('#chart');
  assert.equal(await page.locator('.run').count(), 1);
  assert.match(await page.locator('.info').innerText(), /also holds mass spectra, which are not shown/);
  assert.deepEqual([...new Set(await page.evaluate(() => window.seen))].sort(), ['_FUNC001.DAT', '_FUNC001.IDX', '_FUNCTNS.INF']);
  await tab(page, 'Spectra'); await page.locator('#wave-box').fill('283'); await page.keyboard.press('Enter');
  assert.equal(await page.locator('#wave').getAttribute('aria-valuenow'), '283.21');
  const project = await save(page, 'waters.isocratic');
  assert.match(cli('verify', project), /intact: yes/);
  // The page and the terminal give the same folder the same fingerprint.
  cpSync(functions, of('_FUNCTNS.INF'));
  assert.equal(JSON.parse(readFileSync(project)).runs[0].sha256, JSON.parse(cli('read', home, '--json')).sha256);
  await page.reload(); await page.waitForSelector('.start'); await open(page, project); await page.waitForSelector('#chart');
  assert.match(await page.locator('.run').innerText(), /tea/);
});

/** A workbook the way Excel lays it out, with nothing packed. `sheets` maps each name to its rows. */
function workbook(name, sheets) {
  const cell = (v) => (typeof v === 'number' ? `<c><v>${v}</v></c>` : `<c t="inlineStr"><is><t>${v}</t></is></c>`), all = Object.entries(sheets), each = (f) => all.map(([n, rows], i) => f(i + 1, n, rows)).join('');
  const parts = [['xl/workbook.xml', `<workbook><sheets>${each((i, n) => `<sheet name="${n}" sheetId="${i}" r:id="r${i}"/>`)}</sheets></workbook>`], ['xl/_rels/workbook.xml.rels', `<Relationships>${each((i) => `<Relationship Id="r${i}" Target="worksheets/sheet${i}.xml"/>`)}</Relationships>`],
    ...all.map(([, rows], i) => [`xl/worksheets/sheet${i + 1}.xml`, `<worksheet><sheetData>${rows.map((r) => `<row>${r.map(cell).join('')}</row>`).join('')}</sheetData></worksheet>`])];
  const files = [], list = [];
  let at = 0;
  for (const [n, text] of parts) {
    const body = Buffer.from(text), about = Buffer.alloc(26);
    about.writeUInt16LE(20, 0); about.writeUInt32LE(crc32(body), 10); about.writeUInt32LE(body.length, 14); about.writeUInt32LE(body.length, 18); about.writeUInt16LE(n.length, 22);
    const place = Buffer.alloc(14); place.writeUInt32LE(at, 10);
    files.push(Buffer.from('PK\x03\x04'), about, Buffer.from(n), body);
    list.push(Buffer.from('PK\x01\x02\x14\x00'), about, place, Buffer.from(n));
    at += 30 + n.length + body.length;
  }
  const end = Buffer.alloc(22); end.write('PK\x05\x06'); end.writeUInt16LE(parts.length, 8); end.writeUInt16LE(parts.length, 10); end.writeUInt32LE(Buffer.concat(list).length, 12); end.writeUInt32LE(at, 16);
  const path = join(out, name); writeFileSync(path, Buffer.concat([...files, ...list, end])); return path;
}

check('a workbook opens as one run for each sheet, and is passed over beside the runs of a folder', '', async (page) => {
  const rows = (c) => [['Time (min)', 'mAU'], ...Array.from({ length: 900 }, (_, i) => [i / 100, 60 * Math.exp(-0.5 * ((i / 100 - c) / 0.05) ** 2)])];
  const book = workbook('week.xlsx', { Notes: [['Column 4.6 x 150']], 'Tea 1': rows(3), 'Tea 2': rows(4) });
  await open(page, book);
  const box = page.locator('.choice');
  assert.match(await box.innerText(), /week\.xlsx holds 2 runs[\s\S]*Tea 1[\s\S]*Tea 2/);
  await box.getByRole('button', { name: 'Open', exact: true }).click();
  await page.locator('.run').nth(1).waitFor();
  assert.deepEqual((await page.locator('.run .name').allInnerTexts()).map((n) => n.trim()), ['Tea 1', 'Tea 2']);
  await page.locator('.run').nth(1).click();
  await page.locator('.table tbody tr').first().click();
  assert.equal(await big(page), '4.000min');
  await page.reload(); await page.waitForSelector('.start');
  await drop(page, { 'day/a.csv': trace('a.csv', [[2, 80]]), 'day/week.xlsx': book });
  await page.waitForSelector('#chart');
  assert.equal(await page.locator('.run').count(), 1);
});

check('a table from OpenChrom opens on its signal, not on its empty column', '', async (page) => {
  const path = join(out, 'tea.csv');
  writeFileSync(path, `RT(milliseconds),RT(minutes) - NOT USED BY IMPORT,RI,TIC\n${Array.from({ length: 1200 }, (_, i) => `${i * 500},${(i / 120).toFixed(6)},0.0,${(1e5 * Math.exp(-0.5 * ((i / 120 - 5) / 0.05) ** 2)).toFixed(3)}`).join('\n')}\n`);
  await open(page, path);
  await page.waitForSelector('#chart');
  assert.equal((await rows(page)).length, 1);
  await page.locator('.table tbody tr').first().click();
  assert.equal(await big(page), '5.000min');
});

check('a Waters folder with nothing to show gets one word, not one for every file in it', '', async (page) => {
  const csv = file('chemstation/REPORT01.CSV');
  await drop(page, { 'day/tea.raw/_CHRO001.DAT': csv, 'day/tea.raw/_HEADER.TXT': csv, 'day/tea.raw/_FUNC001.DAT': csv, 'day/tea.raw/_extern.inf': csv });
  await page.waitForSelector('.toast');
  assert.match(await toast(page), /^tea\.raw: nothing in this run can be read: Channel 1 \(it is not laid out as expected\)/);
});

check('ninety runs leave room for the chart, and a click finds the right one', '', async (page) => {
  await open(page, Array.from({ length: 90 }, (_, i) => trace(`Tea ${i + 1}.csv`, [[2 + i / 100, 80]])));
  await page.waitForSelector('#chart');
  await page.locator('.run').nth(89).waitFor();
  const map = await page.locator('#map').boundingBox(), chart = await page.locator('#chart').boundingBox();
  assert.ok(map.height <= 220 && chart.height >= 180, `map ${map.height}, chart ${chart.height}`);
  await page.mouse.click(map.x + map.width / 2, map.y + 14 + (map.height - 14) * 59.5 / 90);
  assert.equal(await page.locator('.run[aria-current=true] .name').innerText(), 'Tea 60');
}, { width: 1366, height: 768 });

check('Results says what is missing when no run is a standard', '', async (page) => {
  await open(page, [trace('Tea A.csv', [[3, 100]]), trace('Tea B.csv', [[3, 60]])]);
  await page.waitForSelector('#chart');
  await page.locator('.peaks tbody tr, .grid tbody tr, table tbody tr').first().click();
  await press(page, 'Name this peak'); await page.keyboard.type('Theanine'); await page.keyboard.press('Enter');
  await tab(page, 'Results');
  assert.match(await page.locator('.page').innerText(), /No amounts yet\. They need at least one standard/);
  await press(page, 'Go to Sequence');
  assert.match(await page.locator('.bar h1').innerText(), /Sequence/);
});

check('a broken archive says so and leaves the page as it was', '', async (page) => {
  const b = readFileSync(file('unicorn.zip')), half = join(out, 'half.zip'); writeFileSync(half, b.subarray(0, b.length / 2));
  await open(page, half);
  await page.waitForSelector('.toast');
  assert.match(await toast(page), /half\.zip: .*(damaged|missing)/);
  assert.equal(await page.locator('.start').count(), 1);
});

check('an OpenLab result folder opens the runs inside', '', async (page) => {
  const dx = file('openlab.dx'), other = file('README.md');
  await drop(page, { 'day.sirslt/one.dx': dx, 'day.sirslt/day.acaml': other, 'day.sirslt/day.rx': other, 'day.sirslt/._one.dx': other });
  await page.waitForSelector('#chart');
  assert.equal(await page.locator('.choice').count(), 0);
  const said = await page.locator('.info').innerText();
  assert.match(said, /Agilent OpenLab/); assert.match(said, /spectra in this file could not be read/);
});

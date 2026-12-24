// What every browser test needs: the finished page, a fresh one per check, and a person's moves.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';

export const at = (path) => fileURLToPath(new URL(`../../../${path}`, import.meta.url));
// Exit code 3 means that it ran and some checks of the sequence failed, which is an answer like any other.
export const cli = (...args) => { try { return execFileSync(at('target/release/isocratic'), args, { maxBuffer: 1e9 }).toString(); } catch (e) { if (e.status !== 3) throw e; return e.stdout.toString(); } };
// The page to test. Somebody building in a shared folder can point at their own.
const PAGE = process.env.ISOCRATIC_PAGE ?? at('dist/isocratic.html');
export const out = mkdtempSync(join(tmpdir(), 'isocratic-'));
export const REAL = at('crates/core/tests/fixtures/agilent_hplc.cdf');
let browser;
before(async () => { browser = await chromium.launch(); });
after(() => browser.close());

/** Runs one check on a fresh page and fails it if the page reported any error. `first` runs in the page before its own script. */
export function check(name, hash, run, viewport = { width: 1440, height: 900 }, first) {
  test(name, async () => {
    const context = await browser.newContext({ viewport, acceptDownloads: true }), page = await context.newPage(), errors = [];
    page.setDefaultTimeout(8000);
    if (first) await context.addInitScript(first);
    page.on('pageerror', (e) => errors.push(e.message));
    page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
    await page.goto(`file://${PAGE}${hash}`);
    await page.waitForSelector(hash ? '#chart' : '.start');
    await run(page);
    assert.deepEqual(errors, []);
    await context.close();
  });
}
export const press = (page, name) => page.getByRole('button', { name, exact: true }).first().click();
export const tab = (page, name) => page.getByRole('navigation').getByRole('button', { name }).click();
export const pick = async (page, label, choice) => { await press(page, label); await page.getByRole('menuitem', { name: choice }).click(); };
export const command = async (page, text) => { await page.keyboard.press('ControlOrMeta+k'); await page.keyboard.type(text); await page.keyboard.press('Enter'); };
export const undo = (page) => page.keyboard.press('ControlOrMeta+z');
export const big = (page) => page.locator('.big').innerText();
export const rows = (page) => page.locator('.table tbody tr').allInnerTexts();
export const toast = (page) => page.locator('.toast').innerText();
export const cell = (page, column, row) => page.getByLabel(`${column}, row ${row}`, { exact: true });
export const type = async (box, text) => { await box.fill(text); await box.press('Tab'); };
export async function open(page, files) { const [picker] = await Promise.all([page.waitForEvent('filechooser'), press(page, (await page.locator('.start').count()) ? 'Open files' : 'Open')]); await picker.setFiles(files); }
export async function download(page, act, name) { const [d] = await Promise.all([page.waitForEvent('download'), act()]); const file = join(out, name); await d.saveAs(file); return file; }
export const save = (page, name) => download(page, () => press(page, 'Save'), name);
/** A result as the Results page shows it: one row of the table, by sample. */
export const amounts = async (page, sample) => { await tab(page, 'Results'); return page.locator('.page tbody tr', { hasText: sample }).first().locator('td').allInnerTexts(); };
export const table = (file) => { const [head, ...body] = readFileSync(file, 'utf8').replace(/^\ufeff/, '').split('\r\n').map((l) => [...l.matchAll(/(?:^|,)(?:"((?:[^"]|"")*)"|([^,]*))/g)].map((m) => (m[1] === undefined ? m[2] : m[1].replaceAll('""', '"')))); return body.map((r) => Object.fromEntries(head.map((h, i) => [h, r[i]]))); };

/** Where a time falls on the chart, in page pixels. The demo runs for just under 12 minutes. */
export async function ruler(page) {
  const box = await page.locator('#chart').boundingBox(), left = 58, right = 14;
  return { box, x: (t) => box.x + left + (t / 11.996) * (box.width - left - right) };
}
/** Writes a run as text: bells of [time, height] in a little noise, five points a second. */
export function trace(name, peaks, head = 'Time (min),mAU', scale = 1) {
  let r = 7, text = `${head}\n`;
  for (let i = 0; i < 3000; i++) { const t = i / 300; r = (r * 48271) % 2147483647; text += `${(t * scale).toFixed(5)},${(peaks.reduce((v, [c, h]) => v + h * Math.exp(-0.5 * ((t - c) / 0.05) ** 2), 0) + (r / 2147483647 - 0.5) * 0.02).toFixed(5)}\n`; }
  const file = join(out, name); writeFileSync(file, text); return file;
}
/** The same trace the way Agilent software keeps it: a .ch file of layout 179, plain doubles after a header. */
export function chFile(path, peaks) {
  const values = readFileSync(trace('as text.csv', peaks), 'utf8').trim().split('\n').slice(1).map((l) => +l.split(',')[1]);
  const b = Buffer.alloc(0x1800 + values.length * 8), wide = (at, s) => { b[at] = s.length; b.write(s, at + 1, 'utf16le'); };
  b[0] = 3; b.write('179', 1); b.writeInt32BE(13, 0x108); b.writeUInt32BE(b.length >> 9, 0x116);
  b.writeFloatBE(0, 0x11a); b.writeFloatBE((values.length - 1) / 300 * 60000, 0x11e);
  wide(0x104c, 'mAU'); wide(0x1075, 'DAD1A, Sig=254'); b.writeDoubleBE(0, 0x1274); b.writeDoubleBE(1, 0x127c);
  values.forEach((v, i) => b.writeDoubleLE(v, 0x1800 + i * 8));
  writeFileSync(path, b); return path;
}
/** Writes a run as text without any noise: bells of [time, area in signal x seconds]. */
export function areas(name, peaks) {
  let text = 'Time (min),Signal (mAU)\n';
  for (let i = 0; i <= 2000; i++) { const t = i * 0.005; text += `${t.toFixed(4)},${peaks.reduce((v, [c, a]) => v + (a / (0.05 * Math.sqrt(2 * Math.PI) * 60)) * Math.exp(-0.5 * ((t - c) / 0.05) ** 2), 0).toFixed(9)}\n`; }
  const file = join(out, name); writeFileSync(file, text); return file;
}
/** A project made as a person would by hand, then packed with its files by the command line. `runs` are [file, peaks, settings]. */
let packs = 0;
export function project(name, method, runs) {
  const plan = join(out, `${name} ${++packs}.json`), packed = plan.replace(/json$/, 'isocratic');
  writeFileSync(plan, JSON.stringify({ format: 'isocratic-project', version: 1, name, method, runs: runs.map(([file, peaks, more]) => ({ ...more, file: areas(file, peaks) })) }));
  cli('save', plan, packed);
  return packed;
}

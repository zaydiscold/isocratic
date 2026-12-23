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
    await page.goto(`file://${at('dist/isocratic.html')}${hash}`);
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
export const table = (file) => { const [head, ...body] = readFileSync(file, 'utf8').replace(/^\ufeff/, '').split('\r\n').map((l) => l.split(',')); return body.map((r) => Object.fromEntries(head.map((h, i) => [h, r[i]]))); };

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

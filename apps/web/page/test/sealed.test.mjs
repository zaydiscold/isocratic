// A project saved on the command line opens in the page without a false alarm, one of 1.0 too, and a changed one with a true one.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { check, open, out, tab } from './page.mjs';

const CLI = join(import.meta.dirname, '../../../../..', 'target/bin/isocratic');
const hash = (text) => createHash('sha256').update(text).digest('hex');
const demo = () => { const file = join(out, 'from the shell.isocratic'); rmSync(file, { force: true }); execFileSync(CLI, ['save', 'demo', file]); return readFileSync(file, 'utf8'); };
/** The same as 1.0 wrote it: whole numbers with a point, and sealed like that. */
const older = (text) => {
  const written = text.replace(/"amount":(\d+)([,}])/g, '"amount":$1.0$2'); assert.notEqual(written, text);
  const method = written.slice(written.indexOf('"method":'), written.indexOf(',"name":')), runs = written.slice(written.indexOf('"runs":'), written.indexOf(',"trail":'));
  const { entry, previous } = JSON.parse(text).trail[0]; entry.contents = hash(`{${method},${runs}}`);
  return `${written.slice(0, written.indexOf('"trail":'))}"trail":${JSON.stringify([{ entry, hash: hash(`${previous}\n${JSON.stringify(entry)}`), previous }])},"version":1}`;
};
const alarm = async (page, name, text) => {
  const file = join(out, `${name}.isocratic`); writeFileSync(file, text); await open(page, [file]); await page.waitForSelector('#chart');
  await tab(page, 'Audit trail'); return (await page.locator('.page').innerText()).includes('Opened with a problem');
};

check('a project of the command line opens as nobody changed it', '', async (page) => assert.equal(await alarm(page, 'new', demo()), false));
check('one that 1.0 saved does too', '', async (page) => {
  const text = older(demo()), file = join(out, 'old.isocratic'); writeFileSync(file, text); assert.match(execFileSync(CLI, ['verify', file], { encoding: 'utf8' }), /intact: yes/);
  assert.equal(await alarm(page, 'old', text), false);
});
check('a changed amount is still found', '', async (page) => assert.equal(await alarm(page, 'changed', demo().replace(/"amount":25(\.0)?\b/, '"amount":26')), true));

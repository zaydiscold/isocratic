// What happens to open work when the engine dies on a file: it runs out of memory, or fails.
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { REAL, amounts, at, check, cli, command, open, out, rows, save, tab, toast, trace, undo } from './page.mjs';

/** Lets the engine die for good on every file with "trap" in its name, the way a real one does: from then on it answers nothing. */
const mortal = () => {
  const real = WebAssembly.instantiate; window.died = 0;
  WebAssembly.instantiate = async (...given) => {
    const made = await real(...given), own = (made.instance ?? made).exports; let dead = false;
    const stop = () => { throw new WebAssembly.RuntimeError('unreachable'); };
    const exports = { ...own, iso_alloc: (n) => (dead ? stop() : own.iso_alloc(n)), iso_call: (...p) => {
      if (!dead && /"op":"open".*"name":"[^"]*trap/.test(new TextDecoder().decode(new Uint8Array(own.memory.buffer, p[0], p[1])))) { dead = true; window.died++; }
      return dead ? stop() : own.iso_call(...p);
    } };
    return made.instance ? { module: made.module, instance: { exports } } : { exports };
  };
};
const wide = { width: 1440, height: 900 };
const bad = (name) => { const file = join(out, name); writeFileSync(file, 'x'); return file; };

check('an engine that dies on a file takes nothing with it', '#demo', async (page) => {
  const good = trace('good.csv', [[3, 40]]), spectra = at('crates/core/tests/fixtures/spectra.uv');
  await open(page, [REAL]); await open(page, [spectra]);
  // One run is taken out, so that the numbers of the runs have a gap.
  await open(page, [trace('gone.csv', [[5, 9]])]);
  await page.locator('.run', { hasText: 'gone' }).click();
  await command(page, 'Remove run');
  const before = [await page.locator('.run').allInnerTexts(), await amounts(page, 'Filter coffee')];
  for (const name of ['trap 1.csv', 'trap 2.csv']) {
    await open(page, [bad(name)]);
    await page.waitForFunction((n) => document.querySelector('.toast')?.innerText.includes(n), name);
    assert.match(await toast(page), /could not be read.*Everything else that is open is unchanged/s);
    assert.doesNotMatch(await toast(page), /unreachable/);
  }
  assert.equal(await page.evaluate(() => window.died), 2);
  assert.deepEqual([await page.locator('.run').allInnerTexts(), await amounts(page, 'Filter coffee')], before);
  // Saved, and sound when somebody else opens it.
  const saved = await save(page, 'after.isocratic');
  assert.match(cli('verify', saved), /unchanged|sound|intact|matches/i);
  // A good file beside a bad one opens, and the run that was taken out comes back.
  await open(page, [bad('trap 3.csv'), good]);
  await page.locator('.run', { hasText: 'good' }).click();
  await tab(page, 'Review');
  assert.ok((await rows(page)).some((r) => r.includes('3.000')), String(await rows(page)));
  await undo(page); await undo(page);
  await page.locator('.run', { hasText: 'gone' }).click();
  assert.ok((await rows(page)).some((r) => r.includes('5.000')), String(await rows(page)));
}, wide, mortal);

// The Audit trail page: every change made by hand with its reason, one reason for several, the review and whether it
// still stands. The command line program reads the same reasons out of the saved file, and what it wrote the page reads.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { at, check, open, press, save, tab, undo } from './test/page.mjs';
import { compounds, iso, pack, parsed, place, someRuns, traceFile } from './methodfile.mjs';

const WIDE = { width: 1440, height: 1000 }, method = { compounds: compounds(), calibration: { curve: 'linear', weight: 'none', unit: 'mg/L' } };
const EDITS = { 1: { edits: [{ kind: 'set', start_min: 1.8, end_min: 2.2 }, { kind: 'split', at_min: 3 }] }, 4: { edits: [{ kind: 'integrate', start_min: 2.8, end_min: 3.2, method: 'valley' }] }, 5: { skip: ['C'] } };
const edited = () => someRuns().map((r, i) => ({ ...r, ...EDITS[i] }));
/** Packed once and again, so that the file has a trail from the start and opens without a remark. */
let count = 0;
const again = (file, ...more) => { const to = join(place, `kept ${++count}.isocratic`); iso('save', file, to, ...more); return to; };
const project = (runs = edited(), more = {}) => again(pack(method, runs, more));
const listed = (file) => JSON.parse(iso('reasons', file, '--json'));
const start = async (page, file) => { await open(page, file); await page.waitForSelector('#chart'); await tab(page, 'Audit trail'); await page.waitForSelector('.r-part'); };
const part = (page) => page.locator('.r-part');
const row = (page, words) => page.locator('.r-list tbody tr', { hasText: words });
const reason = (page, run, words) => page.getByLabel(`Reason for ${run}, ${words}`, { exact: true });
const type = async (box, text) => { await box.fill(text); await box.press('Tab'); };
const waiting = async (page) => Number((await page.locator('nav [aria-current=page]').innerText()).replace(/\D/g, '') || 0);
const last = (file) => parsed(file).trail.map((t) => t.entry);

check('reasons: one, one for the marked, one for the rest, a review, saved and read by the command line', '', async (page) => {
  await start(page, project());
  assert.equal(await waiting(page), 4);
  assert.match(await part(page).innerText(), /4 changes by hand, 4 without a reason\.[^]*A review is possible once every change by hand has a reason\. 4 have none\.[^]*It is not an electronic signature\./);
  assert.equal(await part(page).getByRole('button', { name: 'Review', exact: true }).count(), 0, 'a review is offered while a reason is missing');
  assert.deepEqual(await page.locator('.r-list tbody .link').allInnerTexts(), ['One peak from 1.8 to 2.2 min', 'A peak cut at 3.0 min', 'Integrated from 2.8 to 3.2 min (valley)', 'C left out']);

  await type(reason(page, 'Std 1', 'one peak from 1.8 to 2.2 min'), 'carryover from the wash');
  assert.equal(await waiting(page), 3);
  assert.match(await row(page, 'One peak from 1.8').innerText(), /Analyst/);
  // Two marked, and the reason goes to these two.
  await page.getByLabel('Mark Std 1, a peak cut at 3.0 min').check(); await page.getByLabel('Mark Milk, C left out').check();
  await page.getByLabel('One reason for the 2 marked').fill('seen in the blank too'); await press(page, 'Give this reason');
  assert.equal(await waiting(page), 1);
  assert.equal(await page.locator('.r-list tbody input:checked').count(), 0, 'the marks stay after they were used');
  await press(page, 'Give this reason'); assert.match(await page.locator('.toast').last().innerText(), /Write the reason first/);
  await page.locator('#reason-all').fill('a shoulder'); await press(page, 'Give this reason');
  assert.equal(await waiting(page), 0); assert.equal(await page.locator('#reason-all').count(), 0);
  assert.match(await part(page).innerText(), /4 changes by hand, each with a reason\./);
  // A second reason takes the place of the first. An emptied box takes nothing back.
  await type(reason(page, 'Milk', 'C left out'), 'not in this sample');
  await type(reason(page, 'Milk', 'C left out'), ''); assert.match(await page.locator('.toast').last().innerText(), /A reason stays in the trail/);

  await page.locator('#reason-note').fill('all runs seen'); await part(page).getByRole('button', { name: 'Review' }).click();
  assert.match(await part(page).innerText(), /Reviewed by Analyst, .*: all runs seen\s+It stands/);
  const file = await save(page, 'reasons.isocratic'), said = listed(file);
  assert.deepEqual(said.changes.map((c) => [c.run, c.reason, c.who, c.by_agent]), [[2, 'carryover from the wash', 'Analyst', false], [2, 'seen in the blank too', 'Analyst', false], [5, 'a shoulder', 'Analyst', false], [6, 'not in this sample', 'Analyst', false]]);
  assert.deepEqual([said.missing, said.review.who, said.review.detail, said.review.current], [0, 'Analyst', 'all runs seen', true]);
  assert.match(iso('verify', file), /intact: yes/);
  assert.equal(last(file).filter((e) => e.action === 'Give reason').length, 4);

  // Opened again, all of it is there, and it goes on.
  await page.reload(); await page.waitForSelector('.start'); await start(page, file);
  assert.equal(await waiting(page), 0);
  assert.equal(await reason(page, 'Tea', 'integrated from 2.8 to 3.2 min (valley)').inputValue(), 'a shoulder');
  assert.match(await part(page).innerText(), /all runs seen\s+It stands/);
  // The method changes, and it no longer stands. Taken back, it does.
  await tab(page, 'Method'); await type(page.getByLabel('Void time (min)', { exact: true }).first(), '0.7'); await tab(page, 'Audit trail');
  assert.match(await part(page).innerText(), /It no longer stands: the method or the runs were changed since\./);
  await undo(page); await page.waitForFunction(() => document.querySelector('.r-part').innerText.includes('It stands'));
  // So does a run.
  await tab(page, 'Sequence'); await type(page.getByLabel('Dilution, row 5', { exact: true }), '2'); await tab(page, 'Audit trail');
  assert.match(await part(page).innerText(), /It no longer stands/);
  assert.equal(listed(await save(page, 'moved on.isocratic')).review.current, false);
}, WIDE);

check('reasons: what the command line gave is read here, and a review stands in a page that wrote the project out in full', '', async (page) => {
  const file = project(edited(), {}), kept = again(file, '--reason', '2.1: carryover', '--reason', '2.2: noise', '--reason', '5.1: a shoulder', '--reason', '6.1: not there', '--review', 'seen');
  await start(page, kept);
  assert.equal(await page.locator('.toast', { hasText: 'Careful' }).count(), 0);
  assert.equal(await waiting(page), 0);
  assert.match(await part(page).innerText(), /Reviewed by command line, .*: seen\s+It stands/);
  const saved = await save(page, 'from the command line.isocratic');
  assert.deepEqual(listed(saved).changes.map((c) => c.reason), ['carryover', 'noise', 'a shoulder', 'not there']);
  assert.equal(listed(saved).review.current, true);
}, WIDE);

check('reasons: an agent shows as one', '', async (page) => {
  const from = project([{ ...someRuns()[4], edits: EDITS[4].edits }]), to = 'by an agent.isocratic';
  const asks = [{ id: 1, method: 'initialize', params: { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'Ada', version: '1' } } }, { method: 'notifications/initialized' },
    { id: 2, method: 'tools/call', params: { name: 'save_project', arguments: { project_file: from, save_as: join(place, to), for_person: 'Ada', review: 'looked at', reasons: [{ run: 1, change: 1, reason: 'ghost' }] } } }];
  execFileSync(join(process.env.ISOCRATIC_CLI_DIR ?? at('../bin'), 'isocratic'), ['mcp'], { cwd: place, input: asks.map((a) => `${JSON.stringify({ jsonrpc: '2.0', ...a })}\n`).join('') });
  await start(page, join(place, to));
  assert.match(await row(page, 'Integrated').innerText(), /, by an agent/); assert.match(await part(page).innerText(), /Reviewed by .*, by an agent, .*: looked at/);
  // A person gives another reason, and it is a person's.
  await type(reason(page, 'Tea', 'integrated from 2.8 to 3.2 min (valley)'), 'a shoulder'); assert.doesNotMatch(await row(page, 'Integrated').innerText(), /agent/);
}, WIDE);

check('reasons: a rule is its own reason, and a click leads to the peak', '', async (page) => {
  await start(page, project(edited(), { rules: [{ kind: 'set', start_min: 4.8, end_min: 5.2 }] }));
  const ruled = row(page, 'Made by rule 1, which is its reason');
  assert.ok(await ruled.count() >= 5); assert.equal(await ruled.locator('input').count(), 0); assert.equal(await waiting(page), 4);
  await page.locator('.r-list .link', { hasText: 'Integrated from 2.8' }).click();
  assert.equal(await page.locator('nav [aria-current=page]').innerText(), 'Review');
  assert.match(await page.locator('.run[aria-current=true]').innerText(), /Tea/);
  assert.match(await page.locator('.table tr[aria-selected=true]').innerText(), /\bB\b/);
}, WIDE);

const PRINTED = async (page) => { await page.evaluate(() => { window.print = () => {}; }); await press(page, 'Report'); await press(page, 'Continue'); return page.locator('#report').innerHTML(); };
const plain = (html) => html.replace(/<h1>[^<]*<\/h1>/, '').replace(/Printed [^<]*? by /, '').replace(/Audit trail: \d+ entries, last seal \w+\./, '');
check('reasons: the report shows them and the review, and is as it was without', '', async (page) => {
  const file = project(), kept = again(file, '--reason', '2.1: <b>carryover</b>', '--reason', '2.2: noise', '--reason', '5.1: a shoulder', '--reason', '6.1: not there', '--review', 'seen');
  await start(page, file); const without = await PRINTED(page);
  assert.doesNotMatch(without, /Changes made by hand|Reviewed by/);
  await page.reload(); await page.waitForSelector('.start'); await start(page, kept); const html = await PRINTED(page), from = html.indexOf('<div class="gap"><h2>Changes made by hand</h2>');
  assert.ok(from > 0); assert.match(html, /&lt;b&gt;carryover&lt;\/b&gt;[^]*Reviewed by command line, [^<]*: seen\. It stands: [^<]*It is not an electronic signature\./);
  const end = html.indexOf('</div>', html.indexOf('<h2>Review</h2>')) + 6;
  assert.equal(plain(html.slice(0, from) + html.slice(end)), plain(without), 'the rest of the report changed');
  // The page to print of the command line, with the same words.
  const print = (f) => { const to = join(place, `print ${++count}.html`); iso('printout', f, to); return readFileSync(to, 'utf8'); };
  const cut = (h) => h.replace(/<section id="by-hand">[^]*?<\/section>/, '');
  const paper = print(kept); assert.match(paper, /<h2>Changes made by hand<\/h2>[^]*&lt;b&gt;carryover&lt;\/b&gt;[^]*<h2>Review<\/h2><p>Reviewed by command line, [^<]*: seen\. It stands/);
  assert.equal(print(file).includes('by-hand'), false); assert.equal(cut(paper), print(file));
}, WIDE);

const HOSTILE = ['<img src=x onerror=alert(1)>', '"quoted" and \'single\'', '\u202eback to front\u200f', '=HYPERLINK("http://example.invalid")', 'ä'.repeat(1000)];
check('reasons marks: hostile reasons are text, and too long a one is refused in words', '', async (page) => {
  await start(page, project([{ ...someRuns()[4], sample: '<b>Tea</b>', edits: EDITS[4].edits }]));
  const box = page.locator('.r-list tbody input:not([type=checkbox])');
  for (const text of HOSTILE) { await type(box, text); assert.equal(await box.inputValue(), text); }
  await type(box, 'x'.repeat(10000)); assert.match(await page.locator('.toast').last().innerText(), /A reason takes at most 2000 letters/);
  await page.locator('#reason-note').fill(HOSTILE[0]); await part(page).getByRole('button', { name: 'Review' }).click();
  assert.equal(await page.locator('.r-part img, .r-part b').count(), 0);
  const file = await save(page, 'hostile.isocratic'), all = last(file).filter((e) => e.action === 'Give reason').map((e) => e.reasons[0].reason);
  assert.deepEqual(all, HOSTILE); assert.match(iso('verify', file), /intact: yes/);
}, WIDE);

check('reasons marks: 200 changes over 60 runs open within 100 ms, and one reason for all is one action', '', async (page) => {
  const runs = Array.from({ length: 60 }, (_, i) => ({ file: traceFile(`run ${i}.csv`, [[2, 100 + i], [3, 60], [4, 80], [5, 30]]), sample: `Sample ${i}`, edits: [2, 3, 4, 5].slice(0, i < 20 ? 4 : 3).map((t) => ({ kind: 'set', start_min: t - 0.2, end_min: t + 0.2 })) }));
  await start(page, project(runs)); assert.equal(await waiting(page), 200);
  const time = () => page.evaluate(async () => {
    const go = (w) => [...document.querySelectorAll('nav button')].find((b) => b.innerText.trim().startsWith(w)).click(), all = [];
    for (let i = 0; i < 5; i++) { go('Method'); await new Promise((r) => setTimeout(r, 60)); const t = performance.now(); go('Audit'); document.body.getBoundingClientRect(); all.push(performance.now() - t); }
    return all.sort((a, b) => a - b)[2];
  });
  const before = await time(); await page.locator('#reason-all').fill('the baseline drifts'); await press(page, 'Give this reason');
  assert.equal(await waiting(page), 0); const after = await time();
  console.log(`# Audit trail with 200 changes opens in ${before.toFixed(0)} ms, with their reasons in ${after.toFixed(0)} ms`);
  assert.ok(Math.max(before, after) < (process.env.CI ? 400 : 100), `${before} and ${after} ms`);
  const file = await save(page, 'many.isocratic'); assert.deepEqual([listed(file).missing, last(file).filter((e) => e.action === 'Give reason').length], [0, 1]);
}, WIDE);

check('reasons marks: by the keyboard alone, and every control has a name', '', async (page) => {
  await start(page, project());
  const unnamed = await page.locator('.r-part').evaluate((root) => [...root.querySelectorAll('input, button, select')].filter((e) => !(e.getAttribute('aria-label') || e.innerText.trim())).length);
  assert.equal(unnamed, 0);
  await page.locator('#who').focus(); const to = async (id) => { for (let i = 0; i < 40; i++) { await page.keyboard.press('Tab'); if (await page.evaluate((s) => document.activeElement.matches(s), id)) return; } assert.fail(`no way to ${id} by Tab`); };
  await to('.r-list th input'); await page.keyboard.press('Space'); assert.equal(await page.locator('.r-list tbody input:checked').count(), 4);
  await to('#reason-all'); await page.keyboard.type('drift'); await to('.r-line button'); await page.keyboard.press('Enter'); assert.equal(await waiting(page), 0);
  await to('#reason-note'); await page.keyboard.type('seen'); await to('.r-line button'); await page.keyboard.press('Enter');
  assert.match(await part(page).innerText(), /: seen\s+It stands/);
}, WIDE);

check('sequence: a repeat group, a block and a recovery are begun for the marked runs', '', async (page) => {
  const plan = someRuns(); await start(page, pack(method, plan)); await tab(page, 'Sequence');
  const heads = () => page.locator('.grid thead').innerText(), more = async (what, text) => { await page.getByLabel('Set more of selected runs').selectOption(what); await page.locator('.veil input').fill(text); await page.locator('.veil input').press('Enter'); };
  assert.doesNotMatch(await heads(), /Repeat group|Block|Recovery/); assert.equal(await page.getByLabel('Set more of selected runs').count(), 0);
  await page.getByLabel('Select row 5').check(); await page.getByLabel('Select row 6').check();
  await more('repeat_group', 'lot 7'); assert.match(await heads(), /Repeat group/); await more('block', 'one'); assert.match(await heads(), /Block/);
  await more('recovery_percent', '-3'); assert.match(await page.locator('.toast').last().innerText(), /Recovery needs a number above 0/);
  await more('recovery_percent', '80'); assert.match(await heads(), /Recovery %/);
  assert.equal(await page.getByLabel('Recovery %, row 5', { exact: true }).inputValue(), '80');
  const file = await save(page, 'groups.isocratic'), mine = parsed(file).runs.slice(4);
  assert.deepEqual(mine.map((r) => [r.repeat_group, r.block, r.prep]), [['lot 7', 'one', { recovery_percent: 80 }], ['lot 7', 'one', { recovery_percent: 80 }]]);
  const same = pack(method, plan.map((r, i) => (i < 4 ? r : { ...r, repeat_group: 'lot 7', block: 'one', prep: { recovery_percent: 80 } })));
  const found = (f) => JSON.parse(iso('process', f, '--json')).runs.map((r) => r.amounts?.map((a) => a.amount)); assert.deepEqual(found(file), found(same));
}, WIDE);

check('reasons beside: the picked peak shows its own changes, the run shows all, and both lists are one', '', async (page) => {
  await open(page, project()); await page.waitForSelector('#chart'); await tab(page, 'Audit trail'); await page.waitForSelector('.r-part');
  await page.locator('.r-list .link', { hasText: 'A peak cut at 3.0 min' }).click(); await page.waitForSelector('.r-beside');
  const beside = page.locator('.r-beside input');
  assert.deepEqual(await beside.evaluateAll((all) => all.map((x) => x.ariaLabel)), ['Reason for a peak cut at 3.0 min']);
  await type(beside.first(), 'two compounds under one peak'); assert.equal(await beside.first().inputValue(), 'two compounds under one peak');
  await page.keyboard.press('Escape'); await page.waitForFunction(() => document.querySelectorAll('.r-beside input').length === 2);
  await tab(page, 'Audit trail'); assert.equal(await waiting(page), 3); assert.equal(await reason(page, 'Std 1', 'a peak cut at 3.0 min').inputValue(), 'two compounds under one peak');
  const saved = await save(page, 'beside.isocratic'); assert.equal(listed(saved).changes.filter((c) => c.reason).length, 1);
});

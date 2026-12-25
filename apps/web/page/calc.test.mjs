// The Calculate page in a real browser: every calculation opens, runs its example and shows what the engine
// answers. The numbers on screen are held against the line that the page itself gives for a terminal, run in a
// shell with the command line program (blood build iso.cli.main -o target/bin/isocratic).
import assert from 'node:assert/strict';
import { execFile, execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { promisify } from 'node:util';
import { at, check, download, out, save, tab, undo } from './test/page.mjs';
import * as Blood from './blood.js';

const BIN = process.env.ISOCRATIC_CLI_DIR ?? at('../bin'), sh = promisify(execFile);
const wasm = (await WebAssembly.instantiate(readFileSync(at('apps/web/isocratic.wasm')), {})).instance.exports;
Blood.bloodIn(wasm); Blood.blood('see', { runs: [], compounds: 0, method: null }, null);
const entries = Blood.blood('calcEntries').map((e) => e.op), elsewhere = Blood.blood('calcElsewhere');
const DEMO = '#demo', WIDE = { width: 1440, height: 900 }, NARROW = { width: 390, height: 844 };
const act = (...words) => `[data-do='${JSON.stringify(words)}']`;
const openIt = async (page, op, how) => { if (await page.locator(act('back')).count()) await page.locator(act('back')).click(); await page.locator(act('open', op)).click(); if (how) await page.locator(`.seg ${act('how', how)}`).click(); };
const enter = async (page) => { if (await page.locator('.start').count()) await page.getByRole('button', { name: 'Calculate' }).first().click(); else await tab(page, 'Calculate'); await page.waitForSelector('.ca-entry'); };
const answer = (page) => page.locator('.ca-answer').innerText();
const headline = (page) => page.locator('.ca-answer h2').innerText();
const box = (page, path) => page.locator(act('type', path));
const cellAt = (page, path, r, c) => page.locator(act('cell', path, r, c));

/** More pages like the one of the check, each with its errors held to none, for work that can be shared out. */
async function share(page, n, hash, viewport, jobs, run, first) {
  const errors = [], left = [...jobs];
  await Promise.all(Array.from({ length: n }, async () => {
    const context = await page.context().browser().newContext({ viewport, reducedMotion: 'reduce', acceptDownloads: true }), p = await context.newPage();
    p.setDefaultTimeout(8000);
    if (first) await context.addInitScript(first);
    let now = '';
    p.on('pageerror', (e) => errors.push(`${now}: ${e.message}`)); p.on('console', (m) => m.type() === 'error' && errors.push(`${now}: ${m.text()}`));
    await p.goto(page.url().split('#')[0] + hash); await p.waitForSelector(hash ? '#chart' : '.start'); await enter(p);
    while (left.length) { now = left.shift(); try { await run(p, now); } catch (e) { errors.push(`${now}: ${e.message.split('\n').slice(0, 9).join(' ').slice(0, 420)}`); } }
    await context.close();
  }));
  assert.deepEqual(errors, []);
}

/** Everything a person or a screen reader meets on the page, without the line for the terminal, where the engine's own names belong. */
const met = () => {
  const root = document.querySelector('.calc').cloneNode(true);
  for (const e of root.querySelectorAll('pre, style, .ca-rest code')) e.remove();
  const words = [root.textContent, ...[...root.querySelectorAll('*')].flatMap((e) => ['aria-label', 'title', 'placeholder', 'value'].map((a) => (a === 'value' && e.tagName !== 'INPUT' ? '' : e.getAttribute(a) ?? '')))];
  return words.join('\n').match(/undefined|NaN|Infinity|\bnull\b|\[object|\b[a-z]+_[a-z_]+/g) ?? [];
};

// The list -------------------------------------------------------------------------------

check('calculate: every operation of the engine has an entry or a reason for having none', '', async (page) => {
  assert.ok(existsSync(join(BIN, 'isocratic')), 'Build the command line first: blood build iso.cli.main -o target/bin/isocratic');
  const listed = [...execFileSync(join(BIN, 'isocratic'), ['help', 'calculate']).toString().matchAll(/^ {2}([a-z_]+) {2,}\S/gm)].map((m) => m[1]);
  assert.ok(listed.length >= 53, `only ${listed.length} operations listed`);
  assert.deepEqual(listed.filter((op) => !entries.includes(op) && !elsewhere.some(([o]) => o === op)), []);
  assert.deepEqual([...entries, ...elsewhere.map(([o]) => o)].filter((op) => !listed.includes(op)), []);
  assert.deepEqual(entries.filter((op) => elsewhere.some(([o]) => o === op)), []);
  for (const [op, why] of elsewhere) assert.ok(why.length > 20, `${op} has no reason`);
  assert.equal(Blood.blood('calcWrong'), '');
  await enter(page);
  assert.deepEqual((await page.locator('.ca-entry').evaluateAll((l) => l.map((e) => JSON.parse(e.dataset.do)[1]))).sort(), [...entries].sort());
  assert.equal(await page.locator('.ca-rest p').count(), elsewhere.length);
  assert.equal(await page.locator('.ca-rest button:disabled').count(), elsewhere.length); assert.match(await page.locator('.ca-rest h2').innerText(), /once runs are open/);
});

check('calculate: changes by hand, reasons and the review lead to the Audit trail page', '#demo', async (page) => {
  for (const [i] of elsewhere.entries()) {
    await enter(page); await page.locator('.ca-rest button').nth(i).click();
    assert.equal(await page.locator('nav [aria-current=page]').innerText(), 'Audit trail');
  }
});

check('calculate: the search knows the words of a chemist', '', async (page) => {
  await enter(page);
  for (const [typed, op] of [['Bland-Altman', 'compare_methods'], ['westgard', 'trends'], ['%B', 'plan_at'], ['SEC', 'sep_sec'], ['ee', 'chiral'], ['LOD', 'validation'], ['Kovats', 'sep_index'], ['matrix spike', 'recovery'], ['Chromeleon', 'read_cmbx'], ['pooling', 'sep_pool'], ['confidence', 'interval'], ['signature', '']]) {
    await page.locator('#calc-find').fill(typed);
    const found = await page.locator('.ca-entry').evaluateAll((l) => l.map((e) => JSON.parse(e.dataset.do)[1]));
    if (op) assert.ok(found.includes(op), `${typed} finds ${found}`); else assert.equal(await page.locator('.ca-rest p').count(), 3);
    if (typed === 'ee') assert.deepEqual(found, ['chiral']);
  }
  await page.locator('#calc-find').fill('<b>zz</b>');
  assert.match(await page.locator('.lead').innerText(), /Nothing here is called <b>zz<\/b>/);
});

for (const [size, viewport] of [['wide', WIDE], ['narrow', NARROW]]) for (const theme of ['light', 'dark']) check(`calculate: every example answers, ${size} and ${theme}`, '', async (page) => {
  await share(page, 3, '', viewport, entries, async (p, op) => {
    await openIt(p, op, 'example');
    assert.equal(await p.locator('.ca-no').count(), 0, `refused: ${await answer(p)}`);
    assert.ok((await headline(p)).length > 5, 'no sentence');
    assert.deepEqual(await p.evaluate(met), []);
    const blank = await p.locator('.ca-chart canvas').evaluateAll(async (l) => { await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))); return l.filter((c) => !c.width || new Set(new Uint32Array(c.getContext('2d').getImageData(0, 0, c.width, c.height).data.buffer)).size < 3).length; });
    assert.equal(blank, 0, 'a chart with nothing in it');
    assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth), 'wider than the window');
  }, `localStorage.setItem('isocratic-theme', '${theme}')`);
});

// The numbers -----------------------------------------------------------------------------

/** What stands at a way with slashes, where a name may hold slashes of its own. */
const reach = (v, way) => { if (way === '') return v; if (v == null || typeof v !== 'object') return undefined; for (const k of Object.keys(v)) if (way === k || way.startsWith(`${k}/`)) { const got = reach(v[k], way.slice(k.length + 1)); if (got !== undefined) return got; } return undefined; };
const near = (a, b) => a === b || Math.abs(a - b) <= 1e-9 * Math.max(Math.abs(a), Math.abs(b), 1e-3);
/** The line on screen, run in a shell in a folder that holds the files it names. */
async function terminal(p, op, file) {
  const line = await p.locator('.ca-foot .ca-line-of pre').textContent(), dir = mkdtempSync(join(out, 'line-'));
  if (/ request\.json/.test(line)) { await p.locator('.ca-foot .ca-line-of').evaluate((d) => { d.open = true; }); const [d] = await Promise.all([p.waitForEvent('download'), p.locator(act('request')).click()]); await d.saveAs(join(dir, 'request.json')); }
  if (/ --file example/.test(line)) writeFileSync(join(dir, 'example'), file.startsWith('base64:') ? Buffer.from(file.slice(7), 'base64') : file);
  if (/ --project sequence/.test(line)) execFileSync('cp', [join(out, 'sequence.isocratic'), dir]);
  try { return JSON.parse((await sh('/bin/sh', ['-c', `${line} --json`], { cwd: dir, env: { ...process.env, PATH: `${BIN}:${process.env.PATH}` }, maxBuffer: 1e9 })).stdout); } catch (e) { throw new Error(`${line.slice(0, 300)}\n${e.stdout || e.message}`); }
}
/** Holds every value on screen that says where in the reply it stands to a reply from outside of the page. Answers how many numbers that were. */
async function held(p, reply) {
  const wrong = [], shown = await p.locator('.ca-answer [data-at]').evaluateAll((l) => l.map((e) => [e.dataset.at, e.title, e.textContent]));
  let numbers = 0;
  for (const [way, full, text] of shown) {
    const v = reach(reply, way);
    if (full === '') { if (v == null) wrong.push(`${way}: ${text} but nothing there`); continue; }
    numbers++;
    if (typeof v !== 'number' || !near(+full, v)) { wrong.push(`${way}: ${full} against ${v}`); continue; }
    // And the short form that a person reads is that number, rounded.
    const m = /([−-]?)(\d[\d\s,]*(?:\.(\d+))?)(?:e([+-−]?\d+))?/i.exec(text.replace(/[\s,](?=\d{3})/g, '').replace(/ × 10\^/, 'e'));
    if (!m) continue;
    const e = +(m[4] ?? '0').replace('−', '-'), seen = (m[1] ? -1 : 1) * +m[2] * 10 ** e, want = text.endsWith('%') && !near(seen, v) ? v * 100 : v;
    if (Math.abs(seen - want) > 0.5000001 * 10 ** (e - (m[3]?.length ?? 0)) + 1e-9 * Math.abs(want) && !/ to | and |:/.test(text)) wrong.push(`${way}: reads ${text}, is ${v}`);
  }
  assert.deepEqual(wrong.slice(0, 5), []);
  return numbers;
}

check('calculate: every number of every example is what the line for the terminal answers', '', async (page) => {
  const none = [];
  let all = 0;
  await share(page, 4, '', WIDE, entries, async (p, op) => {
    await openIt(p, op, 'example');
    for (let more; (more = p.locator('.ca-answer button', { hasText: /^Show all/ })) && await more.count();) await more.first().click();
    const state = Blood.blood('deed', 'calc', [{ op }, null, 'how', 'example'], null)[0][1][0].at(-1), { file, before } = Blood.blood('calcWant', state, []);
    // One example first has signals added to its runs, which one line cannot do; its numbers are held from the open sequence below.
    if (before?.length) { none.push(op); return; }
    const n = await held(p, await terminal(p, op, file));
    all += n; if (!n) none.push(op);
  });
  console.log(`# ${all} numbers held, ${entries.length - none.length} calculations; without a number of their own: ${none}`);
  assert.ok(all > 700, `only ${all} numbers`); assert.ok(none.length <= 8, `${none}`);
});

// From the open sequence --------------------------------------------------------------------

check('calculate: from the open sequence the numbers are those of the saved one in a terminal', DEMO, async (page) => {
  await save(page, 'sequence.isocratic');
  const answered = [], asked = [];
  await share(page, 4, DEMO, WIDE, entries, async (p, op) => {
    await openIt(p, op);
    if (await p.locator('.seg button[aria-pressed="true"]').innerText() !== 'From the open runs') return;
    assert.deepEqual(await p.evaluate(met), []);
    // What does not answer by itself says in words what it still needs, or why the engine refuses.
    if (!(await p.locator('.ca-answer h2').count())) { assert.ok((await p.locator('.ca-wait, .ca-no').innerText()).length > 20); asked.push(op); return; }
    const n = await held(p, await terminal(p, op, ''));
    if (n) answered.push(op);
  });
  console.log(`# from the open sequence ${answered.length}: ${answered.sort()}; these ask for more first: ${asked.sort()}`);
  assert.ok(answered.length >= 12, `${answered}`);
});

const foot = (page) => page.locator('footer, .foot').last().innerText().then((t) => t.match(/\d+ checks?[^\n]*/)?.[0]);
const put = async (page, ...rest) => { const [path, r, c, v] = rest, l = cellAt(page, path, r, c); if (await l.evaluate((e) => e.tagName) === 'SELECT') await l.selectOption(v); else await l.fill(v); };
const uses = [
  ['reference_spectrum', 'reference', async () => {}],
  ['correct_times', 'times', async (p) => { for (const [r, [a, z]] of [['3', '3.1'], ['9', '9.2']].entries()) { await put(p, 'references', r, 0, a); await put(p, 'references', r, 1, z); } }],
  ['window_rules', 'rules', async (p) => { await put(p, 'rules', 0, 0, 'smallest_area'); await put(p, 'rules', 0, 4, '20'); }],
  ['calibration_options', 'weights', async (p) => box(p, 'replicates').selectOption('means')],
  ['formula_column', 'column', async () => {}],
  ['suitability_tests', 'tests', async () => {}],
  ['qualify', 'qualifiers', async (p) => { const all = await cellAt(p, 'qualifiers', 0, 0).locator('option').allTextContents(); await put(p, 'qualifiers', 0, 0, all.find((x) => /DAD/.test(x))); await put(p, 'qualifiers', 0, 2, '10'); }],
];
check('calculate: an answer goes into the method, stands in the trail and is undone', DEMO, async (page) => {
  await share(page, 4, DEMO, WIDE, uses.map(([op]) => op), async (p, op) => {
    const [, use, fill] = uses.find(([o]) => o === op);
    // A clean sequence for each, so that no change leans on another.
    await p.goto('about:blank'); await p.goto(page.url()); await p.waitForSelector('#chart');
    if (op === 'qualify') { await tab(p, 'Spectra'); await p.locator('#wave-box').fill('230'); await p.locator('#wave-box').press('Enter'); await p.locator('#wave-use').click(); await p.waitForTimeout(300); }
    await tab(p, 'Calculate'); await openIt(p, op); await fill(p);
    if (op === 'qualify') { const dir = await download(p, () => p.getByRole('button', { name: 'Save', exact: true }).first().click(), 'two signals.isocratic'); const line = await p.locator('.ca-foot .ca-line-of pre').textContent(); const got = JSON.parse(execFileSync('/bin/sh', ['-c', `${line.replace('sequence.isocratic', `'${dir}'`)} --json`], { env: { ...process.env, PATH: `${BIN}:${process.env.PATH}` }, maxBuffer: 1e9 })); assert.ok(await held(p, got) > 3, 'qualify shows no numbers'); }
    await tab(p, 'Audit trail'); const trail = () => p.locator('.page tbody tr').count(), was = await trail();
    await tab(p, 'Calculate'); const before = await foot(p);
    await p.locator(act('use', use)).click();
    await p.locator('.ca-use', { hasText: '✓' }).waitFor();
    assert.deepEqual(await p.evaluate(met), []);
    await tab(p, 'Audit trail'); assert.equal(await trail(), was + 1, 'not in the trail');
    for (const t of ['Checks', 'Results', 'Method', 'Calibration', 'Review']) await tab(p, t);
    await tab(p, 'Calculate'); await undo(p); await p.locator(act('use', use)).waitFor();
    assert.equal(await foot(p), before);
  });
});

check('calculate: compounds from a file become the method after they were looked over', DEMO, async (page) => {
  await tab(page, 'Calculate'); await openIt(page, 'read_compounds');
  await page.locator('.ca-form input[type=file]').setInputFiles({ name: 'levels.csv', mimeType: 'text/csv', buffer: Buffer.from(`name,time,window,level,amount,unit\n${[1, 2.5, 5, 10, 25, 50].map((a, i) => `Caffeine,8.47,0.2,L${i + 1},${a},mg/L\n`).join('')}`) });
  await page.locator(act('use', 'bring')).click();
  await box(page, 'calibration.curve').selectOption('linear');
  await page.locator(act('use', 'confirm')).click();
  await page.locator(act('use', 'import')).click();
  await tab(page, 'Method');
  const names = () => page.locator('.page input').evaluateAll((l) => l.map((x) => x.value).filter((v) => /^(Caffeine|Theobromine|Catechin)$/.test(v)));
  assert.deepEqual(await names(), ['Caffeine']);
  await undo(page); assert.ok((await names()).length >= 3);
});

// Hostile input -----------------------------------------------------------------------------

const NASTY = ['', 'twelve', '1e400', '-5', '<img src=x onerror="window.hurt=1"><script>window.hurt=1</script>', '\u202Eevil\u202C "a\'b\\', '9'.repeat(400)];
check('calculate: no box breaks on what it does not expect, and a number says what is wrong with it', '', async (page) => {
  let tried = 0;
  await share(page, 4, '', WIDE, entries, async (p, op) => {
    await openIt(p, op, 'example');
    const wrong = await p.evaluate(async ([nasty, bad]) => {
      const out = [], look = new Function(`return (${bad})()`), sel = '.ca-form [data-do^=\'["type"\'], .ca-form [data-do^=\'["cell"\'], .ca-form [data-do^=\'["head"\']';
      const seen = new Set(), boxes = [...document.querySelectorAll(sel)].filter((e) => { const d = JSON.parse(e.dataset.do), k = d[0] === 'cell' ? `${d[1]}/${d[3]}` : e.dataset.do; return e.type !== 'file' && !seen.has(k) && seen.add(k); }).map((e) => [e.id, e.dataset.do]);
      let n = 0;
      for (const [, words] of boxes) {
        const find = () => [...document.querySelectorAll(sel)].find((e) => e.dataset.do === words), had = find(); if (!had || had.type === 'checkbox') continue;
        const old = had.value;
        for (const v of had.tagName === 'SELECT' ? [...had.options].slice(0, 6).map((o) => o.value) : nasty) {
          const e = find(); if (!e) break;
          e.value = v; e.dispatchEvent(new Event('input', { bubbles: true })); n++;
          const found = look(), answer = document.querySelector('.ca-answer'), now = find();
          // What was typed may hold such words itself, and the page may repeat it.
          if (found.length) out.push(`${words} ${v.slice(0, 20)}: ${found.slice(0, 3)}`);
          if (!answer.querySelector('h2, .ca-wait, .ca-no')) out.push(`${words} ${v.slice(0, 20)}: says nothing`);
          if (now?.inputMode === 'decimal' && ['twelve', '1e400'].includes(v) && now.getAttribute('aria-invalid') !== 'true') out.push(`${words} takes ${v}`);
          if (window.hurt || document.querySelector('.calc img, .calc script')) out.push(`${words} ran it`);
        }
        const e = find(); if (e) { e.value = old; e.dispatchEvent(new Event('input', { bubbles: true })); }
      }
      return { out, n };
    }, [NASTY, met.toString()]);
    tried += wrong.n; assert.deepEqual(wrong.out.slice(0, 6), []);
  });
  console.log(`# ${tried} hostile inputs`); assert.ok(tried > 2000);
});

const paste = (page, path, r, c, text) => cellAt(page, path, r, c).evaluate((e, t) => { const d = new DataTransfer(); d.setData('text', t); e.dispatchEvent(new ClipboardEvent('paste', { clipboardData: d, bubbles: true, cancelable: true })); }, text);
check('calculate: a table takes a paste, headings and all, and says which cells it did not understand', '', async (page) => {
  await enter(page); await openIt(page, 'interval');
  const [path] = await page.locator('.ca-form [data-do^=\'["cell"\']').first().evaluate((e) => JSON.parse(e.dataset.do).slice(1));
  await paste(page, path, 0, 0, 'Amount\tResponse\n1\t10.2\n2\t19.8\n4\tn.a.\n5\t50.5\n');
  assert.deepEqual(await Promise.all([[0, 0], [0, 1], [2, 1], [3, 1]].map(([r, c]) => cellAt(page, path, r, c).inputValue())), ['1', '10.2', 'n.a.', '50.5']);
  assert.equal(await cellAt(page, path, 2, 1).getAttribute('aria-invalid'), 'true');
  assert.match(await page.locator('.ca-form .no').first().innerText(), /n\.a\..*not a number|not a number.*n\.a\./s);
  await cellAt(page, path, 2, 1).fill('40.1');
  assert.equal(await page.locator('.ca-form [aria-invalid="true"]').count(), 0);
  // Ten thousand rows: all of them count, few are drawn.
  const t = await page.evaluate(() => performance.now());
  await paste(page, path, 0, 0, Array.from({ length: 10000 }, (_, i) => `${i + 1}\t${(i + 1) * 10 + (i % 7) / 10}`).join('\n'));
  const took = await page.evaluate((from) => performance.now() - from, t);
  assert.match(await page.locator('.ca-form').innerText(), /more rows, all of them in the calculation/);
  assert.ok(await page.locator('.ca-grid tr').count() < 100); assert.ok(took < 3000, `${took} ms`);
  console.log(`# 10,000 rows pasted in ${took.toFixed(0)} ms`);
});

// Speed, keyboard, what leaves the page ----------------------------------------------------------

check('calculate: the answer stands within 100 ms of the last keystroke', '', async (page) => {
  const times = [];
  await share(page, 1, '', WIDE, entries, async (p, op) => {
    await openIt(p, op, 'example');
    const took = await p.evaluate(() => {
      const boxes = () => [...document.querySelectorAll('.ca-form input[inputmode="decimal"]')].filter((e) => e.value);
      const nth = boxes().length ? 0 : -1; if (nth < 0) return null;
      const set = (v) => { const e = boxes()[0], t = performance.now(); e.value = v; e.dispatchEvent(new Event('input', { bubbles: true })); document.querySelector('.ca-answer').getBoundingClientRect(); return performance.now() - t; };
      const old = boxes()[0].value, all = [];
      for (let i = 0; i < 5; i++) { set(`${old}${old.includes('.') ? '1' : '.1'}`); all.push(set(old)); }
      return document.querySelector('.ca-answer h2') && all.sort((a, b) => a - b)[2];
    });
    if (took != null) times.push([op, took]);
  });
  times.sort((a, b) => b[1] - a[1]);
  console.log(`# ${times.length} timed, slowest: ${times.slice(0, 6).map(([o, t]) => `${o} ${t.toFixed(0)} ms`).join(', ')}`);
  assert.ok(times.length > 35); assert.deepEqual(times.filter(([, t]) => t > 100), []);
});

check('calculate: every control has a name and is reached by the keyboard', '', async (page) => {
  await share(page, 3, '', WIDE, entries, async (p, op) => {
    await openIt(p, op, 'example');
    assert.deepEqual(await p.evaluate(() => [...document.querySelectorAll('.calc :is(input, select, button, summary, textarea)')].filter((e) => !((e.getAttribute('aria-label') || [...(e.labels ?? [])].map((l) => l.textContent).join('') || (/BUTTON|SUMMARY/.test(e.tagName) && e.textContent)).trim()) || e.tabIndex < 0).map((e) => e.outerHTML.slice(0, 120))), []);
  });
});

check('calculate: a whole calculation without a mouse', '', async (page) => {
  const key = (k) => page.keyboard.press(k), on = () => page.evaluate(() => document.activeElement.dataset.do ?? document.activeElement.textContent);
  const to = async (words) => { for (let i = 0; i < 90; i++) { if (await on() === words) return; await key('Tab'); } throw new Error(`Tab never reaches ${words}`); };
  await to('Calculate'); await key('Enter'); await page.waitForSelector('.ca-entry');
  await to('["find"]'); await page.keyboard.type('plus minus'); await to('["open","interval"]'); await key('Enter');
  await to('["how","example"]'); await key('Enter'); const first = await headline(page);
  const cell = await page.locator('.ca-form [data-do^=\'["cell"\']').first().getAttribute('data-do'), [, path] = JSON.parse(cell);
  await to(cell); for (const [k, want] of [['ArrowDown', [1, 0]], ['Enter', [2, 0]], ['ArrowUp', [1, 0]]]) { await key(k); assert.equal(await on(), JSON.stringify(['cell', path, ...want])); }
  await key('ArrowRight'); await key('ArrowRight'); assert.equal(await on(), JSON.stringify(['cell', path, 1, 1]));
  await key('ControlOrMeta+a'); await page.keyboard.type('33.3'); assert.equal(await on(), JSON.stringify(['cell', path, 1, 1]), 'the place was lost while typing');
  assert.equal(await cellAt(page, path, 1, 1).inputValue(), '33.3'); assert.notEqual(await headline(page), first);
  await to('["copy"]'); await to('Do this from the command line'); await key('Enter'); assert.ok(await page.locator('.ca-foot .ca-line-of pre').isVisible());
  await to('["line"]');
});

check('calculate: tables are copied and saved as they stand', '', async (page) => {
  await enter(page); await openIt(page, 'trends', 'example');
  await page.locator(act('copy')).click();
  const copied = await page.evaluate(() => window.copied);
  assert.ok(copied.split('\n').some((l) => l.split('\t').length > 3), copied);
  const csv = readFileSync(await download(page, () => page.locator(act('save')).click(), 'trends.csv'), 'utf8');
  assert.ok(csv.startsWith('\ufeff')); const cells = (t) => t.replace(/^\ufeff/, '').replace(/"/g, '').split(/[\t\n\r,]+/).filter(Boolean);
  assert.deepEqual(cells(csv), cells(copied));
  await page.locator('.ca-foot summary').click(); await page.locator(act('line')).click();
  assert.equal(await page.evaluate(() => window.copied), await page.locator('.ca-foot .ca-line-of pre').textContent());
}, WIDE, "Object.defineProperty(navigator, 'clipboard', { value: { writeText: async (t) => { window.copied = t; }, write: async ([i]) => { window.copied = await (await i.getType('text/plain')).text(); } } })");

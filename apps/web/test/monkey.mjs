// Clicks, types, presses and drags at random on the built-in demo and the made-up scouting runs, and looks for errors, for text
// that no person should see, and for pages that stick out sideways. Not part of `npm test`.
//
//     node apps/web/test/monkey.mjs [first seed] [seconds]
//
// The same seed makes the same choices, so a finding can be seen again.
import { chromium } from 'playwright';
import { at } from './page.mjs';

const first = Number(process.argv[2] ?? 1), seconds = Number(process.argv[3] ?? 40);
const VALUES = ['', '0', '-5', '1e308', 'abc', '274', '0.001', '  7 ', 'a < b', '99999'];
const KEYS = ['ArrowRight', 'ArrowLeft', 'ArrowDown', 'Delete', 'Escape', 'ControlOrMeta+z', 'ControlOrMeta+Shift+z', 'z', 's', 'Home', 'Enter', 'ControlOrMeta+k'];
const browser = await chromium.launch();
const seen = new Map();
/** An answer within ten seconds, or the page counts as stuck. */
const soon = (job) => Promise.race([job, new Promise((_, no) => { setTimeout(() => no(new Error('stuck')), 10000).unref(); })]);
const note = (what, where) => { if (!seen.has(what)) seen.set(what, where); };

async function one(seed) {
  let state = seed * 7919 + 1;
  const r = () => { state = (state * 1103515245 + 12345) % 2147483648; return state / 2147483648; };
  const any = (list) => list[Math.floor(r() * list.length)];
  const page = await browser.newPage({ viewport: r() < 0.3 ? { width: 390, height: 800 } : { width: 1280, height: 800 } });
  const log = [];
  const last = () => ({ seed, log: log.slice(-6) });
  page.on('pageerror', (e) => note(`ERROR ${e.message}`, { ...last(), stack: e.stack.split('\n').slice(1, 4).map((l) => l.replace(/\(?file:\S+/, '')).join(' < ') }));
  page.on('console', (m) => { if (m.type() === 'error') note(`CONSOLE ${m.text()}`, last()); });
  page.on('crash', () => note('CRASH', last()));
  page.on('dialog', (d) => d.dismiss().catch(() => {}));
  await page.goto(`file://${process.env.ISOCRATIC_PAGE ?? at('dist/isocratic.html')}#demo`);
  await page.waitForSelector('#chart');
  // Every second page starts with a plan for a gradient.
  if (seed % 2) { await page.keyboard.press('ControlOrMeta+k'); await page.keyboard.type('scouting'); await page.keyboard.press('Enter'); await page.waitForSelector('#plan-map'); }

  const click = async () => {
    const e = any(await page.$$('button:visible, select:visible, .run:visible, tbody tr:visible, input[type=checkbox]:visible'));
    if (!e) return;
    log.push(`click ${((await e.innerText()) || (await e.getAttribute('aria-label')) || '').slice(0, 28).replaceAll('\n', ' ')}`);
    if (await e.evaluate((x) => x.tagName === 'SELECT')) await e.selectOption(any(await e.$$eval('option', (l) => l.map((o) => o.value))), { timeout: 500 });
    else await e.click({ timeout: 500 });
  };
  const fill = async () => {
    const e = any(await page.$$('input:visible:not([type=checkbox]):not([type=file])'));
    if (!e) return;
    const value = any(VALUES);
    log.push(`type "${value}" in ${await e.getAttribute('aria-label')}`);
    await e.fill(value, { timeout: 500 });
    await page.keyboard.press(r() < 0.5 ? 'Tab' : 'Enter');
  };
  const press = async () => { const k = any(KEYS); log.push(`key ${k}`); await page.keyboard.press(k); };
  const drag = async () => {
    const box = await (await page.$('canvas:visible'))?.boundingBox();
    if (!box) return;
    log.push('drag');
    const spot = () => [box.x + r() * box.width, box.y + r() * box.height];
    await page.mouse.move(...spot()); await page.mouse.down(); await page.mouse.move(...spot(), { steps: 3 }); await page.mouse.up();
  };

  const end = Date.now() + seconds * 1000;
  let steps = 0;
  while (Date.now() < end) {
    const k = r();
    // Something that vanished under the pointer is no finding.
    await soon((k < 0.55 ? click : k < 0.72 ? fill : k < 0.87 ? press : drag)()).catch(() => {});
    steps++;
    const now = await soon(page.evaluate(() => ({ text: document.body.innerText, wide: document.documentElement.scrollWidth - innerWidth }))).catch((e) => ({ gone: e.message.split('\n')[0] }));
    if (now.gone) { note(`STUCK ${now.gone}`, last()); break; }
    const { text, wide } = now;
    const odd = text.match(/.{0,30}(?:\bNaN\b|\bundefined\b|\bInfinity\b|\[object).{0,20}/);
    if (odd) note(`TEXT ${odd[0]}`, last());
    if (wide > 1) note(`WIDE by ${wide}`, last());
  }
  await soon(page.close()).catch(() => {});
  return steps;
}

const steps = await Promise.all([0, 1, 2, 3, 4, 5].map((i) => one(first + i)));
await soon(browser.close()).catch(() => {});
console.log(`${steps.reduce((a, b) => a + b, 0)} steps, ${seen.size} findings`);
for (const [what, where] of seen) console.log(what, JSON.stringify(where));
process.exit(seen.size ? 1 : 0);

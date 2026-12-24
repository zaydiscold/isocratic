// Films the app doing real work, picture by picture. Run after build-web.sh. Needs ffmpeg and img2webp.
//   node scripts/film.mjs [scene ...]     dist/film.mp4, and docs/images/film.webp when every scene is taken
//   node scripts/film.mjs promo           the short one: dist/promo.mp4 and dist/promo.gif
// Nothing is staged: every number on screen comes from the engine, and every move goes through the mouse.
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';
const at = (p) => fileURLToPath(new URL(`../${p}`, import.meta.url));
const FPS = 30, STRIP = 76, WORK = at('dist/film');
const sample = (f) => at(`crates/core/tests/fixtures/${f}`);

// A strip for the words above the app, and a pointer, since a headless browser draws none.
const dress = (strip) => {
  const go = () => {
    document.head.append(Object.assign(document.createElement('style'), { textContent: `
      #app{height:calc(100% - ${strip}px)!important;margin-top:${strip}px}
      #film-words{position:fixed;inset:0 0 auto 0;height:${strip}px;display:flex;align-items:center;justify-content:space-between;gap:24px;padding:0 24px;background:#14181b;color:#fff;font:600 27px/1.15 var(--font);letter-spacing:-.015em;z-index:9998}
      #film-words small{font:400 16px/1.3 var(--font);letter-spacing:0;color:#a3b0b6;text-align:right;max-width:470px}
      #film-hand{position:fixed;left:0;top:0;z-index:9999;pointer-events:none;width:26px;height:32px;filter:drop-shadow(0 1px 2px #0006)}
      #film-ring{position:fixed;left:-17px;top:-17px;width:34px;height:34px;border-radius:50%;z-index:9997;pointer-events:none;background:#1d4ed838;border:1.5px solid #1d4ed8;opacity:0}
      .veil{top:${strip}px!important}.box.sums{max-height:calc(100vh - ${strip + 40}px)!important}
      .toast{transition:none!important;animation:none!important}` }));
    const words = Object.assign(document.createElement('div'), { id: 'film-words' }), ring = Object.assign(document.createElement('div'), { id: 'film-ring' });
    const hand = Object.assign(document.createElement('div'), { id: 'film-hand', innerHTML: '<svg viewBox="0 0 26 32"><path d="M3 2v22l5.600-5 3.800 9 4.200-1.800-3.800-8.800h7.700z" fill="#14181b" stroke="#fff" stroke-width="1.800" stroke-linejoin="round"/></svg>' });
    document.body.append(words, ring, hand);
    const move = (e) => { hand.style.transform = `translate(${e.clientX - 3}px,${e.clientY - 2}px)`; ring.style.transform = `translate(${e.clientX}px,${e.clientY}px)`; };
    for (const kind of ['pointermove', 'pointerdown']) window.addEventListener(kind, move, true);
    window.addEventListener('pointerdown', () => { ring.style.opacity = 1; }, true); window.addEventListener('pointerup', () => { ring.style.opacity = 0; }, true);
  };
  if (document.body) go(); else addEventListener('DOMContentLoaded', go);
};

class Take {
  constructor(name, page) { Object.assign(this, { name, page, list: [], x: 900, y: 470, dir: `${WORK}/${name}` }); rmSync(this.dir, { recursive: true, force: true }); mkdirSync(this.dir, { recursive: true }); }
  /** One picture, shown for so many frames. */
  async frame(frames = 1) { const f = `${this.dir}/${String(this.list.length).padStart(4, '0')}.jpg`; await this.page.screenshot({ path: f, type: 'jpeg', quality: 96 }); this.list.push([f, frames]); }
  hold(seconds) { return this.frame(Math.round(seconds * FPS)); }
  async say(text, small = '') { await this.page.evaluate(([t, s]) => { document.querySelector('#film-words').replaceChildren(Object.assign(document.createElement('span'), { textContent: t }), Object.assign(document.createElement('small'), { textContent: s })); }, [text, small]); }
  async place(x, y) { [this.x, this.y] = [x, y]; await this.page.mouse.move(x, y); }
  async glide(x, y, seconds = 0.6) {
    const [x0, y0] = [this.x, this.y], n = Math.max(2, Math.round(seconds * FPS));
    for (let i = 1; i <= n; i++) { const p = i / n, e = p < 0.5 ? 4 * p ** 3 : 1 - (-2 * p + 2) ** 3 / 2; await this.place(x0 + (x - x0) * e, y0 + (y - y0) * e); await this.frame(); }
  }
  async click() { await this.page.mouse.down(); await this.frame(3); await this.page.mouse.up(); await this.page.waitForTimeout(90); await this.frame(2); }
  async mid(target) { const b = await target.boundingBox(); return [b.x + b.width / 2, b.y + b.height / 2]; }
  async press(target, seconds = 0.6) { const [x, y] = await this.mid(target); await this.glide(x, y, seconds); await this.click(); }
  tab(name) { return this.page.getByRole('navigation').getByRole('button', { name }).first(); }
  run(name) { return this.page.locator('.run', { hasText: name }).first(); }
}
const button = (page, name) => page.getByRole('button', { name, exact: true }).first();
const over = async (page, sel, fx, fy) => { const b = await page.locator(sel).boundingBox(); return [b.x + b.width * fx, b.y + b.height * fy]; };

const SCENES = {
  async open(t, page) {
    await t.say('Your runs, without the vendor’s software.', 'Real files from Agilent, Shimadzu and Thermo'); await t.place(900, 560); await t.hold(1.1);
    await t.glide(...await t.mid(button(page, 'Open files')), 0.8); await t.frame(3);
    const [picker] = await Promise.all([page.waitForEvent('filechooser'), button(page, 'Open files').click()]);
    await picker.setFiles(['agilent_hplc.cdf', 'labsolutions.lcd', 'chromeleon.cmbx'].map(sample));
    await page.getByRole('alertdialog').waitFor(); await page.waitForTimeout(250); await t.hold(1.2);
    await t.press(page.getByRole('alertdialog').getByRole('button', { name: 'Open', exact: true }), 0.5);
    await page.waitForSelector('#chart'); await page.waitForTimeout(500); await page.evaluate(() => document.querySelector('.toast')?.remove());
    await t.hold(0.9);
    for (const k of [2, 3]) { await t.press(page.locator('.run').nth(k), 0.45); await t.hold(1.0); }
  },
  async baseline(t, page) {
    await t.say('Peaks and amounts, no settings.', 'The demo: drinks with example traces'); await t.place(700, 610); await t.hold(1.6);
    await t.say('Move a baseline and the amount follows.');
    const box = await page.locator('#chart').boundingBox(), x = (m) => box.x + 58 + (m / 11.996) * (box.width - 72);
    const start = Number((await page.locator('.info').innerText()).match(/Baseline\s+([\d.]+) to/)[1]);
    let y = box.y + box.height - 30, held = false;
    for (; y > box.y + box.height - 90 && !held; y -= 3) { await page.mouse.move(x(start), y); held = (await page.locator('#chart').evaluate((c) => c.style.cursor)) === 'ew-resize'; }
    if (!held) throw new Error('no handle');
    y += 3; await page.mouse.move(t.x, t.y); await t.glide(x(start), y - 1, 0.8); await page.mouse.down(); await t.frame(6);
    await t.glide(x(8.36), y - 14, 1.3); await t.say('Cut through a peak and it says so.', 'Undo brings back the exact number'); await t.hold(0.6); await page.mouse.up(); await page.waitForTimeout(400); await t.hold(1.5);
    await t.press(button(page, 'Undo'), 0.7); await page.waitForTimeout(300); await t.hold(1.0);
  },
  async sums(t, page) {
    await t.say('Every number shows its working, and what would move it.'); await t.place(900, 560); await t.hold(0.9);
    await t.press(button(page, 'Show the sums'), 0.8); await t.hold(1.3);
    const body = page.locator('.box.sums .body'), far = await body.evaluate((b) => Math.min(b.scrollHeight - b.clientHeight, 900));
    for (let i = 1; i <= 54; i++) { const p = i / 54; await body.evaluate((b, v) => { b.scrollTop = v; }, far * (p < 0.5 ? 2 * p * p : 1 - (-2 * p + 2) ** 2 / 2)); await t.frame(); }
    await t.hold(1.2);
  },
  // At full height two runs look the same. What differs is small.
  async compare(t, page) {
    await t.say('Fresh peptide above, heated below. Same?', 'Example runs'); await button(page, 'Full height').click(); await page.waitForTimeout(150); await t.place(900, 560); await t.hold(1.7);
    await t.press(button(page, 'Small peaks'), 0.7); await page.waitForTimeout(150); await t.say('No. Four peaks differ, and purity fell from 98.1% to 94.6%.', 'Example runs'); await t.hold(2.6);
    const [x, y] = await over(page, '#two', 0.562, 0.42); await t.glide(x, y, 0.8); await t.click(); await page.waitForTimeout(150); await t.hold(1.5);
  },
  async seized(t, page) {
    await t.say('Two seized bags: same impurities, another cutting agent.', 'Example runs. Methamphetamine by GC'); await t.place(820, 600); await t.hold(3.0);
  },
  async antibody(t, page) {
    await t.say('An antibody, frozen and thawed: it clumps.', 'Example runs. Size exclusion'); await t.place(900, 620); await t.hold(2.8);
  },
  async together(t, page) {
    await t.say('Thirty runs at once, with the odd ones named.', 'Example tablet lots with four planted faults'); await t.place(1000, 560); await t.hold(2.0);
    // The strip of lot 713 and then that of lot 709, above it, so that the first choice does not move the second.
    for (const y of [438, 397]) { await t.glide(400, y, 0.7); await t.click(); await page.waitForTimeout(250); await t.hold(1.5); }
  },
  async spectra(t, page) {
    await t.say('Diode array spectra, measured at any wavelength.', 'It also says when a peak does not keep one spectrum'); await t.tab('Spectra').click(); await page.waitForSelector('#spectra'); await page.waitForTimeout(300);
    await t.place(...await over(page, '#spectra', 0.2, 0.8)); await t.hold(0.6);
    await t.glide(...await over(page, '#spectra', 0.33, 0.6), 0.7); await t.glide(...await over(page, '#spectra', 0.5, 0.75), 0.7);
    const [x, y] = await t.mid(page.locator('#wave')); await t.glide(x, y, 0.7); await page.mouse.down(); await t.frame(4);
    await t.glide(x, y - 34, 1.2); await t.frame(6); await t.glide(x, y + 22, 1.4); await page.mouse.up(); await t.hold(1.0);
  },
  async plan(t, page) {
    await t.say('Two or three runs, and it draws every other gradient.', 'Example runs. Not tried on a real mixture yet'); await page.waitForTimeout(200); await t.place(...await over(page, '#plan-map', 0.75, 0.8)); await t.hold(1.8);
    const go = (fx, fy, s) => over(page, '#plan-map', fx, fy).then(([x, y]) => t.glide(x, y, s));
    await t.say('Drag, and watch two peaks change places.', 'Example runs. Not tried on a real mixture yet');
    await page.mouse.down(); await t.frame(4); await go(0.62, 0.45, 1.8); await go(0.35, 0.3, 1.6); await go(0.2, 0.55, 1.4); await page.mouse.up(); await t.hold(0.5);
    await t.say('Green is safe. Run that one.', 'Example runs. Not tried on a real mixture yet'); await t.press(button(page, 'Most room'), 0.8); await t.hold(1.7);
  },
  async end(t, page) {
    await page.setContent(`<style>*{margin:0;box-sizing:border-box}body{height:100vh;background:#14181b;color:#fff;font:25px/1.5 -apple-system,"Segoe UI",system-ui,sans-serif;display:grid;place-content:center;justify-items:center;text-align:center}
      img{width:104px;margin-bottom:26px}h1{font-size:62px;letter-spacing:-.03em;line-height:1.1;margin-bottom:14px}p{color:#a3b0b6}b{color:#fff;font-weight:600;margin-top:30px;font-size:27px}</style>
      <img src="data:image/svg+xml;base64,${readFileSync(at('docs/images/icon.svg')).toString('base64')}"><h1>Isocratic</h1><p>Free and open source. Your files stay on your computer.<br>Browser, desktop, command line, and 23 tools for agents.</p><b>github.com/zaydiscold/isocratic</b>`);
    await page.waitForTimeout(150); await t.hold(3.2);
  },
};
// The short one. The same app and the same mouse, only quicker, with the picture of the first page to open it.
const CARD = 'body{height:100vh;background:#14181b;color:#fff;font:25px/1.5 -apple-system,"Segoe UI",system-ui,sans-serif;display:grid;place-content:center}*{margin:0;box-sizing:border-box}';
const PROMO = {
  async art(t, page) {
    await page.addStyleTag({ content: 'html,body,#app,main{background:var(--card)!important}#app>:not(main),.start>div>:not(#art){display:none!important}#art{position:fixed!important;left:50px;top:130px;width:1180px!important;height:500px!important;max-width:none!important;margin:0!important}#film-hand{display:none}' });
    await t.say('One drop goes in. Every substance comes out at its own time.');
    for (let i = 0; i < 84; i++) { await page.clock.runFor(22); await t.frame(); }
    await t.say('Each bump is one thing in your sample.', 'This is chromatography'); await t.hold(1.3);
  },
  async hover(t, page) {
    await t.say('Isocratic finds them and measures them.', 'No settings'); const b = await page.locator('#chart').boundingBox(), at = (m) => [b.x + 58 + (m / 11.996) * (b.width - 72), b.y + b.height * 0.62];
    await t.place(...at(3.2)); await t.hold(0.5); await t.glide(...at(3.905), 0.4); await t.hold(0.6); await t.glide(...at(5.998), 0.5); await t.hold(0.6); await t.glide(...at(8.4), 0.5); await t.hold(1.1);
  },
  async compare(t, page) {
    await t.say('Fresh peptide above, heated below. Same?', 'Example runs'); await button(page, 'Full height').click(); await page.waitForTimeout(150); await t.place(700, 480); await t.hold(1.0);
    await t.press(button(page, 'Small peaks'), 0.5); await page.waitForTimeout(150); await t.say('No. It names what changed, and by how much.', 'Example runs'); await t.hold(2.1);
  },
  async seized(t) {
    await t.say('Two seized bags of meth. Same source?', 'Example runs'); await t.place(820, 600); await t.hold(1.4);
    await t.say('The impurities match. One was cut with caffeine.', 'Example runs'); await t.hold(2.2);
  },
  async together(t) { await t.say('Thirty runs. It picks out the four odd ones.', 'Example tablet lots'); await t.place(1000, 560); await t.hold(1.0); await t.glide(400, 438, 0.5); await t.click(); await t.page.waitForTimeout(250); await t.hold(1.3); },
  async spectra(t, page) {
    await t.say('Every wavelength at once.', 'Diode array spectra'); await t.tab('Spectra').click(); await page.waitForSelector('#spectra'); await page.waitForTimeout(300);
    await t.place(...await over(page, '#spectra', 0.2, 0.8)); await t.hold(0.4); await t.glide(...await over(page, '#spectra', 0.5, 0.7), 1.0); await t.hold(0.7);
  },
  async plan(t, page) {
    await t.say('Try every gradient before you inject one.', 'Example runs'); await page.waitForTimeout(200); await t.place(...await over(page, '#plan-map', 0.75, 0.8)); await t.hold(0.6);
    const go = (fx, fy, s) => over(page, '#plan-map', fx, fy).then(([x, y]) => t.glide(x, y, s)); await page.mouse.down(); await go(0.5, 0.4, 1.0); await go(0.2, 0.55, 1.0); await page.mouse.up(); await t.press(button(page, 'Most room'), 0.4); await t.hold(1.0);
  },
  // Catalogue and contract prices for one licence, often with instrument control, which Isocratic does not do.
  async price(t, page) {
    const rows = [['Agilent OpenLab CDS', '$14,150'], ['Thermo Chromeleon', '$4,460'], ['Cytiva UNICORN', '$3,796'], ['Shimadzu LabSolutions', '$3,708'], ['Isocratic', '$0']];
    await page.setContent(`<style>${CARD}h1{font-size:42px;letter-spacing:-.025em;margin-bottom:26px}div{display:flex;justify-content:space-between;width:780px;padding:13px 0;border-top:1px solid #ffffff24;font-size:30px;color:#a3b0b6;opacity:0;font-variant-numeric:tabular-nums}div.on{opacity:1}div:last-of-type{color:#fff;font-weight:700;font-size:40px}p{font-size:16px;color:#7f8d93;margin-top:22px}</style><h1>What a license costs</h1>${rows.map(([n, v]) => `<div><span>${n}</span><span>${v}</span></div>`).join('')}<p>List or contract price for one license, read 24 December 2026. Theirs can also run the instrument. Isocratic does not.</p>`);
    await t.hold(0.5); for (let i = 0; i < rows.length; i++) { await page.evaluate((k) => document.querySelectorAll('div')[k].classList.add('on'), i); await t.hold(i === rows.length - 1 ? 2.2 : 0.35); }
  },
  end: async (t, page) => SCENES.end(t, page),
};
const PAIR = { compare: 'Peptide, heat stress', seized: 'Seized methamphetamine, two bags', antibody: 'Antibody, freeze and thaw' };
const START = { art: '', price: null, open: '', compare: '', seized: '', antibody: '', plan: '', together: '', end: null };

const promo = process.argv[2] === 'promo', wanted = process.argv.slice(promo ? 3 : 2), scenes = promo ? PROMO : SCENES, names = Object.keys(scenes).filter((n) => !wanted.length || wanted.includes(n)), browser = await chromium.launch();
const takes = await Promise.all(names.map(async (name) => {
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1.5 }), hash = START[name] ?? '#demo', t = new Take(name, page);
  page.setDefaultTimeout(20000); page.on('pageerror', (e) => { throw e; });
  if (START[name] !== null) {
    await page.addInitScript(() => localStorage.setItem('isocratic-theme', 'light')); await page.addInitScript(dress, STRIP);
    if (name === 'art') await page.clock.install();
    await page.goto(`file://${at('dist/isocratic.html')}${hash}`); await page.waitForSelector(hash ? '#chart' : '.start');
    if (name === 'plan') { await button(page, 'Plan a gradient').click(); await page.waitForSelector('#plan-map'); }
    if (PAIR[name]) { await button(page, 'Compare two runs').click(); await page.getByRole('menuitem', { name: PAIR[name] }).click(); await page.waitForSelector('#two'); await page.evaluate(() => document.querySelector('.toast')?.remove()); }
    if (name === 'together') { await button(page, 'See thirty runs together').click(); await page.getByText('17 Tablet lot 717').first().waitFor(); }
    if (name !== 'art') await page.waitForTimeout(250);
  }
  await scenes[name](t, page); await page.close(); return t;
}));
await browser.close();

const all = takes.flatMap((t) => t.list), reel = `${WORK}/reel.txt`;
writeFileSync(reel, `ffconcat version 1.0\n${all.flatMap(([f, n]) => Array(n).fill(`file '${f}'`)).join('\n')}\n`);
const film = at(promo ? 'dist/promo.mp4' : 'dist/film.mp4');
execFileSync('ffmpeg', ['-y', '-v', 'error', '-r', String(FPS), '-f', 'concat', '-safe', '0', '-i', reel, '-vf', 'scale=1920:1080:flags=lanczos:in_range=full:out_range=tv:out_color_matrix=bt709,format=yuv420p', '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709', '-color_range', 'tv', '-c:v', 'libx264', '-crf', '18', '-preset', 'medium', '-movflags', '+faststart', film]);
console.log(film, `${(all.reduce((s, [, n]) => s + n, 0) / FPS).toFixed(1)} s, ${all.length} pictures`, takes.map((t) => `${t.name} ${(t.list.reduce((s, [, n]) => s + n, 0) / FPS).toFixed(1)}`).join(', '));

// The same as a moving picture for the README: smaller, every third picture while something moves.
if (promo) execFileSync('ffmpeg', ['-y', '-v', 'error', '-i', film, '-vf', 'fps=12,scale=800:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=160:stats_mode=diff[p];[b][p]paletteuse=dither=none:diff_mode=rectangle', at('dist/promo.gif')]);
else if (!wanted.length) {
  const few = []; let late = 0;
  for (const [f, n] of all) { if (n === 1 && late < 2) { late++; few.at(-1)[1] += 1; continue; } late = 0; few.push([f, n]); }
  const small = `${WORK}/small`; rmSync(small, { recursive: true, force: true }); mkdirSync(small);
  writeFileSync(reel, `ffconcat version 1.0\n${few.map(([f]) => `file '${f}'\nduration 1`).join('\n')}\n`);
  execFileSync('ffmpeg', ['-y', '-v', 'error', '-f', 'concat', '-safe', '0', '-i', reel, '-vf', 'scale=1100:-2:flags=lanczos', '-fps_mode', 'passthrough', `${small}/%04d.png`]);
  const webp = at('docs/images/film.webp');
  execFileSync('img2webp', ['-loop', '0', '-min_size', ...few.flatMap(([, n], i) => ['-lossy', '-q', '74', '-m', '4', '-d', String(Math.round(n * 1000 / FPS)), `${small}/${String(i + 1).padStart(4, '0')}.png`]), '-o', webp], { stdio: 'ignore' });
  console.log(webp, `${(readFileSync(webp).length / 1e6).toFixed(1)} MB, ${few.length} pictures`);
}

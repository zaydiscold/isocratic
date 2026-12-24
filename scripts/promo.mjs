// The short film for a post: dist/promo.mp4 and dist/promo.gif. Run after build-web.sh and a build of the command line. Needs ffmpeg.
//   node scripts/promo.mjs [scene ...]
// Two passes. First the app does the work, one picture for every moment, with a real mouse. Then the pictures are cut
// together: the whole page, then straight to the detail. The frame itself never moves, so the eye stays on the data.
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { cpus } from 'node:os';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';
const at = (p) => fileURLToPath(new URL(`../${p}`, import.meta.url)), FPS = 30, WORK = at('dist/promo');
const OUT = [1920, 1080], STRIP = 132, W = 1360, H = Math.round((W * (OUT[1] - STRIP)) / OUT[0]);
const ease = (p) => (p <= 0 ? 0 : p >= 1 ? 1 : p < 0.5 ? 4 * p ** 3 : 1 - (-2 * p + 2) ** 3 / 2);

const dress = () => {
  const go = () => {
    document.head.append(Object.assign(document.createElement('style'), { textContent: `#hand{position:fixed;left:0;top:0;z-index:9999;pointer-events:none;width:30px;height:37px;filter:drop-shadow(0 2px 3px #0007)}#ring{position:fixed;left:-19px;top:-19px;width:38px;height:38px;border-radius:50%;z-index:9997;pointer-events:none;background:#1d4ed838;border:2px solid #1d4ed8;opacity:0}.toast{display:none!important}` }));
    const ring = Object.assign(document.createElement('div'), { id: 'ring' }), hand = Object.assign(document.createElement('div'), { id: 'hand', innerHTML: '<svg viewBox="0 0 26 32"><path d="M3 2v22l5.600-5 3.800 9 4.200-1.800-3.800-8.800h7.700z" fill="#14181b" stroke="#fff" stroke-width="1.800" stroke-linejoin="round"/></svg>' });
    document.body.append(ring, hand);
    for (const kind of ['pointermove', 'pointerdown']) addEventListener(kind, (e) => { hand.style.transform = `translate(${e.clientX - 3}px,${e.clientY - 2}px)`; ring.style.transform = `translate(${e.clientX}px,${e.clientY}px)`; }, true);
    addEventListener('pointerdown', () => { ring.style.opacity = 1; }, true); addEventListener('pointerup', () => { ring.style.opacity = 0; }, true);
  };
  if (document.body) go(); else addEventListener('DOMContentLoaded', go);
};

class Take {
  constructor(name, page, w, h, label) { Object.assign(this, { name, page, w, h, label, list: [], words: [], cams: [], x: w * 0.6, y: h * 0.6, dir: `${WORK}/${name}` }); mkdirSync(this.dir, { recursive: true }); }
  async frame(times = 1) { const f = `${this.dir}/${String(this.list.length).padStart(4, '0')}.jpg`; await this.page.screenshot({ path: f, type: 'jpeg', quality: 93 }); for (let i = 0; i < times; i++) this.list.push(f); }
  hold(s) { return this.frame(Math.round(s * FPS)); }
  say(text, small = this.label) { this.words.push({ from: this.list.length, text, small }); }
  /** Cuts to a detail: its middle, in points of the page, and how close. Without a detail, to the whole page. */
  cut(x = this.w / 2, y = this.h / 2, close = 1) { this.cams.push({ from: this.list.length, x, y, close }); }
  async place(x, y) { [this.x, this.y] = [x, y]; await this.page.mouse.move(x, y); }
  async glide(x, y, s = 0.5) { const [x0, y0] = [this.x, this.y], n = Math.max(2, Math.round(s * FPS)); for (let i = 1; i <= n; i++) { const e = ease(i / n); await this.place(x0 + (x - x0) * e, y0 + (y - y0) * e); await this.frame(); } }
  async click() { await this.page.mouse.down(); await this.frame(2); await this.page.mouse.up(); await this.page.waitForTimeout(120); await this.frame(); }
  async mid(target) { const b = await target.boundingBox(); return [b.x + b.width / 2, b.y + b.height / 2]; }
  async press(target, s = 0.4) { await this.glide(...await this.mid(target), s); await this.click(); }
  async in(sel, fx, fy) { const b = await this.page.locator(sel).first().boundingBox(); return [b.x + b.width * fx, b.y + b.height * fy]; }
  button(name) { return this.page.getByRole('button', { name, exact: true }).first(); }
  tab(name) { return this.page.getByRole('navigation').getByRole('button', { name }).first(); }
}
const INK = '#14181b', CARD = `*{margin:0;box-sizing:border-box}body{height:100vh;background:${INK};color:#fff;font:26px/1.45 -apple-system,"Segoe UI",system-ui,sans-serif;display:grid;place-content:center;-webkit-font-smoothing:antialiased}`;
const pair = async (page, name) => { await page.getByRole('button', { name: 'Compare two runs' }).first().click(); await page.getByRole('menuitem', { name }).click(); await page.waitForSelector('#two'); };

const SCENES = {
  // The opening of the app itself. Its clock stands until a picture has been taken.
  art: { hash: '', clock: true, label: '', async go(t, page) {
    await page.addStyleTag({ content: `html,body,#app,main{background:var(--card)!important}#app>:not(main),.start>div>:not(#art),#hand{display:none!important}#art{position:fixed!important;left:60px;top:60px;width:${W - 120}px!important;height:${H - 110}px!important;max-width:none!important;margin:0!important}` });
    t.say('Chromatography data analysis, free and in your browser.');
    for (let i = 0; i < 74; i++) { await page.clock.runFor(22); await t.frame(); }
  } },
  coffee: { hash: '#demo', async go(t, page) {
    const b = await page.locator('#chart').boundingBox(), m = (min) => [b.x + 58 + (min / 11.996) * (b.width - 72), b.y + b.height * 0.66];
    t.say('Peaks integrated, identified and quantified.'); await t.place(...m(1.4)); await t.glide(...m(3.905), 0.7); await t.frame(6);
    t.cut(b.x + b.width / 2, b.y + b.height * 0.66, 1.5); await t.glide(...m(5.998), 0.5); await t.frame(9); await t.glide(...m(8.4), 0.5); t.say('Resolution, tailing, plates and S/N for every peak.'); await t.frame(12); await t.glide(b.x + b.width * 0.62, b.y + b.height + 118, 0.7); await t.frame(8);
  } },
  merged: { hash: '#demo', async go(t, page) {
    await page.locator('.run').nth(10).click(); const row = page.locator('.table tbody tr').filter({ hasText: 'Fit' }).first(); await row.scrollIntoViewIfNeeded(); await page.waitForTimeout(200); const b = await page.locator('#chart').boundingBox(), p = (x, y) => [b.x + b.width * x, b.y + b.height * y];
    t.say('Overlapping peaks are fitted, not just cut at the valley.'); await t.place(...p(0.5, 0.9)); await t.press(row, 0.6); await t.frame(4); await page.keyboard.press('z'); await page.waitForTimeout(150);
    t.cut(b.x + b.width / 2, b.y + b.height / 2, 1.5); const [, y] = await t.mid(row); await t.place(...p(0.6, 0.12)); await t.glide(b.x + b.width * 0.45, y + 4, 0.7); await t.glide(b.x + b.width * 0.96, y + 4, 1.0); await t.frame(8);
  } },
  many: { hash: '#demo', wide: 1700, async go(t, page) {
    const b = await page.locator('#chart').boundingBox(), p = (x, y) => [b.x + b.width * x, b.y + b.height * y];
    t.say('14 injections, stacked or overlaid.'); await t.place(...p(0.4, 0.1)); await t.press(t.button('Stacked'), 0.3); await t.glide(...p(0.3, 0.45), 0.4);
    t.cut(b.x + b.width / 2, b.y + b.height / 2, 1.55); await t.glide(...p(0.4, 0.85), 0.7); await t.glide(...p(0.72, 0.35), 0.8);
    await t.button('Overlay').click(); await page.waitForTimeout(150); await t.place(...p(0.72, 0.4)); await t.glide(...p(0.3, 0.45), 1.1);
  } },
  peptide: { hash: '', async go(t, page) {
    await pair(page, 'Peptide, heat stress'); await t.button('Full height').click(); await page.waitForTimeout(150); const p = (x, y) => t.in('#two', x, y);
    t.say('GLP-1 peptide: fresh vs. 4 weeks at 40 °C.'); await t.place(...await p(0.4, 0.6)); await t.glide(...await p(0.6, 0.45), 0.7); await t.press(t.button('Small peaks'), 0.45); await t.frame(8);
    const [x, y] = await p(0.6, 0.56); t.cut(x, y, 1.7); t.say('98.1% pure, now 94.6%. Oxidation, deamidation, dimer up.'); await t.glide(...await p(0.562, 0.62), 0.6); await t.glide(...await p(0.61, 0.66), 0.5); await t.frame(6); await t.glide(...await p(0.8, 0.62), 0.8); await t.frame(8);
  } },
  mdma: { hash: '', async go(t, page) {
    await pair(page, 'Ecstasy tablets, two batches'); const p = (x, y) => t.in('#two', x, y), [x, y] = await p(0.44, 0.58);
    t.say('MDMA purity: two tablet batches, one stamp.'); await t.place(...await p(0.15, 0.7)); await t.glide(...await p(0.36, 0.6), 1.2);
    t.cut(x, y, 1.9); t.say('MDMA falls from 82.6% to 46.5% of the area. Caffeine is new.'); await t.glide(...await p(0.405, 0.7), 0.6); await t.frame(8); await t.glide(...await p(0.49, 0.7), 0.7); await t.frame(10);
  } },
  meth: { hash: '', async go(t, page) {
    await pair(page, 'Seized methamphetamine, two bags'); const p = (x, y) => t.in('#two', x, y), [x, y] = await p(0.4, 0.56);
    t.say('Seized meth: do two exhibits share a source?'); await t.place(...await p(0.1, 0.3)); await t.glide(...await p(0.33, 0.6), 1.0);
    t.cut(x, y, 1.6); t.say('Same impurities. One was cut with caffeine.'); await t.glide(...await p(0.45, 0.6), 0.6); await t.glide(...await p(0.53, 0.66), 0.6); await t.frame(10);
  } },
  lots: { hash: '', async go(t, page) {
    await page.getByRole('button', { name: 'See thirty runs together' }).first().click(); await page.getByText('17 Tablet lot 717').first().waitFor(); await page.waitForTimeout(250);
    t.say('30 production lots, aligned. The 4 that differ are flagged.'); await t.place(W * 0.42, H * 0.36); await t.glide(W * 0.34, H * 0.56, 0.7);
    // The strip of lot 713 and then that of lot 709, above it, so that the first choice does not move the second.
    for (const y of [361, 320]) { await t.glide(416, y, 0.45); await t.click(); await page.waitForTimeout(250); await t.frame(3); await t.glide(560, y + 40, 0.7); }
  } },
  spectra: { hash: '#demo', async go(t, page) {
    await t.tab('Spectra').click(); await page.waitForSelector('#spectra'); await page.waitForTimeout(300); const p = (x, y) => t.in('#spectra', x, y), [cx, cy] = await p(0.52, 0.55);
    t.say('Diode array spectra, with a peak purity check.'); await t.place(...await p(0.12, 0.8)); await t.glide(...await p(0.33, 0.6), 0.7); t.cut(cx, cy, 1.45); await t.glide(...await p(0.52, 0.78), 0.6);
    const [x, y] = await t.mid(page.locator('#wave')); await t.glide(x, y, 0.35); await page.mouse.down(); await t.glide(x, y - 34, 0.7); await t.glide(x, y + 18, 0.7); await page.mouse.up(); await t.frame(4);
  } },
  plan: { hash: '', label: 'Simulated mixture', async go(t, page) {
    await t.button('Plan a gradient').click(); await page.waitForSelector('#plan-map'); await page.waitForTimeout(250); const go = async (fx, fy, s) => t.glide(...await t.in('#plan-map', fx, fy), s);
    t.say('Method development: drag to model any gradient.'); await t.place(...await t.in('#plan-map', 0.75, 0.8)); await page.mouse.down(); await go(0.55, 0.4, 0.8); await go(0.3, 0.3, 0.8); await go(0.12, 0.7, 0.7); await page.mouse.up(); await t.press(t.button('Most room'), 0.4); await t.frame(12);
  } },
  pages: { hash: '#demo', async go(t, page) {
    t.say('Calibration, system suitability, sequences, methods.'); await t.tab('Calibration').click(); await page.waitForTimeout(250); await t.place(W * 0.3, H * 0.6); await t.glide(W * 0.55, H * 0.4, 0.7);
    for (const n of ['Checks', 'Sequence', 'Method']) { await t.press(t.tab(n), 0.3); await t.glide(W * 0.45, H * 0.45, 0.45); }
  } },
  agent: { label: '', async go(t, page) {
    const cmd = 'isocratic process demo', text = spawnSync(at('target/release/isocratic'), ['process', 'demo'], { encoding: 'utf8', env: { ...process.env, NO_COLOR: '1' } }).stdout.split('\n').slice(0, 23);
    await page.setContent(`<style>*{margin:0;box-sizing:border-box}body{background:#0d1012;color:#cfd8dc;font:20px/1.38 ui-monospace,Menlo,monospace;padding:22px 34px;height:100vh;overflow:hidden}pre{font:inherit}b{color:#7fd4b0;font-weight:400}i{color:#fff;font-style:normal}</style><pre><b>$ </b><i id="c"></i><span id="o"></span></pre>`);
    t.say('Or script it: a command line and 23 tools for agents.');
    for (let i = 1; i <= cmd.length; i += 2) { await page.evaluate((s) => { document.querySelector('#c').textContent = s; }, cmd.slice(0, i + 1)); await t.frame(); }
    await t.frame(4); for (let i = 1; i <= text.length; i++) { await page.evaluate((s) => { document.querySelector('#o').textContent = s; }, `\n\n${text.slice(0, i).join('\n')}`); await t.frame(2); }
    await t.hold(0.4);
  } },
  // Catalogue and contract prices for one license, often with instrument control, which Isocratic does not do.
  price: { full: true, async go(t, page) {
    const rows = [['Agilent OpenLab CDS', '$14,150'], ['Thermo Chromeleon', '$4,460'], ['Cytiva UNICORN', '$3,796'], ['Shimadzu LabSolutions', '$3,708'], ['Isocratic', '$0']];
    await page.setContent(`<style>${CARD}h1{font-size:52px;letter-spacing:-.03em;margin-bottom:24px}div{display:flex;justify-content:space-between;width:900px;padding:13px 0;border-top:1px solid #ffffff24;font-size:36px;color:#a3b0b6;opacity:0;font-variant-numeric:tabular-nums}div:last-of-type{color:#fff;font-weight:700;font-size:52px}p{font-size:18px;color:#7f8d93;margin-top:20px}</style><h1>What a license costs</h1>${rows.map(([n, v]) => `<div><span>${n}</span><span>${v}</span></div>`).join('')}<p>List or contract price for one license, read 24 December 2026. Theirs can also run the instrument. Isocratic does not.</p>`);
    for (let f = 0; f < 50; f++) { await page.evaluate((n) => document.querySelectorAll('div').forEach((d, i) => { const p = Math.max(0, Math.min(1, (n - 3 - i * 7) / 9)), e = 1 - (1 - p) ** 3; d.style.opacity = e; d.style.transform = `translateX(${(1 - e) * 46}px)`; }), f); await t.frame(); }
    await t.hold(1.2);
  } },
  end: { full: true, async go(t, page) {
    await page.setContent(`<style>${CARD}body{text-align:center;justify-items:center}img{width:128px;margin-bottom:22px}h1{font-size:78px;letter-spacing:-.035em;line-height:1.1;margin-bottom:10px}p{color:#a3b0b6;font-size:29px}b{color:#fff;font-weight:650;margin-top:28px;font-size:44px;letter-spacing:-.02em}</style><img src="data:image/svg+xml;base64,${readFileSync(at('docs/images/icon.svg')).toString('base64')}"><h1>Isocratic</h1><p>Free and open source. Your files stay on your computer.</p><b>isocratic.zayd.wtf</b>`);
    await t.hold(2.2);
  } },
};

rmSync(WORK, { recursive: true, force: true }); mkdirSync(WORK, { recursive: true });
const wanted = process.argv.slice(2), names = Object.keys(SCENES).filter((n) => !wanted.length || wanted.includes(n)), browser = await chromium.launch(), takes = await Promise.all(names.map(async (name) => {
  const s = SCENES[name], w = s.wide ?? W, h = Math.round((w * (s.full ? OUT[1] : OUT[1] - STRIP)) / OUT[0]), page = await browser.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: 2 }), t = new Take(name, page, w, h, s.label ?? 'Example data'); page.setDefaultTimeout(30000); page.on('pageerror', (e) => { throw e; });
  if (s.hash != null) {
    await page.addInitScript((v) => localStorage.setItem('isocratic-theme', v), s.dark ? 'dark' : 'light'); await page.addInitScript(dress);
    if (s.clock) { await page.clock.install({ time: 0 }); await page.clock.pauseAt(1000); }
    await page.goto(`file://${at('dist/isocratic.html')}${s.hash}`); await page.waitForSelector(s.hash ? '#chart' : '.start'); if (!s.clock) await page.waitForTimeout(300);
  }
  await s.go(t, page); await page.close(); return t;
}));

// The second pass sets each picture under its words, whole or cut to a detail.
const film = []; takes.forEach((t, k) => t.list.forEach((f, i) => film.push({ k, i })));
const HTML = `<!doctype html><meta charset="utf-8"><style>*{margin:0;box-sizing:border-box}body{width:${OUT[0]}px;height:${OUT[1]}px;overflow:hidden;background:${INK}}#shot{position:absolute;left:0;right:0;bottom:0;overflow:hidden}#shot img{position:absolute;left:0;top:0;transform-origin:0 0}#strip{position:absolute;inset:0 0 auto 0;height:${STRIP}px;background:${INK};color:#fff;display:flex;align-items:center;justify-content:space-between;padding:0 48px;font:650 56px/1 -apple-system,"Segoe UI",system-ui,sans-serif;letter-spacing:-.028em;white-space:nowrap}#strip small{font:400 26px/1 -apple-system,system-ui,sans-serif;letter-spacing:0;color:#93a1a8}</style><div id="strip"><span></span><small></small></div><div id="shot"><img></div>`;
writeFileSync(`${WORK}/stage.html`, HTML); mkdirSync(`${WORK}/out`);
let next = 0;
await Promise.all(Array.from({ length: Math.min(8, Math.max(2, cpus().length - 4)) }, async () => {
  const page = await browser.newPage({ viewport: { width: OUT[0], height: OUT[1] } }); await page.goto(`file://${WORK}/stage.html`);
  for (let n = next++; n < film.length; n = next++) {
    const { k, i } = film[n], t = takes[k], last = (list) => list.findLast((x) => x.from <= i), c = last(t.cams) ?? { x: t.w / 2, y: t.h / 2, close: 1 }, say = last(t.words), z = (OUT[0] / t.w) * c.close, inside = (mid, all) => Math.max(0, Math.min(all - all / c.close, mid - all / c.close / 2));
    await page.evaluate(async (p) => {
      const shot = document.getElementById('shot'), img = shot.firstChild, [big, small] = document.getElementById('strip').children; shot.style.top = `${p.top}px`;
      if (img.src !== p.src) { img.src = p.src; await img.decode(); } img.style.width = `${p.w}px`; img.style.transform = `scale(${p.z}) translate(${-p.x}px,${-p.y}px)`;
      const e = 1 - (1 - Math.min(1, (p.age + 1) / 6)) ** 3; big.textContent = p.text; small.textContent = p.small; big.style.opacity = e;
    }, { src: `file://${t.list[i]}`, top: SCENES[t.name].full ? 0 : STRIP, w: t.w, z, x: inside(c.x, t.w), y: inside(c.y, t.h), text: say?.text ?? '', small: say?.small ?? '', age: say ? i - say.from : 9 });
    await page.screenshot({ path: `${WORK}/out/${String(n).padStart(5, '0')}.jpg`, type: 'jpeg', quality: 95 });
  }
}));
await browser.close();
const mp4 = at(wanted.length ? 'dist/promo-part.mp4' : 'dist/promo.mp4');
execFileSync('ffmpeg', ['-y', '-v', 'error', '-r', String(FPS), '-i', `${WORK}/out/%05d.jpg`, '-vf', 'scale=in_range=full:out_range=tv:out_color_matrix=bt709,format=yuv420p', '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709', '-color_range', 'tv', '-c:v', 'libx264', '-crf', '18', '-preset', 'medium', '-movflags', '+faststart', mp4]);
console.log(mp4, `${(film.length / FPS).toFixed(1)} s`, takes.map((t) => `${t.name} ${(t.list.length / FPS).toFixed(1)}`).join(', '));
if (!wanted.length) execFileSync('ffmpeg', ['-y', '-v', 'error', '-i', mp4, '-vf', 'fps=10,scale=720:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=128:stats_mode=diff[p];[b][p]paletteuse=dither=none:diff_mode=rectangle', at('dist/promo.gif')]);

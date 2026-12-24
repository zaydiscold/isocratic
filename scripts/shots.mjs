// Takes the pictures in docs/images from the built-in demo. Run after build-web.sh.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';
const at = (p) => fileURLToPath(new URL(`../${p}`, import.meta.url));
const out = process.argv[2] ?? at('docs/images');
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1440, height: 880 }, deviceScaleFactor: 2 });
const shot = async (name, clip) => { await page.mouse.move(5, 5); await page.waitForTimeout(120); await page.screenshot({ path: `${out}/${name}.png`, clip }); };
// Small pictures show only the main panel, all in the same 8 by 5 shape.
const part = async (name, width) => {
  await page.setViewportSize({ width, height: 880 }); await page.waitForTimeout(120);
  const m = await page.locator('main').boundingBox();
  await shot(name, { x: m.x, y: m.y, width: m.width, height: Math.min(m.height, m.width * 0.625) });
  await page.setViewportSize({ width: 1440, height: 880 });
};
const open = async (theme) => {
  await page.addInitScript((t) => localStorage.setItem('isocratic-theme', t), theme);
  await page.goto(`file://${at('dist/isocratic.html')}#demo`); await page.reload(); await page.waitForSelector('#chart'); await page.waitForTimeout(150);
};
const tab = (name) => page.getByRole('navigation').getByRole('button', { name }).click();
await open('light'); await shot('review-light');
await tab('Spectra'); await page.setViewportSize({ width: 1440, height: 900 }); await shot('spectra'); await page.setViewportSize({ width: 1440, height: 880 });
await tab('Together'); await part('together', 1440);
await tab('Calibration'); await part('calibration', 1300);
await tab('Checks'); await part('checks', 1300);
// Two merged peaks in the black tea, each with its own curve.
await tab('Review'); await page.locator('.run').nth(10).click();
await page.locator('.table tbody tr').filter({ hasText: 'Fit' }).first().click();
await page.keyboard.press('z'); await part('merged-peaks', 1440);
await open('dark'); await page.getByRole('button', { name: 'Stacked' }).click(); await part('stacked-dark', 1440);
// A stressed peptide against a fresh one.
await page.goto('about:blank'); await page.goto(`file://${at('dist/isocratic.html')}`); await page.evaluate(() => { document.documentElement.dataset.theme = 'light'; });
await page.getByRole('button', { name: 'Compare two runs' }).click(); await page.getByRole('menuitem', { name: 'Peptide, heat stress' }).click(); await page.waitForSelector('#two'); await page.waitForTimeout(150);
{ const m = await page.locator('main').boundingBox(); await shot('compare', { x: m.x, y: m.y, width: m.width, height: 588 }); }
// The plan for the next gradient, from its own example runs.
await open('light'); await page.keyboard.press('ControlOrMeta+k'); await page.keyboard.type('scouting'); await page.keyboard.press('Enter'); await page.waitForSelector('#plan-map');
{ const m = await page.locator('main').boundingBox(); await shot('plan', { x: m.x, y: m.y + 46, width: m.width, height: 560 }); }
// The picture that a link to the page shows, 1200 by 630.
{
  const data = (f, type) => `data:${type};base64,${readFileSync(f).toString('base64')}`;
  const card = await browser.newPage({ viewport: { width: 1200, height: 630 } });
  await card.setContent(`<style>*{margin:0}body{width:1200px;height:630px;overflow:hidden;background:#e9edee;color:#14181b;font:26px/1.35 -apple-system,"Segoe UI",system-ui,sans-serif}
    .words{position:absolute;left:56px;top:44px;right:56px;display:flex;align-items:center;gap:24px}.words img{width:76px}h1{white-space:nowrap;font-size:40px;letter-spacing:-.025em;line-height:1.1}p{color:#4f5a60;margin-top:6px}
    .shot{position:absolute;left:56px;top:176px;width:1088px;border-radius:12px;border:1px solid #cfd7d9}</style>
    <div class="words"><img src="${data(at('docs/images/icon.svg'), 'image/svg+xml')}"><div><h1>Open your chromatograms without the vendor’s software</h1><p>Isocratic. Free, open source, and your files stay on your computer.</p></div></div><img class="shot" src="${data(`${out}/review-light.png`, 'image/png')}">`);
  await card.waitForTimeout(200); await card.screenshot({ path: `${out}/social.png` });
}
await browser.close();

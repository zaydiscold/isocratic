// Takes the pictures in docs/images from the built-in demo. Run after build-web.sh.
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
// The plan for the next gradient, from its own made-up runs.
await open('light'); await page.keyboard.press('ControlOrMeta+k'); await page.keyboard.type('scouting'); await page.keyboard.press('Enter'); await page.waitForSelector('#plan-map');
{ const m = await page.locator('main').boundingBox(); await shot('plan', { x: m.x, y: m.y + 46, width: m.width, height: 560 }); }
await browser.close();

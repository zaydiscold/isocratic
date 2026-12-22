// Takes the pictures in docs/images from the built-in demo. Run after build-web.sh.
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';
const at = (p) => fileURLToPath(new URL(`../${p}`, import.meta.url));
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1440, height: 880 }, deviceScaleFactor: 2 });
const shot = async (name, clip) => { await page.mouse.move(5, 5); await page.waitForTimeout(80); await page.screenshot({ path: at(`docs/images/${name}.png`), clip }); };
// Small pictures show only the main panel, all in the same 8 by 5 shape.
const part = async (name, width) => {
  await page.setViewportSize({ width, height: 880 }); await page.waitForTimeout(80);
  const m = await page.locator('main').boundingBox();
  await shot(name, { x: m.x, y: m.y, width: m.width, height: m.width * 0.625 });
  await page.setViewportSize({ width: 1440, height: 880 });
};
const theme = (t) => page.evaluate((v) => { document.documentElement.dataset.theme = v; dispatchEvent(new Event('resize')); }, t);
const tab = (name) => page.getByRole('tab', { name }).click();
await page.goto(`file://${at('dist/isocratic.html')}#demo`);
await page.waitForSelector('#chart');
await theme('light'); await shot('review-light');
await theme('dark'); await page.getByRole('button', { name: 'Stacked' }).click(); await part('stacked-dark', 1440);
await theme('light'); await page.getByRole('button', { name: 'One', exact: true }).click();
await tab('Calibration'); await part('calibration', 1300);
await tab('Checks'); await part('checks', 1180);
// Two merged peaks in the black tea, each with its own curve.
await tab('Method'); await page.getByRole('button', { name: 'Fit', exact: true }).click(); await tab('Review');
await page.locator('.run').nth(10).click();
const box = await page.locator('#chart').boundingBox(), x = (t) => box.x + 54 + (t / 11.996) * (box.width - 68);
await page.mouse.move(x(1.55), box.y + box.height / 2); await page.mouse.down(); await page.mouse.move(x(2.75), box.y + box.height / 2, { steps: 4 }); await page.mouse.up();
await page.locator('.table tbody tr').nth(1).click();
await part('merged-peaks', 1440);
await browser.close();

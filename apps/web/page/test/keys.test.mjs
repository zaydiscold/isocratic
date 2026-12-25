// The keys beside a command are those of the computer the page is open on.
import assert from 'node:assert/strict';
import { check, tab } from './page.mjs';

for (const [system, find, saveAs] of [['MacIntel', '⌘K', '⌘S'], ['Win32', 'Ctrl K', 'Ctrl S'], ['Linux x86_64', 'Ctrl K', 'Ctrl S']]) check(`the keys of ${system}`, '#demo', async (page) => {
  await page.addInitScript((name) => Object.defineProperty(Navigator.prototype, 'platform', { get: () => name }), system); await page.reload(); await page.waitForSelector('#chart');
  assert.equal(await page.locator('.find kbd').innerText(), find);
  await page.keyboard.press('Control+k'); assert.equal(await page.locator('#commands li', { hasText: 'Save project' }).first().locator('kbd').innerText(), saveAs);
});

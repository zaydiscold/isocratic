// Agents at an open window: a stand-in for the desktop app asks the questions, a person's real
// clicks answer them. Pictures for the eye go to the folder in ISOCRATIC_SHOTS, when it is set.
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe } from 'node:test';
import { check as plain, cli, command, out, press, tab, undo, amounts } from './page.mjs';

/** What the page sees of the desktop app. `ask` plays the agent, `door` says whether it is open. */
function bridge() {
  const hear = {}, open = new Map(); let id = 0, place = null;
  const fake = window.fake = {
    door: false, said: [], saved: '',
    ask: (ask, args = {}, name = 'Study helper') => new Promise((done) => { open.set(++id, done); hear['agent-ask']({ payload: { id, ask, args, agent: { name, version: '2.1' } } }); }),
    menu: (payload) => { for (const f of hear.menus) f({ payload }); },
  };
  hear.menus = [];
  window.__TAURI__ = {
    core: { invoke: async (name, a) => {
      fake.said.push(name);
      if (name === 'let_agents_in') { fake.door = a.on; return; }
      if (name === 'agent_reply') { const done = open.get(a.id); open.delete(a.id); done(JSON.parse(JSON.stringify(a))); return; }
      if (name === 'waiting_projects') return [];
      if (name === 'choose_place') return place = { id: 0, name: 'demo' };
      if (name === 'save_text') { fake.saved = a.body; return; }
    } },
    event: { listen: async (name, act) => { if (name === 'menu') hear.menus.push(act); else hear[name] = act; } },
    window: { getCurrentWindow: () => ({ onCloseRequested: async () => {} }) },
    dialog: { message: async () => {} },
  };
}
const check = (name, hash, run, viewport) => plain(name, hash, run, viewport, bridge);
const raw = (page, ask, args, name) => page.evaluate(([a, b, c]) => window.fake.ask(a, b, c), [ask, args, name ?? undefined]);
const asks = async (page, ask, args, name) => { const { ok, error } = await raw(page, ask, args, name); assert.equal(error, undefined); return ok; };
const refused = async (page, ask, args, pattern) => assert.match((await raw(page, ask, args)).error ?? 'it was answered', pattern);
const letIn = async (page) => { await press(page, 'Let agents in'); await page.locator('.choice').getByRole('button', { name: 'Let agents in' }).click(); await page.locator('#agents').waitFor(); };
/** A person who has not touched anything for a while. */
const rest = (page) => page.waitForTimeout(3100);
/** Every result on the page. The marks for how steady each is come a moment later, so they are left out. */
const everything = async (page) => { await tab(page, 'Results'); return (await page.locator('.page tbody').first().innerText()).replace(/ [○◐●◯]/g, ''); };
const card = (page) => page.locator('#suggested');
const HANDS = [{ run: 9, edit: { kind: 'set', start_min: 8.2, end_min: 8.7 } }];
const suggest = async (page, changes = HANDS, reason = 'The baseline starts inside the peak') => asks(page, 'propose', { state: (await asks(page, 'status')).state, reason, changes });
const shot = (page, name) => process.env.ISOCRATIC_SHOTS && page.screenshot({ path: join(process.env.ISOCRATIC_SHOTS, name) });

describe('agents at the window', { concurrency: 3 }, () => {

plain('the browser version offers agents nothing', '#demo', async (page) => {
  assert.equal(await page.getByText(/agents/i).count(), 0);
});

check('the door is shut until the person opens it, and shut again when they stop', '#demo', async (page) => {
  assert.equal(await page.evaluate(() => window.fake.door), false);
  await refused(page, 'status', {}, /shut agents out/);
  await press(page, 'Let agents in'); await press(page, 'Cancel');
  assert.equal(await page.evaluate(() => window.fake.door), false);
  // The same from the menu of the app.
  await page.evaluate(() => window.fake.menu('agents')); await page.locator('.choice').getByRole('button', { name: 'Let agents in' }).click();
  await page.locator('#agents').waitFor();
  assert.equal(await page.evaluate(() => window.fake.door), true);
  const s = await asks(page, 'status');
  assert.match(await page.locator('#agents').innerText(), /Study helper can see this window/);
  assert.equal(s.runs.rows.length, 14); assert.match(s.state, /^[0-9a-f]{12}$/);
  await press(page, 'Stop');
  assert.equal(await page.locator('#agents').count(), 0);
  assert.equal(await page.evaluate(() => window.fake.door), false);
  await refused(page, 'status', {}, /shut agents out/);
});

check('an agent is told when nothing is open', '', async (page) => {
  await letIn(page);
  assert.match((await asks(page, 'status')).note, /Nothing is open/);
  assert.match((await asks(page, 'look')).note, /Nothing is open/);
  await refused(page, 'show', { run: 1 }, /nothing is open/);
  await refused(page, 'propose', { state: '', reason: 'x', changes: HANDS }, /nothing is open/);
});

check('showing a place moves the view when the person rests, and only offers when they work', '#demo', async (page) => {
  await letIn(page);
  const before = await asks(page, 'status');
  const held = await asks(page, 'show', { run: 7, compound: 'Theobromine' });
  assert.equal(held.shown, false); assert.equal((await asks(page, 'status')).run, before.run);
  await page.getByRole('button', { name: /^Show me run 7/ }).click();
  let s = await asks(page, 'status');
  assert.equal(s.run, 7); assert.equal(s.selected.compound, 'Theobromine'); assert.ok(s.view.from < s.selected.retention_min && s.selected.retention_min < s.view.to);
  await press(page, 'Back to my view');
  assert.equal((await asks(page, 'status')).run, before.run);
  await rest(page);
  assert.equal((await asks(page, 'show', { run: 2, from: 5, to: 6 })).shown, true);
  s = await asks(page, 'status'); assert.equal(s.run, 2); assert.deepEqual([s.view.from, s.view.to], [5, 6]);
  assert.equal((await asks(page, 'show', { page: 'results' })).page, 'results');
  await refused(page, 'show', { run: 99 }, /no run 99.*has 14/);
  await refused(page, 'show', { compound: 'Cafeine' }, /no compound Cafeine.*Caffeine/);
  await refused(page, 'show', { peak: 1, from: 2 }, /choose one/);
  // Looking is not changing.
  assert.equal(s.state, before.state);
});

check('looking brings the picture and the numbers of what is on the screen', '#demo', async (page) => {
  await letIn(page); await rest(page); await asks(page, 'show', { run: 9 });
  const see = await asks(page, 'look');
  assert.equal(Buffer.from(see.picture, 'base64').subarray(1, 4).toString(), 'PNG');
  const caffeine = see.peaks.rows.find((r) => r[1] === 'Caffeine');
  assert.equal(String(caffeine[5]).slice(0, 5), (await amounts(page, 'Filter coffee'))[5].slice(0, 5));
  const { text } = await asks(page, 'look');
  assert.match(text, /Filter coffee/); assert.ok(text.length <= 6000);
});

check('a suggestion changes nothing until a real click accepts it, and undo brings every number back', '#demo', async (page) => {
  const first = await everything(page); await tab(page, 'Review');
  await letIn(page);
  const { state } = await asks(page, 'status'), p = await suggest(page);
  assert.equal(p.status, 'waiting'); assert.equal((await asks(page, 'status')).state, state);
  const [row] = p.amounts.rows; assert.equal(row[0], 9); assert.notEqual(row[3], row[4]);
  // The same warning, with the same number, as try_changes gives.
  assert.match(p.new_warnings[0], /end of the suggested baseline lies 4\.007 above the one there now, 5% of the height/);
  // A script cannot press the button.
  await card(page).getByRole('button', { name: 'Accept' }).evaluate((b) => { b.click(); b.dispatchEvent(new MouseEvent('click', { bubbles: true })); });
  assert.equal((await asks(page, 'proposal', { proposal: p.proposal })).status, 'waiting');
  await card(page).getByRole('textbox').fill('Looks right'); await card(page).getByRole('button', { name: 'Accept' }).click();
  const after = await asks(page, 'proposal', { proposal: p.proposal });
  assert.equal(after.status, 'accepted'); assert.equal(after.note, 'Looks right'); assert.notEqual(after.state, state);
  assert.notEqual(await everything(page), first);
  await press(page, 'Save');
  await page.waitForFunction(() => window.fake.saved);
  const project = JSON.parse(await page.evaluate(() => window.fake.saved)), { entry } = project.trail.find((t) => t.entry.action === 'Accept agent suggestion');
  assert.equal(entry.who, 'Analyst'); assert.deepEqual(entry.agent, { name: 'Study helper', version: '2.1', name_is: 'claimed' });
  assert.deepEqual(entry.changes, HANDS); assert.equal(entry.note, 'Looks right');
  await undo(page);
  assert.equal(await everything(page), first); assert.equal((await asks(page, 'status')).state, state);
});

check('refused, withdrawn and outdated suggestions say so', '#demo', async (page) => {
  await letIn(page);
  const a = await suggest(page);
  await card(page).getByRole('textbox').fill('The baseline is fine'); await card(page).getByRole('button', { name: 'Refuse', exact: true }).click();
  const no = await asks(page, 'proposal', { proposal: a.proposal }); assert.equal(no.status, 'refused'); assert.equal(no.note, 'The baseline is fine');
  const { state } = await asks(page, 'status');
  await refused(page, 'propose', { state, reason: 'again', changes: HANDS }, /refused exactly this/);
  const b = await suggest(page, [{ setting: 'overlap', value: 'drop' }], 'Try a drop line');
  assert.equal((await asks(page, 'proposal', { proposal: b.proposal, withdraw: true })).status, 'withdrawn'); assert.equal(await card(page).count(), 0);
  const c = await suggest(page, [{ compound: 'Caffeine', window_min: 0.01 }], 'A tighter window');
  await page.keyboard.press('Delete');
  assert.equal((await asks(page, 'proposal', { proposal: c.proposal })).status, 'stale'); assert.equal(await card(page).count(), 0);
  await refused(page, 'propose', { state, reason: 'old', changes: HANDS }, /has changed since/);
});

check('wrong suggestions are turned away and leave no mark', '#demo', async (page) => {
  await letIn(page);
  const { state } = await asks(page, 'status'), t = (changes, pattern, reason = 'why') => refused(page, 'propose', { state, reason, changes }, pattern);
  await t([], /1 to 50/); await t(null, /1 to 50/); await t([null], /one thing/); await t([{ run: 1 }], /one thing/);
  await t([{ run: 99, clear_edit: 1 }], /no run 99/); await t([{ run: 1, clear_edit: 1 }], /no hand edit 1/);
  await t([{ run: 1, edit: { kind: 'toString' } }], /set, split or remove/); await t([{ run: 1, edit: { kind: 'set', start_min: '5', end_min: 6 } }], /start_min must be a number/);
  await t([{ compound: 'Cafeine', window_min: 0.1 }], /not in the method/); await t([{ setting: 'constructor', value: 1 }], /needs a setting/);
  await t([{ setting: 'curve', value: 'Wavy' }], /./); await t([{ setting: 'slope', value: 'steep' }], /./);
  await t([{ setting: 'curve', value: 'linear' }], /no difference/); await t(HANDS, /reason is empty/, ' ');
  assert.equal((await asks(page, 'status')).state, state); assert.equal(await card(page).count(), 0);
  const names = ['<img src=x onerror=alert(1)>', 'x'.repeat(500)];
  for (const [i, name] of names.entries()) await asks(page, 'propose', { state, reason: `${name} ${i}`, changes: [{ compound: 'Caffeine', retention_min: 10.5 + i / 10 }] }, name);
  assert.equal(await page.locator('#suggested img').count(), 0); assert.match(await card(page).innerText(), /<img src=x/);
  await suggest(page, [{ compound: 'Caffeine', retention_min: 10.8 }]);
  await t([{ compound: 'Caffeine', retention_min: 10.9 }], /3 suggestions are waiting/);
  await press(page, 'Refuse all and stop');
  assert.equal(await page.evaluate(() => window.fake.door), false); assert.equal(await card(page).count(), 0);
});

check('three hundred random questions change nothing without a person', '#demo', async (page) => {
  await letIn(page);
  const same = await page.evaluate(async () => {
    let r = 11; const n = (k) => { r = (r * 48271) % 2147483647; return r % k; }, any = () => [null, -1, 0, 3, 1e308, 'x', '__proto__', [], {}, true, 5.5][n(11)];
    const { state } = (await window.fake.ask('status')).ok;
    for (let i = 0; i < 300; i++) await window.fake.ask(['status', 'show', 'look', 'propose', 'proposal', 'accept', 'toString'][n(7)], { state, reason: any(), run: any(), page: any(), peak: any(), from: any(), to: any(), compound: any(), proposal: any(), withdraw: any(), changes: [{ run: n(9), [['edit', 'leave_out', 'setting', 'compound', 'clear_edit'][n(5)]]: any(), value: any(), window_min: any() }] });
    return state === (await window.fake.ask('status')).ok.state;
  });
  assert.ok(same);
});

check('the seal still holds and the report counts what a person accepted from an agent', '#demo', async (page) => {
  await letIn(page); await suggest(page); await card(page).getByRole('button', { name: 'Accept' }).click();
  await press(page, 'Save'); await page.waitForFunction(() => window.fake.saved);
  const file = join(out, 'agent.isocratic'); writeFileSync(file, await page.evaluate(() => window.fake.saved));
  assert.match(cli('verify', file), /./);
  assert.match(cli('process', file), /Caffeine/);
});

for (const [name, viewport] of [['wide', { width: 1440, height: 900 }], ['phone', { width: 390, height: 844 }]]) check(`the card fits a ${name} window, light and dark`, '#demo', async (page) => {
  if (name === 'phone') { await page.evaluate(() => window.fake.menu('agents')); await page.locator('.choice').getByRole('button', { name: 'Let agents in' }).click(); } else await letIn(page);
  await suggest(page);
  for (const theme of ['light', 'dark']) {
    if (theme === 'dark') await command(page, 'Switch light or dark');
    const box = await card(page).boundingBox();
    assert.ok(box.x >= 0 && box.y >= 0 && box.x + box.width <= viewport.width && box.y + box.height <= viewport.height, JSON.stringify(box));
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    assert.ok(await card(page).evaluate((c) => c.scrollWidth <= c.clientWidth), 'nothing in the card is cut off');
    await shot(page, `page-${name}-${theme}.png`);
  }
  await page.locator('#suggested').getByRole('button', { name: 'Refuse', exact: true }).click();
  await suggest(page, [{ run: 2, leave_out: 'Caffeine' }], 'This standard lies away from the others');
  await shot(page, `page-${name}-curve.png`);
}, viewport);

});

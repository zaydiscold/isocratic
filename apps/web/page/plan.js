// The engine calls and their caches, the browser's dialogs and the two canvases.
import { call } from './engine.js';
import { askRuns, bloodDoes } from './acts.js';
import { bloodDraws } from './blood.js';
import { $, grow, overlay, say, toast } from './view.js';
import { colourAt, colours, fitCanvas, ink } from './plot.js';
import { S, change, copyTable, openScouting, redo, undo } from './work.js';
import { render } from './app.js';

const G = { live: null, key: '', out: null, problem: null, lookKey: '', look: null, map: null, chart: null };
const planNow = () => S.method.plan ?? askRuns('planEmpty');
const planPalette = () => Array.from({ length: 8 }, (_, i) => colourAt(i));
const planFiles = () => S.runs.map(({ run: { sha256, file, injection } }) => ({ sha256, file, injection }));
function proposeRows(p) {
  const files = planFiles(), runs = askRuns('planMatch', p, files);
  return runs ? askRuns('planMatch', p, files, call('plan_match', { runs }).rows) : [];
}
export const openPlanDemo = () => openScouting().then(planOpened);
function planOpened(result) {
  if (result !== false || !S.method.plan) return;
  S.method.plan.compounds = proposeRows(S.method.plan);
  S.dirty = false; render();
}

function askEngine(p) {
  const { try: _, ...rest } = p, key = JSON.stringify(rest);
  if (key !== G.key) {
    Object.assign(G, { key, out: null, problem: null, lookKey: '', look: null, live: null });
    try { G.out = call('plan', { plan: rest, map: {} }); } catch (e) { G.problem = e.message; }
  }
  if (G.out) lookInto(p, p.try);
}
/** One gradient in full. Without one of the person's own, the proposal is shown. */
function lookInto(p, program) {
  const want = program ?? askRuns('planChosen', G.out.map), key = JSON.stringify(want);
  if (key === G.lookKey) return;
  G.lookKey = key;
  try { G.look = call('plan', { plan: { ...p, try: want } }).try; } catch (e) { G.look = null; toast(e.message); }
}

function planAct(action, detail, plan, match, clear) {
  if (clear) G.live = null;
  change(action, detail, () => { if (match) plan.compounds = proposeRows(plan); S.method.plan = plan; });
}
const tryIt = (program) => bloodDoes(['planEdit', 'try', program]);
function chooseScouts(free) {
  const checked = () => [...box.querySelectorAll('input')].map((input) => input.checked);
  const box = grow(askRuns('planDialog', free), {
    planCount: () => { const n = checked().filter(Boolean).length, done = box.querySelector('button'); done.textContent = askRuns('planUse', n); done.disabled = !n; },
    planUse: () => { const on = checked(); close(); bloodDoes(['planEdit', 'add', free.filter((_, i) => on[i])]); },
  });
  const close = overlay(box);
}
function planScreen() {
  const p = planNow(), files = planFiles();
  askRuns('deed', 'planSync', [p, files], null);
  if (askRuns('planMissing', p)) Object.assign(G, { key: '', out: null, problem: null, look: null, lookKey: '' }); else askEngine(p);
  requestAnimationFrame(paintPlan);
  return grow(askRuns('planPage', p, files, G.out, G.look, G.problem, !S.past.length, !S.next.length, planPalette()),
    { planUndo: undo, planRedo: redo, planChoose: chooseScouts, planDemo: openPlanDemo, planCopy: copyTable, planTry: tryIt });
}
export const planPage = () => extraPage(planScreen);

function paintPlan() {
  if (S.tab !== 'Plan' || !G.out) return;
  paintPlanMap(); paintPlanChart();
}
let planWaits = false;
const planSoon = () => { if (planWaits) return; planWaits = true; requestAnimationFrame(() => { planWaits = false; paintPlan(); }); };
addEventListener('resize', planSoon);

function paintPlanMap() {
  const canvas = $('#plan-map'); if (!canvas) return;
  bindPlanMap(canvas);
  const { ctx, w, h } = fitCanvas(canvas);
  G.map = bloodDraws(ctx, 'planMap', w, h, G.out.map, G.out.goal, G.live ?? G.look?.program, { ...colours(), good: ink('good'), warn: ink('warn') });
}
function bindPlanMap(canvas) {
  if (canvas.bound) return;
  canvas.bound = true;
  let down = false;
  const cell = (e) => { const b = canvas.getBoundingClientRect(), g = G.map, i = Math.floor((e.clientX - b.left - g.box.l) / g.cw), j = Math.floor((g.box.b - (e.clientY - b.top)) / g.ch); return i < 0 || j < 0 || i >= g.nx || j >= g.ny ? null : [i, j]; };
  const to = ([i, j]) => { const m = G.out.map; return [[0, m.start[j]], [m.minutes[i], m.end]]; };
  canvas.addEventListener('pointerdown', (e) => { if (e.button) return; const q = cell(e); if (!q) return; down = true; canvas.setPointerCapture(e.pointerId); if (e.pointerType === 'mouse') tryLive(to(q)); });
  canvas.addEventListener('pointermove', (e) => { const q = cell(e); canvas.style.cursor = q ? 'pointer' : 'default'; if (down && q && e.pointerType === 'mouse') tryLive(to(q)); });
  canvas.addEventListener('pointerup', (e) => { if (!down) return; down = false; const q = cell(e); if (q) tryIt(to(q)); else settleLive(); });
  canvas.addEventListener('pointercancel', () => { down = false; dropLive(); });
  canvas.addEventListener('keydown', (e) => {
    if (!['ArrowRight', 'ArrowLeft', 'ArrowUp', 'ArrowDown'].includes(e.key)) return;
    e.preventDefault();
    const m = G.out.map, [program, index] = askRuns('planMove', m.minutes, m.start, m.end, G.live ?? G.look?.program, e.key);
    tryLive(program); say(askRuns('planSay', program, m.words[index]));
  });
  // Walking with the keys is one change, made when the person moves on.
  canvas.addEventListener('blur', settleLive);
}
/** Shows a gradient while it is being dragged, without making it a change yet. */
function tryLive(program) {
  G.live = program; lookInto(planNow(), program);
  const words = $('#plan-words'), box = $('#plan-try');
  if (words) words.replaceChildren(...[grow(askRuns('planSummary', planNow(), G.look))].flat());
  if (box) box.value = askRuns('planWords', program, true);
  planSoon();
}
const settleLive = () => { if (G.live && S.tab === 'Plan') { const g = G.live; if (JSON.stringify(g) !== JSON.stringify(planNow().try)) tryIt(g); else G.live = null; } };
const dropLive = () => { G.live = null; if (S.tab === 'Plan') render(); };

function paintPlanChart() {
  const canvas = $('#plan-chart'); if (!canvas) return;
  bindPlanChart(canvas);
  const { ctx, w, h } = fitCanvas(canvas);
  G.chart = bloodDraws(ctx, 'planChart', w, h, G.look, G.live ?? G.look?.program, G.held?.x1, colours(), planPalette());
}
function bindPlanChart(canvas) {
  if (canvas.bound) return;
  canvas.bound = true;
  const spot = (e) => { const b = canvas.getBoundingClientRect(); return [e.clientX - b.left, e.clientY - b.top]; };
  const under = (e) => { const g = G.chart, [x, y] = spot(e); return g ? g.handles.findIndex(([px, py]) => Math.hypot(px - x, py - y) < 16) : -1; };
  canvas.addEventListener('pointerdown', (e) => { const k = under(e); if (e.button || k < 0) return; G.held = { k, x1: G.chart.x1 * 1.15 }; canvas.setPointerCapture(e.pointerId); e.preventDefault(); });
  // On a screen that is touched, holding a point must not scroll the page.
  canvas.addEventListener('touchstart', (e) => { const t = e.touches[0]; if (t && under(t) >= 0) e.preventDefault(); }, { passive: false });
  canvas.addEventListener('pointermove', (e) => {
    if (!G.held) { canvas.style.cursor = under(e) >= 0 ? 'grab' : 'default'; return; }
    if (!G.chart) return;
    canvas.style.cursor = 'grabbing'; tryLive(askRuns('planDrag', G.live ?? G.look.program, G.held.k, G.chart, ...spot(e)));
  });
  canvas.addEventListener('pointerup', () => { if (!G.held) return; G.held = null; settleLive(); planSoon(); });
  canvas.addEventListener('pointercancel', () => { if (!G.held) return; G.held = null; dropLive(); });
}

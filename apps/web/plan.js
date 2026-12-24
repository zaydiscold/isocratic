// The next gradient, planned from two or more runs of one mixture: which peak is which, how every
// other gradient would do, and what one of them would look like.
import { call } from './engine.js';
import { fixed, plain, readNumber } from './names.js';
import { $, button, el, heads, overlay, say, toast } from './view.js';
import { FONT, axisText, colourAt, colours, fitCanvas, ink, ticks } from './plot.js';
import { S, change, copyTable, nameOf, openScouting, redo, result, undo } from './work.js';
import { render } from './app.js';

// What is being typed or dragged, and the last answers. The plan itself is part of the method.
const G = { drafts: new Map(), steps: new Set(), live: null, key: '', out: null, problem: null, lookKey: '', look: null, map: null, chart: null, hover: null };
const SHARE = 0.01;
const EMPTY = () => ({ dead_min: null, dwell_min: null, goal: 1.5, runs: [], compounds: [] });
const planNow = () => S.method.plan ?? EMPTY();
const markOf = (r) => `${r.run.sha256 ?? r.run.file}${r.run.injection != null ? ` ${r.run.injection}` : ''}`;
const runOf = (scout) => S.runs.find((r) => markOf(r) === scout.from);
const readyRun = (s) => s.program.length > 0;

/** Every change of the plan goes through here, so that it can be undone and stands in the audit trail. */
function setPlan(detail, work) {
  return change('Plan a gradient', detail, () => {
    const p = structuredClone(planNow()); p.goal ??= 1.5; p.runs ??= []; p.compounds ??= [];
    work(p);
    if (!p.compounds.length && p.dead_min && p.runs.length > 1 && p.runs.every((s) => readyRun(s) && runOf(s))) p.compounds = proposeRows(p);
    S.method.plan = p;
  });
}

// Peaks -----------------------------------------------------------------

/** The peaks of a run that can be a compound: held, and not a trifle. */
function heldPeaks(run, dead) {
  const list = (result(run)?.peaks ?? []).filter((p) => p.area > 0 && p.retention_min > (dead ?? 0) * 1.05), sum = list.reduce((a, p) => a + p.area, 0);
  return { list: list.map((p) => ({ at: p.retention_min, wide: p.width_half_min ?? null, share: p.area / sum })), small: list.filter((p) => p.area < SHARE * sum).length };
}
const bigOnes = (run, dead) => heldPeaks(run, dead).list.filter((p) => p.share >= SHARE);
function proposeRows(p) {
  const lists = p.runs.map((s) => bigOnes(runOf(s), p.dead_min));
  if (lists.some((l) => !l.length)) return [];
  const { rows } = call('plan_match', { runs: lists.map((l) => l.map((q) => ({ at_min: q.at, area: q.share }))) });
  return rows.map((row, i) => ({ name: `Peak ${i + 1}`, at_min: row.peaks.map((k, r) => (k == null ? null : lists[r][k].at)), width_half_min: row.peaks.map((k, r) => (k == null ? null : lists[r][k].wide)) }));
}
export async function openPlanDemo() {
  if ((await openScouting()) !== false || !S.method.plan) return;
  S.method.plan.compounds = proposeRows(S.method.plan);
  S.dirty = false; render();
}

// Asking ----------------------------------------------------------------

/** What is still missing, in words, or nothing. */
function missing(p) {
  if (p.runs.length < 2) return 'Choose two or more runs of the same mixture, each with another gradient.';
  if (!p.runs.every(readyRun)) return 'Fill in the gradient of every run, as it was set at the pump.';
  if (!p.dead_min) return 'Fill in the dead time: when something that is not held comes out, often the first small dip.';
  if (p.dwell_min == null) return 'Fill in the dwell time: the dwell volume of the instrument divided by the flow. A wrong one shifts every prediction, so it is not guessed.';
  if (p.compounds.length < 2) return 'Say which peak is which in at least two compounds.';
  return null;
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
  const want = program ?? chosenFor(G.out.map)?.program, key = JSON.stringify(want);
  if (key === G.lookKey) return;
  G.lookKey = key;
  try { G.look = call('plan', { plan: { ...p, try: want } }).try; } catch (e) { G.look = null; toast(e.message); }
}
const chosenFor = (m) => m.fastest ?? m.roomiest ?? m.teaches_most ?? { program: [[0, m.start[0]], [m.minutes[m.minutes.length >> 1], m.end]] };
const inWords = (program) => (program.length === 2 && program[0][0] === 0 ? `${pc(program[0][1])} to ${pc(program[1][1])} in ${mins(program[1][0])} min` : program.map(([t, b]) => `${pc(b)} at ${mins(t)}`).join(', ') + ' min');
const pc = (v) => `${plain(Math.round(v * 10) / 10)}%`, mins = (v) => plain(Math.round(v * 100) / 100);

// The page --------------------------------------------------------------

export function planPage() {
  const p = planNow(), lacks = missing(p);
  if (lacks) Object.assign(G, { key: '', out: null, problem: null, look: null, lookKey: '' }); else askEngine(p);
  requestAnimationFrame(paintPlan);
  return [
    el('div', { className: 'bar' }, el('h1', {}, 'Plan'), el('div', { className: 'grow' }), button('Undo', undo, { className: 'btn quiet', disabled: !S.past.length }), button('Redo', redo, { className: 'btn quiet', disabled: !S.next.length })),
    el('div', { className: 'page' }, G.out ? [headline(G.out, p), resultPart(p)] : el('div', { className: 'pl-says' }, el('h2', {}, 'What would another gradient do?'), el('p', { className: 'soft' }, 'Two or three runs of one mixture with different gradients say how each compound answers to the solvent. From that follows how every other gradient would part them, before anything is injected.'), el('p', {}, G.problem ? `${G.problem}.` : lacks)),
      runsPart(p), p.runs.length > 1 && p.compounds.length > 0 && compoundsPart(p)),
  ];
}

function headline(o, p) {
  const m = o.map, f = m.fastest, goal = plain(p.goal);
  const [text, more] = f ? [`${inWords(f.program)} should separate everything`, `The last peak leaves at ${fixed(f.last_min, 1)} min, and no pair falls below a resolution of ${fixed(Math.floor(f.resolution * 10) / 10, 1)}. Two models of retention agree on it, and small slips around it do no harm. It is a prediction: run it, then add that run here.`]
    : o.doubtful ? ['Some peaks are probably matched wrongly', 'The times of a compound do not follow one behaviour, so nothing is called safe. Look at the notes in the table below. If every match is right, check the gradients, the dead time and the dwell time.']
      : ['No gradient in reach separates everything', `None of them keeps every pair at a resolution of ${goal} in both models. ${m.teaches_most ? `A run with ${inWords(m.teaches_most.program)} would teach the most, as the models disagree there. ` : ''}Another solvent, pH, temperature or column changes more than a gradient can.`];
  return el('div', { className: 'pl-says' }, el('h2', {}, text), el('p', {}, more), o.notes.map((n) => el('p', { className: 'soft small' }, `${n}.`)));
}

function resultPart(p) {
  const m = G.out.map, proposals = [['Fastest', m.fastest, 'The shortest run in which every pair is safely apart'], ['Most room', m.roomiest, 'The safe one in which the hardest pair is furthest apart'], ['Teaches the most', m.teaches_most, 'Where the two models disagree most. After this run the plan knows more']].filter((x) => x[1]);
  const same = (c) => JSON.stringify(c.program) === JSON.stringify(G.look?.program);
  return el('div', { className: 'pl' },
    el('section', { className: 'pl-map' }, el('h2', {}, 'Every gradient at once'), el('canvas', { id: 'plan-map', tabIndex: 0, role: 'img', 'aria-label': `Map of gradients by length and start. ${m.words.filter((w) => w === 'safe').length} of ${m.words.length} are safe. Arrow keys move through it, and the gradient under the mark is described beside it` }),
      el('p', { className: 'pl-key small soft' }, [['safe', 'Safe'], ['maybe', 'Models disagree, or too near an edge'], ['no', `A pair below ${plain(p.goal)}`], ['beyond', 'Too far from the runs']].map(([w, t]) => el('span', {}, el('i', { className: `pl-${w}` }), t)))),
    el('section', { className: 'pl-look' }, el('div', { className: 'pl-tools' }, el('h2', {}, 'What it would look like'), proposals.map(([t, c, title]) => button(t, () => tryIt(c.program), { 'aria-pressed': String(same(c)), title }))),
      el('canvas', { id: 'plan-chart', role: 'img', 'aria-label': G.look ? `Predicted chromatogram for ${inWords(G.look.program)}: ${G.look.peaks.map((q) => `${q.name} at ${fixed(q.at_min, 2)}`).join(', ')} min` : 'No prediction' }),
      el('div', { className: 'pl-try' }, el('label', { htmlFor: 'plan-try' }, 'Gradient'), el('input', { id: 'plan-try', value: G.look ? stepsText(G.look.program) : '', title: 'Minutes and percent of each step, such as 0 10, 8 95', onchange: (e) => { const q = planReadSteps(e.target.value); if (q) tryIt(q); else { toast('Write minutes and percent of each step, such as 0 10, 8 95'); render(); } } }), button('Copy', () => copyTable([['Time (min)', '% B'], ...G.look.program.map((s) => s.map((v) => Math.round(v * 100) / 100))]), { disabled: !G.look })),
      el('p', { className: 'small', id: 'plan-words' }, lookWords(p))));
}
function lookWords(p) {
  const c = G.look;
  if (!c) return 'Something would never leave the column under this gradient.';
  const both = c.resolution >= p.goal, one = !both && c.other_model_resolution >= p.goal;
  return [el('b', { className: !c.inside ? 'care' : both ? 'yes' : one ? 'care' : 'no' }, !c.inside ? 'Too far from the runs to rely on' : both ? 'Every pair separated' : one ? 'The models disagree' : 'Not separated'), ` Lowest resolution ${fixed(c.resolution, 2)}, between ${c.pair.join(' and ')}. Last peak at ${fixed(c.last_min, 1)} min. Drag the points of the gradient to change it. The small triangles show where the other model puts each peak.`];
}
const tryIt = (program) => { G.live = null; setPlan(`Look at ${inWords(program)}`, (p) => { p.try = program; }); };
const stepsText = (program) => program.map(([t, b]) => `${mins(t)} ${plain(Math.round(b * 10) / 10)}`).join(', ');
/** Reads minutes and percent, two by two. */
function planReadSteps(text) {
  const v = [...String(text).replace(/(\d),(?=\d)/g, '$1.').matchAll(/\d+(?:\.\d+)?/g)].map((m) => Number(m[0]));
  if (!v.length || v.length % 2 || v.length > 100) return null;
  const out = []; for (let i = 0; i < v.length; i += 2) out.push([v[i], v[i + 1]]);
  return out.every(([t, b], i) => b <= 100 && (!i || t > out[i - 1][0])) ? out : null;
}

// The runs --------------------------------------------------------------

function runsPart(p) {
  const free = S.runs.filter((r) => !p.runs.some((s) => s.from === markOf(r))), number = (label, value, put, more = {}) => el('input', { value: value == null ? '' : plain(value), inputMode: 'decimal', 'aria-label': label, onchange: (e) => put(readNumber(e.target.value), e.target), ...more });
  const setting = (key, label, word, min) => el('div', { className: 'field' }, el('label', { htmlFor: `plan-${key}` }, label), number(label, p[key], (v, box) => { if (box.value.trim() && !(v >= min)) { toast(`${word} is a number${min ? ' above 0' : ', 0 or more'}`); render(); return; } setPlan(`${word}: ${plain(v) || 'none'}`, (q) => { q[key] = v ?? (key === 'goal' ? 1.5 : null); }); }, { id: `plan-${key}` }));
  return el('section', { className: 'pl-part' }, el('h2', {}, 'The runs it rests on'),
    p.runs.length > 0 && el('div', { className: 'pl-wide' }, el('table', { className: 'grid snug' }, heads([['Run', 'l'], ['From', '', 'Percent of the strong solvent at the start'], ['To', '', 'Percent of the strong solvent at the end'], ['In (min)', '', 'Length of the ramp'], '', '']), el('tbody', {}, p.runs.map((s, i) => runRow(p, s, i, number))))),
    el('div', { className: 'row' }, free.length > 0 && button(p.runs.length ? 'Add a run' : 'Choose the runs', () => chooseScouts(free), p.runs.length ? {} : { className: 'btn solid' }), !p.runs.length && button('Try it with example runs', openPlanDemo)),
    p.runs.length > 0 && el('div', { className: 'pl-set' }, setting('dead_min', 'Dead time (min)', 'Dead time', 1e-6), setting('dwell_min', 'Dwell time (min)', 'Dwell time', 0), setting('goal', 'Resolution to reach', 'Resolution to reach', 1e-6)));
}
function runRow(p, s, i, number) {
  const simple = !G.steps.has(s.from) && (!readyRun(s) || (s.program.length === 2 && s.program[0][0] === 0)), name = runOf(s) ? nameOf(runOf(s)) : `${s.name} (not open)`;
  const now = G.drafts.get(s.from) ?? (readyRun(s) ? [s.program[0][1], s.program.at(-1)[1], s.program.at(-1)[0]] : [null, null, null]);
  const put = (k) => (v, box) => {
    if (v == null || v < 0 || (k < 2 ? v > 100 : v <= 0)) { if (box.value.trim()) toast(k < 2 ? 'A percentage lies between 0 and 100' : 'A length is a number of minutes above 0'); now[k] = null; G.drafts.set(s.from, now); render(); return; }
    now[k] = v; G.drafts.set(s.from, now);
    if (now.every((x) => x != null)) { G.drafts.delete(s.from); setGradient(i, name, [[0, now[0]], [now[2], now[1]]]); } else render();
  };
  return el('tr', {}, el('td', { className: 'l' }, name),
    simple ? [['From', 0], ['To', 1], ['Minutes', 2]].map(([word, k]) => el('td', {}, number(`${word}, ${name}`, now[k], put(k), { placeholder: ['5', '95', '10'][k] })))
      : el('td', { colSpan: 3 }, el('input', { className: 'pl-steps', value: stepsText(s.program), placeholder: '0 5, 2 5, 12 95', 'aria-label': `Steps, ${name}`, title: 'Minutes and percent of each step', onchange: (e) => { const q = planReadSteps(e.target.value); if (q) setGradient(i, name, q); else { toast('Write minutes and percent of each step, such as 0 5, 2 5, 12 95'); render(); } } })),
    el('td', {}, button(simple ? 'Steps' : 'One ramp', () => { if (simple) G.steps.add(s.from); else { G.steps.delete(s.from); if (s.program.length > 2) { setGradient(i, name, [[0, s.program[0][1]], [s.program.at(-1)[0], s.program.at(-1)[1]]]); return; } } render(); }, { title: simple ? 'For a gradient with holds or several ramps' : 'From one mixture to another' })),
    el('td', {}, button('✕', () => setPlan(`${name} taken out`, (q) => { q.runs.splice(i, 1); for (const c of q.compounds) { c.at_min.splice(i, 1); c.width_half_min?.splice(i, 1); } if (q.runs.length < 2) q.compounds = []; }), { 'aria-label': `Take ${name} out` })));
}
const setGradient = (i, name, program) => setPlan(`${name}: ${inWords(program)}`, (q) => { q.runs[i].program = program; });

function chooseScouts(free) {
  const on = new Set(free.length <= 4 ? free : []), done = button('', () => { close(); addScouts(free.filter((r) => on.has(r))); }, { className: 'btn solid' });
  const tell = () => { done.textContent = `Use ${on.size} run${on.size === 1 ? '' : 's'}`; done.disabled = !on.size; };
  tell();
  const close = overlay(el('div', { className: 'box choice', role: 'dialog', 'aria-label': 'Runs for the plan' }, el('h2', {}, 'Which runs show this mixture under other gradients?'), el('p', { className: 'small' }, 'Best are two of which one is about three times as long as the other, and a third that starts higher.'),
    el('div', { className: 'plain' }, free.map((r) => el('label', { className: 'tick' }, el('input', { type: 'checkbox', checked: on.has(r), onchange: (e) => { if (e.target.checked) on.add(r); else on.delete(r); tell(); } }), nameOf(r)))), el('div', { className: 'row' }, done)));
}
/** A further run joins with its peaks not yet told apart, so they are proposed next to what is known. */
function addScouts(list) {
  if (list.length) setPlan(`${list.map(nameOf).join(', ')} added`, (p) => { for (const r of list) { p.runs.push({ name: nameOf(r), from: markOf(r), program: [] }); for (const c of p.compounds) { c.at_min.push(null); (c.width_half_min ??= c.at_min.slice(1).map(() => null)).push(null); } } });
}

// Which peak is which ---------------------------------------------------

function compoundsPart(p) {
  const lists = p.runs.map((s) => (runOf(s) ? heldPeaks(runOf(s), p.dead_min).list : [])), small = p.runs.reduce((n, s) => n + (runOf(s) ? heldPeaks(runOf(s), p.dead_min).small : 0), 0), said = G.out?.compounds ?? [];
  const again = () => setPlan('Peaks matched again', (q) => { q.compounds = []; });
  return el('section', { className: 'pl-part' }, el('h2', {}, 'Which peak is which'),
    el('p', { className: 'soft small' }, `Proposed from the share of the area and the order. Check it: peaks can change places when the gradient changes. Choosing a peak that another compound has swaps the two.${small ? ` ${small} peaks below 1% of the area are not proposed.` : ''}`),
    el('div', { className: 'pl-wide' }, el('table', { className: 'grid snug' }, heads([['Compound', 'l'], ...p.runs.map((s) => [runOf(s) ? nameOf(runOf(s)) : s.name, 'l']), ['Fits within', '', 'How far its times lie from the better model at worst. Two runs always fit'], ['', 'l'], '']),
      el('tbody', {}, p.compounds.map((c, i) => { const s = said[i] ?? {}, note = s.problem ? `${s.problem[0].toUpperCase()}${s.problem.slice(1)}` : s.notes?.join('. ');
        return el('tr', {}, el('td', { className: 'l' }, el('div', { className: 'pl-name' }, el('span', { className: 'chip', style: `background:${colourAt(i)}` }), el('input', { value: c.name, 'aria-label': `Name, compound ${i + 1}`, onchange: (e) => { const name = e.target.value.trim(); if (!name || p.compounds.some((x, k) => k !== i && x.name === name)) { toast(name ? `There is already a ${name}` : 'A compound needs a name'); render(); return; } setPlan(`${c.name} is ${name}`, (q) => { q.compounds[i].name = name; }); } }))),
          p.runs.map((r, k) => el('td', { className: 'l' }, peakChoice(p, c, i, k, lists[k]))),
          el('td', { className: note ? 'care' : 'soft' }, s.runs > 2 || s.off_percent > 0.1 ? `${fixed(s.off_percent, 1)}%` : ''), el('td', { className: 'l long care' }, note), el('td', {}, button('✕', () => setPlan(`${c.name} taken out`, (q) => { q.compounds.splice(i, 1); }), { 'aria-label': `Take ${c.name} out` })));
      })))),
    el('div', { className: 'row' }, button('Add a compound', () => setPlan('Compound added', (q) => { let n = q.compounds.length + 1; while (q.compounds.some((c) => c.name === `Peak ${n}`)) n++; q.compounds.push({ name: `Peak ${n}`, at_min: q.runs.map(() => null), width_half_min: q.runs.map(() => null) }); })), button('Match again', again, { disabled: !p.runs.every(runOf), title: 'Forgets these matches and proposes new ones' })));
}
function peakChoice(p, c, i, k, list) {
  const at = c.at_min[k], near = at == null ? -1 : list.findIndex((q) => Math.abs(q.at - at) < 1e-6), scout = p.runs[k];
  const options = [['', 'Not seen'], ...(at != null && near < 0 ? [['old', `${fixed(at, 2)}, no longer a peak`]] : []), ...list.map((q, n) => [String(n), `${fixed(q.at, 2)} min, ${q.share < 0.001 ? 'under 0.1' : fixed(100 * q.share, 1)}%`])];
  const on = at == null ? '' : near < 0 ? 'old' : String(near);
  return el('select', { 'aria-label': `${c.name} in ${scout.name}`, onchange: (e) => {
    const v = options[e.target.selectedIndex][0], peak = v === '' ? null : list[Number(v)];
    if (v === 'old') return;
    setPlan(`${c.name} in ${scout.name}: ${peak ? `${fixed(peak.at, 3)} min` : 'not seen'}`, (q) => {
      const mine = q.compounds[i], put = (x, t, w) => { x.at_min[k] = t; (x.width_half_min ??= x.at_min.map(() => null))[k] = w; };
      const other = peak && q.compounds.find((x) => x !== mine && x.at_min[k] != null && Math.abs(x.at_min[k] - peak.at) < 1e-6);
      if (other) put(other, mine.at_min[k], mine.width_half_min?.[k] ?? null);
      put(mine, peak?.at ?? null, peak?.wide ?? null);
    });
  } }, options.map(([v, text]) => el('option', { value: v, selected: v === on }, text)));
}

// Drawing ---------------------------------------------------------------

const penFont = (ctx, weight = 400, px = 11) => { ctx.font = `${weight} ${px}px ${FONT}`; };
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
  const { ctx, w, h } = fitCanvas(canvas), c = colours(), m = G.out.map, nx = m.minutes.length, ny = m.start.length, box = { l: 54, r: w - 2, t: 4, b: h - 36 }, cw = (box.r - box.l) / nx, ch = (box.b - box.t) / ny, good = ink('good'), warn = ink('warn');
  const X = (i) => box.l + i * cw, Y = (j) => box.b - (j + 1) * ch, word = (i, j) => (i < 0 || j < 0 || i >= nx || j >= ny ? null : m.words[j * nx + i]), goal = G.out.goal;
  for (let j = 0; j < ny; j++) for (let i = 0; i < nx; i++) {
    const q = word(i, j), r = m.resolution[j * nx + i];
    if (q === 'beyond' || q === 'none') continue;
    ctx.fillStyle = q === 'safe' ? good : q === 'maybe' ? warn : c.ink;
    ctx.globalAlpha = q === 'safe' ? 0.28 + 0.6 * Math.min(1, (r / goal - 1) / 1.5) : q === 'maybe' ? 0.2 : 0.05 + 0.13 * (1 - Math.min(1, r / goal));
    const x = Math.round(X(i)), y = Math.round(Y(j)); ctx.fillRect(x, y, Math.round(X(i + 1)) - x, Math.round(Y(j - 1)) - y);
  }
  ctx.globalAlpha = 1;
  // The edge of what is safe.
  ctx.strokeStyle = good; ctx.lineWidth = 1.6; ctx.beginPath();
  for (let j = 0; j < ny; j++) for (let i = 0; i < nx; i++) {
    if (word(i, j) !== 'safe') continue;
    const x = Math.round(X(i)), y = Math.round(Y(j)), x2 = Math.round(X(i + 1)), y2 = Math.round(Y(j - 1));
    for (const [a, b, l] of [[-1, 0, [x, y, x, y2]], [1, 0, [x2, y, x2, y2]], [0, 1, [x, y, x2, y]], [0, -1, [x, y2, x2, y2]]]) { const q = word(i + a, j + b); if (q != null && q !== 'safe') { ctx.moveTo(l[0], l[1]); ctx.lineTo(l[2], l[3]); } }
  }
  ctx.stroke();
  ctx.strokeStyle = c.axis; ctx.lineWidth = 1; ctx.strokeRect(box.l + 0.5, box.t + 0.5, box.r - box.l - 1, box.b - box.t - 1);
  // Lengths lie on a scale of factors, so the middle of a cell is found between its neighbours.
  const place = (list, v) => { if (v < list[0]) return v < list[0] * 0.97 - 1e-9 ? null : 0; for (let i = 1; i < list.length; i++) if (v <= list[i]) return i - 1 + (v - list[i - 1]) / Math.max(1e-9, list[i] - list[i - 1]); return v > list.at(-1) * 1.03 ? null : list.length - 1; };
  const px = (t) => { const i = place(m.minutes, t); return i == null ? null : box.l + (i + 0.5) * cw; }, py = (s) => { const j = place(m.start, s); return j == null ? null : box.b - (j + 0.5) * ch; };
  penFont(ctx); ctx.fillStyle = c.soft; ctx.textAlign = 'center'; ctx.textBaseline = 'top';
  let end = -99; for (const t of [0.5, 1, 2, 3, 4, 5, 6, 8, 10, 12, 15, 20, 25, 30, 40, 50, 60, 80, 100, 150, 200, 300, 500]) { const x = px(t); if (x != null && x - end > 26) { ctx.fillText(plain(t), x, box.b + 5); end = x; } }
  ctx.fillText('Length of the gradient (min)', (box.l + box.r) / 2, box.b + 20);
  ctx.textAlign = 'right'; ctx.textBaseline = 'middle'; const ys = ticks(m.start[0], m.start.at(-1), 5); axisText(ys).forEach((t, i) => { const y = py(ys[i]); if (y != null) ctx.fillText(`${t}%`, box.l - 5, y); });
  ctx.save(); ctx.translate(8, (box.t + box.b) / 2); ctx.rotate(-Math.PI / 2); ctx.textAlign = 'center'; ctx.fillText('Start', 0, 0); ctx.restore();
  // The gradient that is shown beside it, where it is one of these.
  const g = G.live ?? G.look?.program;
  if (g?.length === 2 && g[0][0] === 0 && Math.abs(g[1][1] - m.end) < 0.5) { const x = px(g[1][0]), y = py(g[0][1]); if (x != null && y != null) { ctx.beginPath(); ctx.arc(x, y, 7, 0, 7); ctx.fillStyle = c.card; ctx.fill(); ctx.lineWidth = 2.5; ctx.strokeStyle = c.ink; ctx.stroke(); ctx.beginPath(); ctx.arc(x, y, 2.4, 0, 7); ctx.fillStyle = c.ink; ctx.fill(); } }
  G.map = { box, cw, ch, nx, ny };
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
    const step = { ArrowRight: [1, 0], ArrowLeft: [-1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] }[e.key]; if (!step) return;
    e.preventDefault();
    const m = G.out.map, g = G.live ?? G.look?.program ?? to([0, 0]), near = (list, v) => list.reduce((a, x, i) => (Math.abs(x - v) < Math.abs(list[a] - v) ? i : a), 0);
    const i = Math.max(0, Math.min(m.minutes.length - 1, near(m.minutes, g.at(-1)[0]) + step[0])), j = Math.max(0, Math.min(m.start.length - 1, near(m.start, g[0][1]) + step[1]));
    tryLive(to([i, j])); say(`${inWords(G.live)}. ${{ safe: 'Safe', maybe: 'Not sure', no: 'Not separated', beyond: 'Too far from the runs', none: 'Something never leaves' }[m.words[j * m.minutes.length + i]]}`);
  });
  // Walking with the keys is one change, made when the person moves on.
  canvas.addEventListener('blur', settleLive);
}
/** Shows a gradient while it is being dragged, without making it a change yet. */
function tryLive(program) {
  G.live = program; lookInto(planNow(), program);
  const words = $('#plan-words'), box = $('#plan-try');
  if (words) words.replaceChildren(...[lookWords(planNow())].flat());
  if (box) box.value = stepsText(program);
  planSoon();
}
const settleLive = () => { if (G.live && S.tab === 'Plan') { const g = G.live; if (JSON.stringify(g) !== JSON.stringify(planNow().try)) tryIt(g); else G.live = null; } };
const dropLive = () => { G.live = null; if (S.tab === 'Plan') render(); };

function paintPlanChart() {
  const canvas = $('#plan-chart'); if (!canvas) return;
  bindPlanChart(canvas);
  const { ctx, w, h } = fitCanvas(canvas), c = colours(), look = G.look; G.chart = null;
  if (!look) return;
  const p = planNow(), names = p.compounds.map((q) => q.name), program = G.live ?? look.program, last = Math.max(look.last_min * 1.06, program.at(-1)[0] * 1.04), box = { l: 12, r: w - 40, t: 16, b: h - 36 };
  // While a point is held the scale stays, or it would run away from under the pointer.
  const x1 = G.held?.x1 ?? last, X = (t) => box.l + (t / x1) * (box.r - box.l), B = (v) => box.b - (v / 100) * (box.b - box.t);
  // The area of a peak hardly depends on the gradient, so the runs say how large each will be.
  const shares = p.compounds.map((q) => { for (let k = 0; k < p.runs.length; k++) { const r = runOf(p.runs[k]), near = r && q.at_min[k] != null && heldPeaks(r, p.dead_min).list.find((x) => Math.abs(x.at - q.at_min[k]) < 1e-6); if (near) return near.share; } return 1 / p.compounds.length; });
  const peaks = look.peaks.map((q) => { const i = names.indexOf(q.name), s = q.width_half_min / 2.35482; return { ...q, i, s, high: shares[i] / s }; }), top = Math.max(...peaks.map((q) => q.high)), Y = (v) => box.b - (v / top) * (box.b - box.t - 26);
  penFont(ctx); ctx.lineWidth = 1; ctx.textBaseline = 'top'; ctx.textAlign = 'center';
  const xs = ticks(0, x1, Math.max(3, (box.r - box.l) / 80)), xt = axisText(xs); xs.forEach((t, i) => { ctx.strokeStyle = c.grid; ctx.beginPath(); ctx.moveTo(Math.round(X(t)) + 0.5, box.t); ctx.lineTo(Math.round(X(t)) + 0.5, box.b); ctx.stroke(); ctx.fillStyle = c.soft; ctx.fillText(xt[i], X(t), box.b + 6); });
  ctx.fillText('Time (min)', (box.l + box.r) / 2, box.b + 20);
  ctx.textAlign = 'left'; ctx.textBaseline = 'middle'; for (const v of [0, 50, 100]) ctx.fillText(`${v}%`, box.r + 6, B(v));
  // The gradient as it is set at the pump.
  const path = [[0, program[0][1]], ...program, [x1, program.at(-1)[1]]];
  ctx.beginPath(); path.forEach(([t, b], i) => (i ? ctx.lineTo(X(Math.min(t, x1)), B(b)) : ctx.moveTo(X(t), B(b)))); ctx.lineTo(X(x1), box.b); ctx.lineTo(X(0), box.b); ctx.closePath(); ctx.fillStyle = c.focus; ctx.globalAlpha = 0.07; ctx.fill(); ctx.globalAlpha = 1;
  ctx.beginPath(); path.forEach(([t, b], i) => (i ? ctx.lineTo(X(Math.min(t, x1)), B(b)) : ctx.moveTo(X(t), B(b)))); ctx.strokeStyle = c.focus; ctx.lineWidth = 1.5; ctx.stroke();
  for (const q of peaks) {
    ctx.beginPath(); ctx.moveTo(X(q.at_min - 4 * q.s), box.b); for (let k = -40; k <= 40; k++) ctx.lineTo(X(q.at_min + (k / 10) * q.s), Y(q.high * Math.exp(-0.5 * (k / 10) ** 2)));
    ctx.fillStyle = ctx.strokeStyle = colourAt(q.i); ctx.globalAlpha = 0.25; ctx.fill(); ctx.globalAlpha = 1; ctx.lineWidth = 1.6; ctx.stroke();
    // Where the other model puts it.
    if (q.other_model_min != null) { ctx.beginPath(); ctx.moveTo(X(q.other_model_min), box.b + 1); ctx.lineTo(X(q.other_model_min) - 3, box.b + 6); ctx.lineTo(X(q.other_model_min) + 3, box.b + 6); ctx.closePath(); ctx.fill(); }
  }
  ctx.strokeStyle = c.axis; ctx.lineWidth = 1; ctx.beginPath(); ctx.moveTo(box.l, box.b + 0.5); ctx.lineTo(box.r, box.b + 0.5); ctx.stroke();
  // Names over the peaks, in as many rows as they need. One that finds no room is still in the table.
  penFont(ctx, 600, 10.5); ctx.textAlign = 'center'; ctx.textBaseline = 'middle'; const used = [];
  for (const q of peaks) {
    const half = ctx.measureText(q.name).width / 2, x = Math.max(box.l + half, Math.min(box.r - half, X(q.at_min))); let y = Math.max(box.t, Y(q.high) - 9), room = true;
    while ((room = !used.some((u) => Math.abs(u.y - y) < 12 && x - half < u.b + 4 && x + half > u.a - 4)) === false && y > 8) y -= 12;
    if (!room) continue;
    used.push({ a: x - half, b: x + half, y }); ctx.lineWidth = 3; ctx.strokeStyle = c.card; ctx.strokeText(q.name, x, y); ctx.fillStyle = c.ink; ctx.fillText(q.name, x, y);
  }
  for (const [t, b] of program) { ctx.beginPath(); ctx.arc(X(t), B(b), 6, 0, 7); ctx.fillStyle = c.card; ctx.fill(); ctx.strokeStyle = c.focus; ctx.lineWidth = 2; ctx.stroke(); }
  G.chart = { box, x1, X, B, program };
}
function bindPlanChart(canvas) {
  if (canvas.bound) return;
  canvas.bound = true;
  const spot = (e) => { const b = canvas.getBoundingClientRect(); return [e.clientX - b.left, e.clientY - b.top]; };
  const under = (e) => { const g = G.chart, [x, y] = spot(e); return g ? g.program.findIndex(([t, b]) => Math.hypot(g.X(t) - x, g.B(b) - y) < 16) : -1; };
  canvas.addEventListener('pointerdown', (e) => { const k = under(e); if (e.button || k < 0) return; G.held = { k, x1: G.chart.x1 * 1.15 }; canvas.setPointerCapture(e.pointerId); e.preventDefault(); });
  // On a screen that is touched, holding a point must not scroll the page.
  canvas.addEventListener('touchstart', (e) => { const t = e.touches[0]; if (t && under(t) >= 0) e.preventDefault(); }, { passive: false });
  canvas.addEventListener('pointermove', (e) => {
    if (!G.held) { canvas.style.cursor = under(e) >= 0 ? 'grab' : 'default'; return; }
    const g = G.chart, [x, y] = spot(e), k = G.held.k, next = (G.live ?? G.look.program).map((s) => [...s]); if (!g) return;
    const t = Math.round(((x - g.box.l) / (g.box.r - g.box.l)) * g.x1 * 10) / 10, b = Math.round(((g.box.b - y) / (g.box.b - g.box.t)) * 100);
    next[k][1] = Math.max(0, Math.min(100, b));
    if (k) next[k][0] = Math.max(next[k - 1][0] + 0.1, Math.min((next[k + 1]?.[0] ?? g.x1 + 0.1) - 0.1, t));
    canvas.style.cursor = 'grabbing'; tryLive(next);
  });
  canvas.addEventListener('pointerup', () => { if (!G.held) return; G.held = null; settleLive(); planSoon(); });
  canvas.addEventListener('pointercancel', () => { if (!G.held) return; G.held = null; dropLive(); });
}

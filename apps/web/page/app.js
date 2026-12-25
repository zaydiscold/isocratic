import { call, ready } from './engine.js';
import { clock } from './names.js';
import { $, button, el, fillRows, grow, menu, morph, overlay, say, toast } from './view.js';
import { colourAt } from './plot.js';
import { bindChart, copyPng, home, mapRow, paint, pointAt, refit, repaint, savePng, saveSvg, zoomTo, zoomed } from './chart.js';
import { S, addCompound, amountRows, change, compoundAt, copyTable, countsIn, leftOut, log, loose, nameOf, native, now, openDemo, openFiles, openProject, openThirty, pasteCells, peakRows, readTimes, redo, removeCompound, removePeak, removeRuns, renameCompound, result, saveMethod, savedRuns, saveProject, saveTable, setTrace, settled, sortRuns, timesIn, traceNames, troubles, undo, useTrace } from './work.js';
import { askRuns, bloodDoes } from './acts.js';
import { report } from './report.js';
import { agentCheck, agentSwitch, joinAgents } from './agent.js';
import { askButton, openAsk, staysHere } from './assistant.js';
import { spectraPage, spectraSide } from './spectra.js';
import { togetherPage } from './together.js';
import { openPair, pairMenu, pairNames, twoPage } from './two.js';
import { openPlanDemo, planPage } from './plan.js';
import { calcPage } from './calc.js';
import { kitApply, kitCards, kitCurveChange, kitCurveNote } from './kits.js';
import { amountPart, markSoon, steadyPart, wordFor } from './steady.js';
import { figure } from './figure.js';
import { WORTH_DEEDS } from './sums.js';
import { WHY_DEEDS, faultFacts } from './why.js';
import { takeAway, takeWays } from './take.js';
import { startTour } from './tour.js';
import './hold.js';
import { LOGO } from './mark.js';

// Every page: what stands in its middle, and beside it. Which there are for these runs, in what order and with what
// around them says Blood (apps/page/app_first.blood).
const PAGES = {
  Review: [review, inspector], Spectra: [spectraPage, spectraSide], Compare: [() => extraPage(twoPage)], Together: [() => extraPage(togetherPage)], Plan: [() => extraPage(planPage)], Sequence: [() => extraPage(sequence)],
  Calibration: [() => extraPage(calibration)], Results: [() => extraPage(results)], Checks: [() => extraPage(checks)], Calculate: [() => extraPage(calcPage)], Method: [() => extraPage(method)], 'Audit trail': [() => extraPage(audit)],
};
const spectraHere = () => S.runs.some((r) => r.run.spectra);
const frameNow = () => askRuns('appFrame', { spectra: spectraHere(), name: S.name, dirty: S.dirty, chosen: S.chosen.size, axis: now()?.signal.axis, unreasoned: withoutReason() });
export const shownPages = () => frameNow().names.map((name) => ({ name }));
export function go(tab) { S.tab = tab; S.tool = null; render(); $('.page')?.scrollTo(0, 0); }

/** Turns to a run and stays with the compound that was being looked at. */
export function pick(id) {
  S.at = id;
  S.peak = result()?.amounts[S.last]?.peak ?? null;
  refit(); render();
}
export function pickPeak(k) { S.peak = k; const c = compoundAt(result(), k); if (c >= 0) S.last = c; render(); }
// Frame -----------------------------------------------------------------

const icon = (path) => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); s.setAttribute('viewBox', '0 0 26 20'); s.setAttribute('aria-hidden', 'true'); s.innerHTML = path; return s; };
const logo = () => icon(LOGO);
// Plain links: the page itself makes no request. In the desktop app there is no browser opener yet,
// so the address is copied and said so.
const LINKS = [
  ['Source', 'https://github.com/zaydiscold/isocratic', 'source code github help'],
  ['How accurate it is', 'https://github.com/zaydiscold/isocratic/blob/main/docs/accuracy.md', 'accuracy docs documentation help'],
  ['Download', 'https://github.com/zaydiscold/isocratic/releases/latest', 'desktop app downloads releases help'],
  ['Report a file it refused', 'https://github.com/zaydiscold/isocratic/issues/new', 'report issue bug github help'],
];
function openAddress(url) {
  if (!native) { const a = el('a', { href: url, target: '_blank', rel: 'noopener' }); document.body.append(a); a.click(); a.remove(); return; }
  const said = () => toast(`Open ${url} in your browser`);
  if (navigator.clipboard?.writeText) navigator.clipboard.writeText(url).then(() => toast('Copied the address. Open it in your browser'), said);
  else said();
}
const outsideLink = ([text, url]) => el('a', { href: url, target: '_blank', rel: 'noopener', onclick: (e) => { if (native) { e.preventDefault(); openAddress(url); } } }, text);
/** The bar on top. Without runs it is part of what stands before the engine has arrived, and has what opens something. */
function top(frame) {
  const drag = { 'data-tauri-drag-region': native ? '' : null }, does = frame && grow(frame.keep, APP_DEEDS), find = frame && grow(frame.find);
  if (find) find.onclick = palette;
  return el('header', { className: 'top', ...drag }, el('div', { className: 'brand', ...drag }, logo(), 'Isocratic'), frame && grow(frame.tabs, APP_DEEDS), el('div', { className: 'grow', ...drag }), find, frame && askButton(), button('Open', chooseFiles), does);
}
const footer = (frame) => el('footer', { className: 'foot' }, el('span', { className: 'links' }, LINKS.map(outsideLink)), frame && grow(frame.foot), el('span', { className: 'grow' }), agentSwitch(), el('span', {}, staysHere()), el('span', { className: 'version' }, `Isocratic ${S.version}`));

// The rows of the list of runs belong to one answer of the engine. While that holds, the list on the screen is kept and only marked anew.
let runsSaid = null;
function sideList(frame) {
  if (runsSaid?.out !== S.out) { const [every, rows] = askRuns('appRuns', S.runs.map((r) => r.run.file), S.runs.map((r) => r.edits.length)); runsSaid = { out: S.out, every, rows }; }
  const there = $('.runs'), kept = there?.keep === S.out, list = el('div', { className: 'runs' }), at = (e) => [...e.currentTarget.children].indexOf(e.target.closest('.run'));
  list.keep = S.out;
  if (!kept) {
    fillRows(list, runsSaid.rows);
    list.onclick = (e) => { const i = at(e); if (i >= 0) does(askRuns('appChoose', i, [...S.chosen], e.metaKey || e.ctrlKey, e.shiftKey)); };
    list.onpointerover = (e) => pointAt(S.runs[at(e)]?.id ?? null); list.onpointerleave = () => pointAt(null);
  }
  const id = now().id;
  [...(kept ? there : list).children].forEach((row, i) => {
    const on = String(S.runs[i].id === id), picked = S.chosen.has(S.runs[i].id);
    if (row.getAttribute('aria-current') !== on) row.setAttribute('aria-current', on);
    if (row.classList.contains('picked') !== picked) row.classList.toggle('picked', picked);
  });
  return el('aside', { className: 'side', 'aria-label': 'Runs' }, grow(frame.head, APP_DEEDS), runsSaid.every.map((x) => grow(x, WHY_DEEDS)), list);
}

// Review ----------------------------------------------------------------

/** What stands beside the chart was worded with what stands in the middle, and is built after it. */
let beside = null;
function review() {
  const r = now(), { signal, run } = r, one = S.mode === 'One', near = zoomed();
  const [page, rows, side] = askRuns('appReview', {
    file: run.file, format: run.format, injection: run.injection, acquired: run.acquired, operator: run.operator, method: run.method, sha: run.sha256, notes: run.notes, signal: signal.name, signalunit: signal.units ?? '', axis: signal.axis, points: signal.values.length,
    edits: r.edits.length, times: loose(r) ? timesIn(r) : null, names: traceNames(), demo: S.runs.some((x) => x.demo != null), tool: S.tool, picked: S.chosen.size, past: S.past.length, next: S.next.length, colours: compoundColours(),
    theirs: signal.vendor?.some((p) => p.baseline) ? !!S.theirs : null, near: near ? [S.view.x0, S.view.x1] : null, others: one ? [] : leftOut().map((x) => countsIn(x)),
    ...(S.peak != null && { vendor: signal.vendor?.map(({ retention_min, area, height, kind }) => ({ retention_min, area, height, kind })), fractions: run.marks?.filter((m) => m.kind === 'fraction') }),
  });
  beside = side;
  const body = appPage(page, null, rows ?? []), map = body.find((x) => x?.className === 'map')?.firstChild, table = body.at(-1).querySelector('table');
  if (map) map.onclick = (e) => mapRow && pick(S.runs[mapRow(e.offsetY)].id);
  body.at(-2).querySelector('[aria-haspopup]').onclick = (e) => { const under = e.currentTarget; withTools(() => menu(under, askRuns('appFigure').map(([text, deed, note]) => [text, () => does(deed), note]))); };
  if (table) {
    const row = (e) => (e.target.closest('button') ? -1 : (e.target.closest('tbody tr')?.rowIndex ?? 0) - 1);
    table.onclick = (e) => { const k = row(e); if (k >= 0) pickPeak(k); };
    table.ondblclick = (e) => { const p = result().peaks[row(e)]; if (p) { zoomTo(p); render(); } };
  }
  return body;
}
function inspector() {
  const box = el('aside', { className: 'info', 'aria-label': 'Selected peak and run' }, beside.map((x) => grow(x, { ...WHY_DEEDS, ...APP_DEEDS })));
  for (const [id, part] of [['#amount', amountPart], ['#steady', steadyPart]]) box.querySelector(`i${id}`)?.replaceWith(...[part()].flat());
  // Why a change was made by hand, beside it. The words for it come with the tools.
  const r = now(), hand = (r.edits.length || r.skip.length) && handChanges(), why = hand && askRuns('appReasons', hand, S.runs.indexOf(r), S.peak);
  if (why) box.append(grow(why, APP_DEEDS));
  return box;
}

// The pages behind a tab --------------------------------------------------
//
// Blood builds them (apps/page/app.blood and the files beside it) and they arrive with the tools. Here is what Blood does
// not see and what only a browser can do: files, menus, the clipboard, the cursor, a click on a picture.

const toRun = (i, c) => { if (c != null) S.last = c; S.tab = 'Review'; pick(S.runs[i].id); };
const chosen = () => S.runs.filter((r) => S.marked.has(r.id));
const APP_DEEDS = {
  // What a button, a key and a command have in common. Everything that is not named here goes back to Blood.
  see: (now, then) => { Object.assign(S, now); if (then === 'home') home(); render(); },
  pickRun: (i) => pick(S.runs[i].id), pickPeak: (k) => pickPeak(k), chooseRuns: (ids, mode) => { S.chosen = new Set(ids); S.tab = 'Review'; S.mode = mode; home(); render(); }, clearChosen: () => { S.chosen.clear(); home(); render(); },
  comparePeaks: () => { S.part = 'Instrument'; go('Results'); }, removePeak: () => removePeak(), zoomPeak: () => { zoomTo(result().peaks[S.peak]); render(); }, removeRun: () => removeRuns([now()]),
  save: () => saveProject(), saveAs: () => saveProject(true), report: () => report(), openAsk: () => openAsk(), theme: () => theme(),
  copyPng: () => copyPng(), savePng: () => savePng(), saveSvg: () => saveSvg(), figure: () => figure(), takeAway: (kind) => takeAway(kind), saveTable: (what) => saveTable(what === 'peaks' ? peakRows() : amountRows(), what),
  go: (tab) => go(tab), appRow: toRun, undo: () => undo(), redo: () => redo(), chooseFiles: () => chooseFiles(), saveMethod: () => saveMethod(), removeCompound: (i) => removeCompound(i), kitApply: (id) => kitApply(id),
  copyTable: (part) => copyTable(part === 'Amounts' ? amountRows() : shownRows()),
  compare: () => { S.chosen = new Set(S.marked); S.mode = 'Overlay'; S.at = chosen()[0].id; home(); go('Review'); },
  removeMarked: () => removeRuns(chosen()), clearMarked: () => { S.marked.clear(); render(); },
  markAll: () => { if (chosen().length) S.marked.clear(); else S.runs.forEach((r) => S.marked.add(r.id)); render(); },
};
const does = ([name, ...args]) => { if (APP_DEEDS[name]) APP_DEEDS[name](...args); else if (name) bloodDoes([name, ...args]); };
const SORTS = { name: () => sortRuns(nameOf, 'by name'), time: () => sortRuns((r) => clock(r.run.acquired) ?? Infinity, 'by time acquired'), type: () => sortRuns((r) => ['blank', 'standard', 'check', 'unknown'].indexOf(r.role), 'by type') };
/** What Blood asks of the page itself after something was typed or chosen (the act `app`). */
const APP_USES = {
  see: (...args) => APP_DEEDS.see(...args),
  name: (k, to) => addCompound(to, result().peaks[k]),
  trace: (name) => useTrace(name),
  times: (as) => { if (as !== timesIn(now())) readTimes(as); },
  sort: (by) => SORTS[by]?.(),
  focus: (at) => $(at)?.focus(), reasons: (list) => giveReasons(list), review: (note) => reviewProject(note),
  rename: (i, to) => { if (to) renameCompound(i, to); else render(); },
  curve: (key, text, word, action, detail, patches) => kitCurveChange(key, text, word, null, () => change(action, detail, () => patches.forEach(patchState))),
  theirs: (i) => { S.at = S.runs[i].id; S.peak = null; refit(); render(); },
  who: (name) => { S.who = name; localStorage.setItem('isocratic-who', name); log('Change name', name); render(); },
};
export const appUses = (what, ...more) => APP_USES[what](...more);
function appPage(tree, more, lists = []) {
  const parts = grow(tree, more ? { ...APP_DEEDS, ...more } : APP_DEEDS);
  if (lists.length) for (const body of parts.flatMap((p) => [...(p?.querySelectorAll?.('[data-rows]') ?? [])])) { fillRows(body, lists[body.dataset.rows]); body.removeAttribute('data-rows'); }
  return parts;
}
const compoundColours = () => S.method.compounds.map((_, i) => colourAt(i));

/** What a text does to a run, as Blood says: a sentence where it cannot be read, or the action, its detail and what changes. */
const fileSays = (r, many) => [r.run.file, r.run.acquired, r.run.sample, many ? r.run.signals.map((s) => s.name) : null];
const cellSays = (r, c, t) => askRuns('appCell', c, S.runs.indexOf(r), r.role, r.prep, fileSays(r, traceNames().length > 1), t);
function setCell(r, c, t) {
  const said = cellSays(r, c, t); if (typeof said === 'string') return said;
  try { for (const patch of said[2]) if (c[1] === 'trace') setTrace(r, patch[1]); else patchState(patch); return null; } catch (e) { return e.message; }
}
let lastMark = 0;
function mark(e, i) {
  const on = !S.marked.has(S.runs[i].id), [a, b] = e.shiftKey ? [lastMark, i].sort((x, y) => x - y) : [i, i];
  for (const r of S.runs.slice(a, b + 1)) if (on) S.marked.add(r.id); else S.marked.delete(r.id);
  lastMark = i; render();
}
function sequence() {
  if (S.runs.some((r) => Object.keys(r.amounts).length)) S.each = true;
  const many = traceNames().length > 1, marked = S.runs.flatMap((r, i) => (S.marked.has(r.id) ? [i] : [])), [columns, tree, lists] = askRuns('appSequence', { runs: S.runs.map((r) => fileSays(r, many)), marked, each: S.each, weighed: S.weighed, undo: S.past.length, redo: S.next.length });
  const body = appPage(tree, null, lists), table = body[1].querySelector('table'), at = (e) => e.target.dataset.cell?.split(':').map(Number);
  // The table takes what happens in its cells, so that a long sequence is drawn quickly.
  table.onclick = (e) => { const t = e.target, i = t.closest('tbody tr')?.rowIndex - 1; if (!(i >= 0)) return; if (t.type === 'checkbox') mark(e, i); else if (t.nodeName === 'BUTTON') { if (t.className === 'link') toRun(i); else removeRuns([S.runs[i]]); } };
  table.onchange = (e) => {
    const [i, j] = at(e) ?? []; if (i == null) return;
    const r = S.runs[i], t = e.target.value.trim(), said = cellSays(r, columns[j], t);
    change(said[0], said[1], () => { const why = setCell(r, columns[j], t); if (why) throw new Error(why); });
  };
  table.onpaste = (e) => { const [i, j] = at(e) ?? []; if (i == null) return; const t = e.clipboardData.getData('text/plain'); if (!/[\t\n]/.test(t.trimEnd())) return; e.preventDefault(); pasteCells(t, i, j, columns.map((c) => ({ head: c[0], set: (r, text) => setCell(r, c, text) }))); };
  table.onkeydown = (e) => { const [i, j] = at(e) ?? [], d = { ArrowDown: 1, Enter: 1, ArrowUp: -1 }[e.key]; if (i == null || !d || e.target.nodeName !== 'INPUT') return; e.preventDefault(); const next = $(`[data-cell="${i + d}:${j}"]`); if (next) { next.focus(); next.select?.(); } else e.target.blur(); };
  return body;
}

function calibration() {
  const [tree, lists] = askRuns('appCalibration', compoundColours()), [bar, page] = appPage(tree, null, lists);
  // A standard is left out or brought back by a click on its point, or in the table below.
  for (const box of page.querySelectorAll('[data-curve]')) {
    const c = S.out.curves[box.dataset.curve], use = (id) => bloodDoes(['appStandard', c.compound, id, S.runs.find((r) => r.id === id).run.file]);
    box.onclick = (e) => { const hit = e.currentTarget.spots?.find((s) => Math.hypot(s.x - e.offsetX, s.y - e.offsetY) < 11); if (hit) use(hit.p.run); };
    box.closest('article').onchange = (e) => use(c.points[e.target.closest('tr').rowIndex - 1].run);
  }
  return [bar, kitCurveNote(), page];
}

/** The tables of the page as they stand, one below the other. */
const shownRows = () => [...document.querySelectorAll('.page table')].flatMap((t, k) => [...(k ? [[]] : []), ...[...t.rows].map((r) => [...r.cells].flatMap((c) => [c.innerText.trim().replace(/\s+/g, ' '), ...Array(c.colSpan - 1).fill('')]))]);
function results() {
  const theirs = S.runs.filter((r) => r.run.signals.some((s) => s.vendor?.length)), r = theirs.includes(now()) ? now() : theirs[0], { units, axis } = now().signal, places = theirs.map((x) => S.runs.indexOf(x));
  const facts = { part: S.part, colours: compoundColours(), now: { units, axis }, theirs: places, rings: S.runs.map((x) => result(x).amounts.map((a) => { const w = a.peak == null ? null : wordFor(x, a.peak); return w?.steady === 'hangs' ? w : 0; })) };
  if (S.part === 'Instrument' && r) Object.assign(facts, { their: S.runs.indexOf(r), theirRun: { axis: r.signal.axis }, compared: call('compare', { run: r.id, integration: { ...S.method.integration, peak_width_min: S.out.peak_width_min, widening: S.out.widening } }) });
  const [part, tree, lists] = askRuns('appResults', facts), body = appPage(tree, { ...WHY_DEEDS, ...WORTH_DEEDS, appPart: (to) => { if (to !== part) { S.part = to; render(); } } }, lists), table = body[1].querySelector('table');
  if (part === 'Amounts') markSoon();
  body[0].querySelector('[aria-haspopup]').onclick = (e) => menu(e.currentTarget, [S.method.compounds.length > 0 && ['Amounts as CSV', () => saveTable(amountRows(), 'amounts')], ['Every peak as CSV', () => saveTable(peakRows(), 'peaks')], ['Copy every peak', () => copyTable(peakRows())], ...takeWays()].filter(Boolean));
  if (part === 'Amounts' && table) table.onclick = (e) => { const tr = e.target.closest('tbody tr'), at = (e.target.closest('td')?.cellIndex ?? 0) - 2; if (tr) toRun(tr.rowIndex - 1, S.method.compounds[at] ? at : null); };
  return body;
}
const checks = () => appPage(askRuns('appChecks', ...faultFacts()), WHY_DEEDS);
const method = () => appPage(askRuns('appMethod'));
function audit() {
  const v = call('verify', { trail: S.trail });
  const [tree, lists] = askRuns('appAudit', v.intact, v.first_problem, troubles().length > 0, S.who, S.trail.map(({ entry: t, hash }) => [new Date(t.when).toLocaleString(), t.who, t.action, t.detail, hash.slice(0, 12)]), S.runs.length ? handChanges() : null);
  return appPage(tree, null, lists);
}

// What the engine reads out of the runs and the trail about changes made by hand, and the entries it writes. What stands
// on the page is Blood's (apps/page/reason_list.blood).
let lastHand = [];
/** What the engine finds in the runs and the trail as they stand, or nothing while its part is not here yet or the trail is not whole. */
export function handChanges() {
  if (lastHand[0] !== S.turn || lastHand[1] !== S.trail.at(-1)) {
    let all = null;
    try { all = call('hand_changes', { method: S.method, runs: savedRuns()[0], trail: S.trail }); for (const c of [...all.changes, all.review ?? {}]) c.when = c.when && new Date(c.when).toLocaleString(); } catch { return null; }
    lastHand = [S.turn, S.trail.at(-1), all];
  }
  return lastHand[2];
}
/** How many changes have no reason yet, for the tab. Nothing is asked while nobody changed anything. */
const withoutReason = () => (S.runs.some((r) => r.edits.length || r.skip.length) ? handChanges()?.missing ?? 0 : 0);
const intoTrail = (op, more) => { try { const { action, detail, ...rest } = call(op, { runs: savedRuns()[0], trail: S.trail, ...more }).entry; log(action, detail, rest); } catch (e) { toast(e.message); } render(); };
const giveReasons = (reasons) => intoTrail('give_reasons', { reasons });
const reviewProject = (note) => intoTrail('review_project', { method: S.method, note });

// Start page ------------------------------------------------------------

function welcome() {
  return el('main', { className: 'start' }, el('div', {}, el('canvas', { id: 'art', 'aria-hidden': 'true' }), el('h1', {}, 'Your chromatograms, without the vendor’s software'), el('p', {}, 'Open runs from different instruments, integrate them, build calibration curves and get amounts you can trace back to the raw file.'),
    el('div', { className: 'row' }, button('Open files', chooseFiles, { className: 'btn solid' }), button('Open folder', () => chooseFiles(null, true)), button('Try the demo', openDemo), button('Show me around', startTour, { className: 'btn quiet', title: 'A quick tour of the main parts, using the demo data' }), button('Compare two runs', pairMenu, { 'aria-haspopup': 'menu', title: 'Example pairs: a peptide, an antibody, a seized drug, an oligonucleotide, an e-liquid' }), button('See thirty runs together', openThirty, { title: 'Example injections of one product, with four planted faults' }), button('Plan a gradient', openPlanDemo, { title: 'Three example runs of one mixture, and what other gradients would do' }), button('Calculate', () => go('Calculate'), { title: 'Intervals, control charts, transfers, pools and more, from numbers you type or paste' })),
    kitCards(),
    el('p', { className: 'tiny' }, 'Reads Agilent ChemStation (.D folders, .ch, .uv) and OpenLab (.dx, .rslt, .sirslt), Shimadzu LabSolutions (.lcd, .gcd), Waters MassLynx (.raw folders), Chromeleon (.cmbx), Cytiva UNICORN (.zip), DataApex Clarity (.prm), AIA/ANDI (.cdf) from any vendor, the chromatograms in .mzML, Excel (.xlsx), and text exports from UNICORN, LabSolutions, Chromeleon, Empower, EZChrom (.asc) or a spreadsheet. Your files stay on this computer.')));
}

// Everything on the screen ----------------------------------------------

let shown = null;
export function render() {
  const some = S.runs.length > 0, frame = some ? frameNow() : null, [body, side] = PAGES[some ? frame.page : 'Calculate'];
  const main = () => el('main', { className: 'main', 'data-page': S.tab }, body());
  morph($('#app'), el('div', { id: 'app', className: some ? frame.look : 'empty' }, top(frame), ...(some ? [frame.list && sideList(frame), main(), side?.()] : [S.tab === 'Calculate' ? main() : welcome()]), footer(frame)));
  bindChart($('#chart'));
  const row = $('.table tr[aria-selected="true"]'), box = $('.table');
  if (row) {
    // The chosen peak is brought into view, and no row is left half behind the headings.
    const head = $('.table thead').offsetHeight, tops = [...row.parentElement.rows].map((r) => r.offsetTop - head), end = box.scrollHeight - box.clientHeight, low = row.offsetTop + row.offsetHeight - box.clientHeight;
    if (row.offsetTop - head < box.scrollTop) box.scrollTop = row.offsetTop - head;
    else if (low > box.scrollTop) box.scrollTop = tops.find((t) => t >= low + row.offsetHeight && t <= end) ?? tops.find((t) => t >= low) ?? low;
  }
  if (frame?.side) say(frame.said);
  $('.tabs [aria-current]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  markTabs();
  if (S.at !== shown) { shown = S.at; $('.run[aria-current="true"]')?.scrollIntoView({ block: 'nearest' }); }
  paint(); agentCheck();
}
/** Fades whichever end of the tab row can be scrolled to. */
const SNUG = ['snug', 'snugger', 'snuggest'];
function markTabs() {
  const t = $('.tabs'); if (!t) return;
  // How wide the letters are is known only here: the tabs move closer together step by step until the last one is in sight.
  const top = t.closest('.top'); top.classList.remove(...SNUG);
  if (innerWidth > 720) for (const step of SNUG) { if (t.scrollWidth <= t.clientWidth) break; top.classList.add(step); }
  if (!t.marked) { t.marked = true; t.addEventListener('scroll', markTabs, { passive: true }); }
  t.classList.toggle('more-left', t.scrollLeft > 1);
  t.classList.toggle('more-right', t.scrollWidth - t.scrollLeft - t.clientWidth > 1);
}

function chooseFiles(_, folder) { const i = el('input', { type: 'file', multiple: true, onchange: () => openFiles([...i.files]) }); if (folder) i.webkitdirectory = true; i.click(); }
function theme() { const d = document.documentElement, dark = d.dataset.theme !== 'dark'; d.dataset.theme = dark ? 'dark' : 'light'; localStorage.setItem('isocratic-theme', d.dataset.theme); render(); }
function palette() {
  if ($('.veil')) return;
  const list = [['Open files', chooseFiles], ['Open a folder', () => chooseFiles(null, true)], ['Open the demo', openDemo], ['Show me around: a quick tour (help)', startTour], ['Open thirty example runs to compare', openThirty], ['Open example scouting runs to plan a gradient', openPlanDemo], ...pairNames().map((d) => [`Open two example runs: ${d.name}`, () => openPair(d.name)]), ...LINKS.map(([text, url, words]) => [text, () => openAddress(url), '', words])];
  let on = 0, shown = list, wanted = false; const box = el('ul', { role: 'listbox', id: 'commands' });
  const run = (f) => { close(); f(); };
  const find = () => { const q = input.value.toLowerCase().split(/\s+/); shown = list.filter(([t, , , words]) => q.every((w) => `${t} ${words ?? ''}`.toLowerCase().includes(w))); };
  const draw = () => { box.replaceChildren(...shown.map(([t, f, k], i) => el('li', { role: 'option', id: `command-${i}`, 'aria-selected': String(i === on), onclick: () => run(f) }, t, k && el('kbd', {}, k)))); input.setAttribute('aria-activedescendant', `command-${on}`); box.children[on]?.scrollIntoView({ block: 'nearest' }); };
  const input = el('input', { placeholder: 'Type a command or a run name', 'aria-label': 'Find a command', role: 'combobox', 'aria-expanded': 'true', 'aria-controls': 'commands', oninput: () => { find(); on = 0; wanted = false; draw(); }, onkeydown: (e) => { const d = { ArrowDown: 1, ArrowUp: -1 }[e.key]; if (d) on = Math.max(0, Math.min(shown.length - 1, on + d)); else if (e.key === 'Enter') { e.preventDefault(); if (shown[on]) run(shown[on][1]); else wanted = true; return; } else return; e.preventDefault(); draw(); } });
  const close = overlay(el('div', { className: 'box', role: 'dialog', 'aria-label': 'Commands' }, input, box)); draw();
  // Every other command arrives with the tools. What was typed by then finds it, and Enter that found nothing yet does it.
  ready.then(() => withTools(() => {
    if (!input.isConnected) return;
    list.push(...askRuns('appPalette', S.tool, !!native, spectraHere()).map(([text, deed, key]) => [text, () => does(deed), key]));
    find(); if (wanted && shown[0]) run(shown[0][1]); else draw();
  }), () => {});
}
// Two keys stand before the engine has arrived. What the others do says Blood.
addEventListener('keydown', (e) => {
  const mod = e.metaKey || e.ctrlKey, key = e.key.toLowerCase(), here = document.activeElement, typing = /INPUT|SELECT|TEXTAREA/.test(here?.tagName) && here.type !== 'checkbox';
  if ($('.veil')) return;
  if (mod && key === 'o') { e.preventDefault(); chooseFiles(); return; }
  if (mod && key === 'k') { e.preventDefault(); here?.blur?.(); palette(); return; }
  if (typing && (!mod || key === 'z') || !S.runs.length && !(mod && key === 'z' && S.past.length)) return;
  const table = !!here?.closest?.('.table'), deed = askRuns('appKey', e.key, e.shiftKey, mod, e.altKey, table, S.tool, !!S.draft); if (!deed) return;
  e.preventDefault(); if (mod && key !== 'z') here?.blur?.();
  does(deed); if (table && deed[0] === 'pickPeak') $('.table tr[aria-selected="true"]')?.focus();
});
addEventListener('resize', () => { repaint(); markTabs(); });
addEventListener('beforeunload', (e) => { if (S.dirty && !native) e.preventDefault(); });
addEventListener('unhandledrejection', (e) => toast(String(e.reason?.message ?? e.reason)));
addEventListener('dragover', (e) => { e.preventDefault(); document.body.classList.add('drop'); });
addEventListener('dragleave', (e) => { if (!e.relatedTarget) document.body.classList.remove('drop'); });
addEventListener('drop', async (e) => {
  e.preventDefault(); document.body.classList.remove('drop');
  const found = [];
  const walk = async (entry, path) => {
    if (entry.isFile) { const f = await new Promise((ok, no) => entry.file(ok, no)); Object.defineProperty(f, 'webkitRelativePath', { value: path + f.name }); found.push(f); return; }
    const reader = entry.createReader();
    for (;;) { const part = await new Promise((ok, no) => reader.readEntries(ok, no)); if (!part.length) break; for (const x of part) await walk(x, `${path}${entry.name}/`); }
  };
  for (const entry of [...e.dataTransfer.items].map((i) => i.webkitGetAsEntry()).filter(Boolean)) await walk(entry, '');
  if (found.length) openFiles(found);
});

// Inside the desktop app: open projects handed over by the system, and ask before losing work.
async function joinDesktop() {
  const take = async () => { for (const [place, text] of await native.core.invoke('waiting_projects')) if (await settled()) await openProject(JSON.parse(text), place.name, place, text); };
  const win = native.window.getCurrentWindow(), full = async () => document.documentElement.classList.toggle('wide', Boolean(await win.isFullscreen?.()));
  addEventListener('resize', full); full();
  await win.onCloseRequested(async (e) => { if (!(await settled())) e.preventDefault(); });
  await native.event.listen('projects-waiting', take);
  await native.event.listen('menu', ({ payload }) => { if ($('.veil')) return; if (payload === 'open') chooseFiles(); else if (S.runs.length) ({ save: () => saveProject(), 'save-as': () => saveProject(true), report: () => report() })[payload]?.(); });
  await joinAgents();
  await take();
}

if (native && /Mac/.test(navigator.userAgent)) document.documentElement.classList.add('mac');
document.documentElement.dataset.theme = localStorage.getItem('isocratic-theme') || (matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light');
// The first page needs nothing from the engine, so it stands before the engine has arrived. What a person asks for
// in that moment waits for it: `ready` is awaited by everything that opens something.
if (!location.hash.startsWith('#demo')) render();
ready.then(() => { S.version = call('version').version; if (!$('#app').firstChild) render(); else $('.foot .version')?.replaceChildren(`Isocratic ${S.version}`); if (location.hash === '#demo') openDemo(); return native && joinDesktop(); }).catch((e) => $('#app').replaceChildren(el('p', { style: 'padding:40px' }, `Isocratic could not start. ${e.message}`)));

import { call, ready } from './engine.js';
import { clock, fixed, plain, readNumber, readRole, short, signed, size, when } from './names.js';
import { $, all, ask, button, el, heads, menu, morph, overlay, say, segments, select, toast } from './view.js';
import { colourAt, fitCanvas, ink } from './plot.js';
import { bindChart, copyPng, home, mapRow, paint, pointAt, refit, repaint, savePng, saveSvg, zoomTo, zoomed } from './chart.js';
import { ROLE, S, addCompound, amountRows, areaHead, change, compoundAt, copyTable, countsIn, heightHead, leftOut, log, methodIn, loose, nameOf, native, now, openDemo, openFiles, openProject, openThirty, pasteCells, peakRows, readTimes, redo, removeCompound, removePeak, removeRuns, renameCompound, result, saveMethod, saveProject, saveTable, setTrace, settled, sortRuns, timesIn, traceNames, troubles, undo, unit, useTrace } from './work.js';
import { report } from './report.js';
import { agentCheck, agentSwitch, joinAgents } from './agent.js';
import { askButton, openAsk, staysHere } from './assistant.js';
import { spectraPage, spectraSide } from './spectra.js';
import { togetherPage } from './together.js';
import { openPair, pairMenu, pairNames, twoPage } from './two.js';
import { openPlanDemo, planPage } from './plan.js';
import { kitCards, kitCurveChange, kitCurveNote, kitTemplates } from './kits.js';
import { amountPart, markSoon, ringKey, steadyPart, wordMark } from './steady.js';
import { figure } from './figure.js';
import { bracketChoice, comesTo, contentText, curveMore, judged, prepColumns, prepared, reasons, relatedPart, stated, sumOf, testCards, uniformityPart, verdictOn, verdictText, verdictWords } from './sums.js';
import { against, doubts, faultCards, faultIn, faults, forEverybody, isOwn, sizeInDoubt, troubleCount } from './why.js';
import { takeAway, takeWays } from './take.js';
import { startTour } from './tour.js';
import './hold.js';
import { LOGO } from './mark.js';

// Every page: its name, what it shows, and what stands beside it. A new page is one more line. The tabs
// stand in three groups: looking at runs, getting amounts, and whether to trust them. `first` starts one.
const PAGES = [
  { name: 'Review', body: review, runs: true, side: inspector },
  { name: 'Spectra', body: spectraPage, runs: true, side: spectraSide, only: () => S.runs.some((r) => r.run.spectra) },
  { name: 'Compare', body: twoPage, only: () => S.runs.length > 1 },
  { name: 'Together', body: togetherPage, only: () => S.runs.length > 2 },
  { name: 'Plan', body: planPage, only: () => S.method?.plan || (S.runs.length > 1 && methodIn() === 'min') },
  { name: 'Sequence', body: sequence, first: true },
  { name: 'Calibration', body: calibration, runs: true },
  { name: 'Results', body: results, runs: true },
  { name: 'Checks', body: checks, runs: true, first: true, count: () => troubleCount() },
  { name: 'Method', body: method },
  { name: 'Audit trail', body: audit },
];
// Some pages only make sense for some runs.
export const shownPages = () => PAGES.filter((p) => !p.only || p.only());
export function go(tab) { S.tab = tab; S.tool = null; render(); $('.page')?.scrollTo(0, 0); }

/** Turns to a run and stays with the compound that was being looked at. */
export function pick(id) {
  S.at = id;
  S.peak = result()?.amounts[S.last]?.peak ?? null;
  refit(); render();
}
const stepRun = (d) => { const i = S.runs.indexOf(now()) + d; if (S.runs[i]) pick(S.runs[i].id); };
export function pickPeak(k) { S.peak = k; const c = compoundAt(result(), k); if (c >= 0) S.last = c; render(); }
const use = (tool) => { S.tab = 'Review'; if (S.mode !== 'One') { S.mode = 'One'; home(); } S.tool = S.tool === tool ? null : tool; render(); };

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
function top() {
  const some = S.runs.length > 0;
  return el('header', { className: 'top', 'data-tauri-drag-region': native ? '' : null }, el('div', { className: 'brand', 'data-tauri-drag-region': native ? '' : null }, logo(), 'Isocratic'),
    some && el('nav', { className: 'tabs', 'aria-label': 'Pages' }, shownPages().map((p) => { const n = p.count?.() ?? 0; return el('button', { type: 'button', className: p.first ? 'first' : '', 'aria-current': S.tab === p.name ? 'page' : null, onclick: () => go(p.name) }, p.name, n > 0 && el('span', { className: 'count', title: `${S.out.failed} checks failed, for ${n} reason${n > 1 ? 's' : ''}` }, String(n))); })),
    el('div', { className: 'grow', 'data-tauri-drag-region': native ? '' : null }),
    some && button([el('span', { className: 'wordy' }, 'Find a command '), el('kbd', {}, '⌘K')], palette, { className: 'btn quiet find', title: 'Find a command or a run' }),
    some && askButton(), button('Open', chooseFiles), some && button('Save', () => saveProject()), some && button('Report', () => report(), { className: 'btn solid' }));
}
function footer() {
  const o = S.out;
  return el('footer', { className: 'foot' }, el('span', { className: 'links' }, LINKS.map(outsideLink)), S.runs.length > 0 && el('span', {}, `${S.name}${S.dirty ? ', not saved' : ''}`), o && el('span', { className: o.failed ? 'no' : '' }, o.passed + o.failed ? `${o.passed} checks passed${o.failed ? `, ${o.failed} failed` : ''}` : 'Nothing tested yet'), el('span', { className: 'grow' }), agentSwitch(), el('span', {}, staysHere()), el('span', { className: 'version' }, `Isocratic ${S.version}`));
}

// A dot has a colour for what is special about its run. What most runs share stands once above the list.
function status(r) {
  const { checks: c = [], verdict: v } = result(r) ?? {}, missed = c.filter((x) => !x.pass), own = missed.filter((x) => !faultIn(r, x.check, x.compound)?.shared);
  if (S.out.problems.some((x) => x.run === r.id) || own.length || v?.state === 'not usable') return 'bad';
  if (v) return v.state === 'partly usable' || against(r).causes.some(isOwn) ? 'look' : '';
  return c.length && !missed.length ? 'good' : '';
}
const statusText = (r) => { const v = against(r); return v ? `${verdictWords(v.whole)}${v.causes.length ? `: ${v.causes.map((c) => c.text).join('. ')}` : ''}` : { good: 'All checks pass', bad: 'A check failed' }[status(r)] ?? (result(r)?.checks?.length ? 'Misses a limit that most runs miss' : 'Not tested'); };
/** What a run holds, in a few words. */
const holds = (r) => { const own = Object.values(r.amounts), have = stated(r); return r.role === 'blank' || r.role === 'unknown' ? (r.dilution && r.dilution !== 1 ? `, diluted ${plain(r.dilution)}×` : '') : have != null ? `, ${have === r.amount ? plain(have) : short(have)}${unit()}` : own.length ? `, ${own.length} amounts` : ', no amount yet'; };
function sideList() {
  return el('aside', { className: 'side', 'aria-label': 'Runs' }, el('div', { className: 'head' }, el('span', {}, 'Runs'), S.chosen.size ? el('button', { type: 'button', className: 'link', title: 'Show every run again', onclick: () => { S.chosen.clear(); home(); render(); } }, `${S.chosen.size} chosen, clear`) : el('small', {}, String(S.runs.length)), S.out?.failed > 0 && el('button', { type: 'button', className: 'link no failed', onclick: () => go('Checks') }, `${S.out.failed} failed check${S.out.failed > 1 ? 's' : ''}`)),
    forEverybody(), el('div', { className: 'runs' }, S.runs.map((r, i) => {
      const picked = S.chosen.has(r.id);
      return el('button', { type: 'button', className: `run${picked ? ' picked' : ''}`, 'aria-current': String(r === now()), title: `${r.run.file}\n⌘ click or Ctrl click to compare`, onclick: (e) => compare(e, r), onpointerenter: () => pointAt(r.id), onpointerleave: () => pointAt(null) },
        el('span', { className: 'n' }, String(i + 1)), el('span', { className: 'name' }, nameOf(r)), el('span', { className: `dot ${status(r)}`, role: 'img', 'aria-label': statusText(r), title: statusText(r) }),
        el('span', { className: 'meta' }, ROLE[r.role] + holds(r), r.edits.length ? `, ${r.edits.length} hand edit${r.edits.length > 1 ? 's' : ''}` : ''));
    })));
}
/** A plain click opens a run. With ⌘, Ctrl or Shift it joins the ones being compared. */
function compare(e, r) {
  if (!(e.metaKey || e.ctrlKey || e.shiftKey)) { pick(r.id); return; }
  if (!S.chosen.size) S.chosen.add(now().id);
  if (e.shiftKey) { const [a, b] = [S.runs.indexOf(now()), S.runs.indexOf(r)].sort((x, y) => x - y); S.runs.slice(a, b + 1).forEach((x) => S.chosen.add(x.id)); } else if (S.chosen.has(r.id) && r !== now()) S.chosen.delete(r.id); else S.chosen.add(r.id);
  S.tab = 'Review'; if (S.mode === 'One') S.mode = 'Overlay';
  home(); render();
}

// Review ----------------------------------------------------------------

function review() {
  const res = result(), one = S.mode === 'One', names = traceNames(), n = S.runs.length, near = zoomed();
  const height = Math.round(18 + Math.min(200, Math.max(5, Math.min(13, 170 / n)) * n)), hasTheirs = one && now().signal.vendor?.some((p) => p.baseline);
  return [
    el('div', { className: 'bar' }, el('h1', { title: now().run.file }, one ? nameOf(now()) : S.chosen.size ? `${S.chosen.size} runs` : 'All runs'),
      segments('How to show runs', [['One', 'One'], ...['Overlay', 'Stacked'].map((m) => [m, m, n < 2 ? 'Open a second run to compare' : '', n < 2 && S.mode !== m])], S.mode, (m) => { S.mode = m; S.tool = null; home(); render(); }),
      names.length > 1 && select('Detector signal', names.map((x) => [x, x]), now().signal.name, useTrace, { className: 'trace', title: 'Detector signal, for every run that has it' }),
      el('span', { className: 'sep' }),
      button('Draw baseline', () => use('Draw'), { 'aria-pressed': String(S.tool === 'Draw'), disabled: !one, title: 'Measure a peak between two points you choose (I)' }),
      button('Split', () => use('Split'), { 'aria-pressed': String(S.tool === 'Split'), disabled: !one, title: 'Cut a peak in two (S)' }),
      button('Remove', removePeak, { disabled: !one || S.peak == null, title: 'Remove the selected peak (Delete)' }),
      el('span', { className: 'sep' }),
      button('Undo', undo, { className: 'btn quiet', disabled: !S.past.length, title: 'Undo (⌘Z)' }), button('Redo', redo, { className: 'btn quiet', disabled: !S.next.length, title: 'Redo (⇧⌘Z)' })),
    n > 1 && el('div', { className: 'map' }, el('canvas', { id: 'map', style: `height:${height}px`, title: 'Every run, darker where more was detected. Click a row to open it', onclick: (e) => mapRow && pick(S.runs[mapRow(e.offsetY)].id) })),
    el('div', { className: 'chart' }, el('canvas', { id: 'chart', tabIndex: 0, role: 'img', 'aria-label': `Chromatogram of ${nameOf(now())}, ${res.peaks.length} peaks. The table below holds the same numbers` }),
      el('div', { className: 'read', id: 'read' }), el('div', { className: 'tip', id: 'tip', hidden: true, 'aria-hidden': 'true' }),
      el('div', { className: 'corner' },
        hasTheirs && button('Instrument’s baseline', () => { S.theirs = !S.theirs; render(); }, { className: 'btn quiet', 'aria-pressed': String(S.theirs), title: 'Dashed: where the instrument software drew its baselines' }),
        near && el('span', { className: 'zoom' }, `${fixed(S.view.x0, 2)} to ${fixed(S.view.x1, 2)} ${countsIn()}`),
        !one && leftOut().length > 0 && el('span', { className: 'zoom' }, `${leftOut().length} counted in ${[...new Set(leftOut().map(countsIn))].join(', ')}, not drawn`),
        button('Show all', () => { home(); render(); }, { className: near ? 'btn on' : 'btn quiet', disabled: !near, title: 'Show the whole run (F)' }),
        button('Figure', (e) => menu(e.currentTarget, [['Copy picture', copyPng], ['Save as PNG', savePng, 'for slides'], ['Save as SVG', saveSvg, 'as on screen'], ['Figure for a journal', figure, 'exact size'], ['Save the run', () => takeAway('aia'), 'AIA .cdf']]), { className: 'btn quiet', 'aria-haspopup': 'menu' })),
      S.tool && el('div', { className: 'hint' }, S.tool === 'Split' ? 'Click where the peak should be cut. Esc to stop' : 'Drag from the start of the peak to its end. Esc to stop')),
    el('div', { className: 'table' }, peakTable(res)),
  ];
}
const SIDES = { B: 'the baseline', V: 'a valley', T: 'the tail of a larger peak' };
const kindText = (p) => (p.kind === 'Fit' ? 'Separated from its neighbour with fitted curves' : p.kind === 'MM' ? 'Baseline drawn by hand' : p.kind === 'TT' ? 'Rides on the tail of a larger peak and is measured from that tail. Other software calls this a skim' : `Starts at ${SIDES[p.kind[0]] ?? p.kind[0]}, ends at ${SIDES[p.kind[1]] ?? p.kind[1]}. Other software writes ${p.kind}`);
/** How a peak was cut out, in words. The two letters other software uses are in the hint. */
const kindWords = (p) => { const word = { BB: 'to baseline', Fit: 'fitted curve', MM: 'By hand' }[p.kind] ?? (/T/.test(p.kind) ? 'on a tail' : /V/.test(p.kind) ? 'shared valley' : p.kind); return p.manual && p.kind !== 'MM' ? `${word}, by hand` : word; };
const flag = (list) => list.length > 0 && el('span', { className: 'care', title: list.join('\n'), role: 'img', 'aria-label': `Warning: ${list.join('. ')}` }, ' ⚠');
/** Why a field is empty, in place of nothing. */
const blankFor = (text, title) => el('span', { className: 'dim none', title }, text);
const noWidth = (p) => (/shoulder/i.test(p.warnings.join()) && p.kind === 'Fit' ? 'a shoulder' : p.warnings.some((w) => /Hardly separated|Merged|valley/.test(w)) || p.kind.includes('V') ? 'too close to a neighbour' : 'no width at half height');
const noTailing = (p) => {
  if (p.warnings.some((w) => /^Flat top/.test(w))) return blankFor('flat top', 'Tailing is measured from the top down, and the top of this peak is missing');
  if (/V/.test(p.kind) || p.warnings.some((w) => /^Cut off/.test(w))) return blankFor('cut off', 'Tailing is measured at 5% of the height, and there a neighbour or the end of the run cuts this peak off');
  return blankFor('no clear foot', 'Tailing is measured at 5% of the height. Between its start and its end this peak does not come down that far');
};
/** Millions of plates nearly always come from a spike. In full, such a number would push the table apart. */
const platesText = (n) => (n > 2e6 ? el('span', { className: 'none', title: `${fixed(n, 0)}. So many usually mean a spike, not a peak from a column` }, 'over 2 million') : fixed(n, 0));
const noNoise = (p) => (p.noise_widths ? 'no noise' : p.width_half_min == null ? 'no width' : 'no quiet stretch');
function peakTable(res) {
  if (!res.peaks.length) return el('p', { className: 'lead', style: 'padding:16px' }, S.method.integration.min_height != null ? 'No peak in this run is taller than the smallest height in Method.' : 'No peak stands clear of the noise in this run. Draw baseline measures one anyway.');
  const L = S.method.limits, miss = (bad) => (bad ? 'no' : ''), u = unit() && ` (${unit().trim()})`, first = !S.method.compounds.length;
  const biggest = res.peaks.reduce((b, p, k) => (p.area > res.peaks[b].area ? k : b), 0);
  return el('table', { className: 'found' }, heads([['Peak', 'l'], [unitHead('Retention', ` (${countsIn()})`)], [unitHead('Amount', u)], [unitHead('Area', areaHead())], ['Area %', 'opt'], [unitHead('Height', heightHead()), 'opt'], 'Resolution', 'Tailing', 'Plates', ['S/N', '', 'Signal to noise'], ['Type', 'l kind', 'How the peak meets its neighbours']]),
    el('tbody', {}, res.peaks.map((p, k) => {
      const c = compoundAt(res, k), a = res.amounts[c], on = k === S.peak, narrow = p.width_half_min == null && p.resolution == null && p.tailing == null && p.plates == null;
      return el('tr', { className: 'pick', 'aria-selected': String(on), tabIndex: on || (S.peak == null && !k) ? 0 : -1, onclick: () => pickPeak(k), ondblclick: () => { zoomTo(p); render(); } },
        el('td', { className: 'l' }, el('span', { className: 'chip', style: `background:${c < 0 ? 'var(--plain)' : colourAt(c)}` }), a?.compound ?? el('span', { className: 'dim' }, `Peak ${k + 1}`), flag(doubts(now(), k))),
        el('td', {}, fixed(p.retention_min, 3)), el('td', { className: a?.amount != null && unfit(now(), c) ? 'no' : '', title: a?.note ?? '' }, first && k === biggest ? el('button', { type: 'button', className: 'link', onclick: (e) => { e.stopPropagation(); pickPeak(k); nameIt(p); } }, 'Name a peak') : a && a.amount == null ? blankFor(a.note === 'internal standard' ? 'int. std.' : 'no standards', a.note ?? 'Fill in under Sequence how much each standard holds') : short(a?.amount), a?.note && a.amount != null && el('span', { className: 'care' }, ' *')), el('td', {}, size(p.area)), el('td', { className: 'soft opt' }, fixed(p.area_percent)), el('td', { className: 'opt' }, size(p.height)),
        narrow ? el('td', { colSpan: 3 }, blankFor(noWidth(p), 'Resolution, tailing and plates need the width of the peak at half its height, and here it cannot be measured')) : [el('td', { className: miss(c >= 0 && p.resolution != null && p.resolution < L.min_resolution) }, p.resolution == null ? blankFor(k ? '–' : 'first peak', k ? 'The peak before it has no width at half its height' : 'Resolution is measured from the peak before') : fixed(p.resolution)), el('td', { className: miss(c >= 0 && p.tailing != null && ((L.max_tailing != null && p.tailing > L.max_tailing) || p.tailing < L.min_tailing)) }, p.tailing == null ? noTailing(p) : fixed(p.tailing)), el('td', { className: miss(c >= 0 && p.plates != null && p.plates < L.min_plates) }, platesText(p.plates))], el('td', {}, p.signal_to_noise == null ? blankFor(noNoise(p), p.noise_widths ? 'This trace has no noise to measure, as if it was computed or filtered' : 'Noise is measured in a quiet stretch beside the peak, and there is none') : fixed(p.signal_to_noise, 0)),
        el('td', { className: 'l soft kind', title: kindText(p) }, kindWords(p)));
    })));
}
/** A heading whose unit goes on a second line, in one piece, where the column is narrow. */
const unitHead = (word, unitText) => [word, unitText && ' ', unitText && el('span', { className: 'whole' }, unitText.trim())];
const nameIt = async (p, a) => addCompound(await ask(a ? 'New name' : 'Name this peak', a?.compound ?? ''), p);

const facts = (rows) => el('dl', { className: 'facts' }, rows.filter((x) => x && x[1]).map(([k, v, title]) => [el('dt', {}, k), el('dd', { title }, v)]));
export const sentence = (t) => t[0].toUpperCase() + t.slice(1);
// What the instrument's own software said about the same peak.
function beside(r, p) {
  const list = r.signal.vendor; if (!list?.length) return null;
  const far = (v) => Math.abs(v.retention_min - p.retention_min), v = list.reduce((a, b) => (far(b) < far(a) ? b : a)), off = (a, b) => [size(b), el('small', {}, ` ${signed((a / b - 1) * 100)}% here`)];
  return el('section', {}, el('h2', {}, 'Instrument software'), far(v) > Math.max(0.03, p.width_half_min ?? 0) ? el('p', { className: 'soft' }, 'It did not report this peak.')
    : facts([['Retention', `${fixed(v.retention_min, 3)} ${countsIn(r)}`], ['Area', off(p.area, v.area)], ['Height', off(p.height, v.height)], v.kind && ['Type', v.kind]]),
    el('button', { type: 'button', className: 'link', style: 'margin-top:8px', onclick: () => { S.part = 'Instrument'; go('Results'); } }, 'Compare every peak'));
}
/** The fractions that were being collected while this peak passed the detector. */
function fractions(r, p) {
  const list = (r.run.marks ?? []).filter((m) => m.kind === 'fraction'), k = list.findLastIndex((m) => m.at <= p.start_min), under = list.filter((m, i) => i === k || (m.at > p.start_min && m.at < p.end_min));
  return under.length > 1 ? `${under[0].text} to ${under.at(-1).text}` : under[0]?.text;
}
// What the verdict on a sample says already.
const JUDGED = { has: (note) => !!result()?.verdict && ['above highest standard', 'does not fit the curve', 'outside 80 to 120% of the standard'].includes(note) };
const setRole = (r, role) => change('Change sample type', `${r.run.file}: ${ROLE[role]}`, () => { r.role = role; });
const setAmount = (r, v) => change('Change amount', `${r.run.file}: ${plain(v) || 'none'}`, () => { r.amount = v; });
function inspector() {
  const r = now(), res = result(), p = res.peaks[S.peak], c = compoundAt(res, S.peak), a = res.amounts[c], curve = S.out.curves[c], notes = [...r.run.notes, ...res.notes];
  return el('aside', { className: 'info', 'aria-label': 'Selected peak and run' },
    p ? el('section', {}, el('h2', {}, c >= 0 && el('span', { className: 'chip', style: `background:${colourAt(c)}` }), a?.compound ?? `Peak ${S.peak + 1}`, el('button', { type: 'button', className: 'link right', onclick: () => nameIt(p, a) }, a ? 'Rename' : 'Name this peak')),
      a?.amount != null ? amountPart() : el('div', { className: 'big' }, fixed(p.retention_min, 3), el('small', {}, countsIn(r))),
      a?.error_percent != null && el('p', { className: 'soft', style: 'margin-top:4px' }, `${signed(a.error_percent)}% from the stated ${r.amounts[a.compound] != null ? plain(r.amounts[a.compound]) : stated(r) === r.amount ? plain(r.amount) : short(stated(r))}${unit()}`),
      a?.prepared && el('p', { style: 'margin-top:4px' }, contentText(a.prepared)), a?.prepared && el('p', { className: 'soft small' }, a.prepared.sum),
      a && verdictOn(r, a.compound),
      a && unfit(r, c) && S.runs.some((x) => x.demo != null) && el('p', { className: 'soft small' }, 'One check here fails on purpose. ', el('button', { type: 'button', className: 'link', onclick: () => go('Checks') }, 'See why under Checks'), '.'),
      a?.note && !JUDGED.has(a.note) && el('p', { className: a.note === 'internal standard' ? 'soft' : 'note' }, sentence(a.note)),
      // What puts the size in doubt first, and loud. The rest describes the peak.
      [...(a?.flags ?? p.warnings)].map((w) => [w, sizeInDoubt(w, !!a)]).sort((x, y) => y[1] - x[1]).map(([w, loud]) => el('p', { className: loud ? 'note' : 'soft small aside' }, w)),
      curve?.fit && el('canvas', { id: 'mini', className: 'mini', title: 'Where this result sits on the calibration curve' }))
      : el('section', {}, el('p', { className: 'soft' }, res.peaks.length ? 'Select a peak to see its amount, its shape and its place on the calibration curve. Its round handles move the baseline.' : 'Nothing to select in this run.')),
    p && steadyPart(),
    p && el('section', {}, el('h2', {}, 'Measurements'), facts([['Retention', `${fixed(p.retention_min, 3)} ${countsIn(r)}`], [`Area${areaHead(r)}`, size(p.area)], ['Height', `${size(p.height)} ${r.signal.units}`], ['Width at half height', p.width_half_min && `${fixed(p.width_half_min, 4)} ${countsIn(r)}`], ['Plates', p.plates == null ? null : platesText(p.plates)], ['Tailing', fixed(p.tailing)], ['Asymmetry', fixed(p.asymmetry)], ['Resolution', fixed(p.resolution)], ['Retention factor', fixed(p.retention_factor)], ['Signal to noise', fixed(p.signal_to_noise, 0), p.noise_widths && `Noise measured over ${p.noise_widths} peak widths${p.noise_span ? `, from ${fixed(p.noise_span[0])} to ${fixed(p.noise_span[1])} ${countsIn(r)}` : ''}`], ['Baseline', `${fixed(p.start_min, 3)} to ${fixed(p.end_min, 3)}`], ['Fraction marks', fractions(r, p), 'The fractions the file marks between the start and the end of this peak. The volume between detector and collector is not taken into account'], ['Type', kindWords(p), kindText(p)]])),
    p && beside(r, p),
    el('section', {}, el('h2', {}, 'Run'), S.out.problems.filter((x) => x.run === r.id).map((x) => el('p', { className: 'note bad' }, sentence(x.problem))), notes.map((n) => el('p', { className: /^(Volumes count from|The flow changed|The file also holds)/.test(n) ? 'soft small' : 'note' }, n)),
      loose(r) && el('div', { className: 'field' }, el('span', { className: 'soft' }, 'Times are in'), segments('Times are in', [['minutes', 'Minutes'], ['seconds', 'Seconds']], timesIn(r), readTimes)),
      el('div', { className: 'field' }, el('span', { className: 'soft' }, 'Sample type'), select('Sample type', Object.entries(ROLE), r.role, (v) => setRole(r, v))),
      (r.role === 'standard' || r.role === 'check') && result(r).prepared && el('p', { className: 'soft small' }, `Prepared: ${result(r).prepared.sum}${unit()}`),
      (r.role === 'standard' || r.role === 'check') && !result(r).prepared && field(`Stated amount${unit() && ` (${unit().trim()})`}`, r.amount, (v) => setAmount(r, v), { placeholder: Object.keys(r.amounts).length ? 'see Sequence' : '' }),
      el('div', { style: 'height:8px' }), facts([['File', r.run.file.length > 26 ? `…${r.run.file.slice(-25)}` : r.run.file, r.run.file], ['Injection', r.run.injection && String(r.run.injection)], ['Format', r.run.format], ['Detector', r.signal.name], ['Acquired', when(r.run.acquired)], ['Operator', r.run.operator], ['Method', r.run.method], ['Points', fixed(r.signal.values.length, 0)], ['Noise', `${short(res.noise, 3)} ${r.signal.units}`], ['Fingerprint', el('code', { title: `SHA-256 of the file: ${r.run.sha256}` }, r.run.sha256.slice(0, 12))]]),
      r.edits.length > 0 && el('div', { style: 'margin-top:10px' }, button(`Clear ${r.edits.length} hand edit${r.edits.length > 1 ? 's' : ''}`, () => change('Clear hand edits', r.run.file, () => { r.edits = []; })))));
}
let fields = 0;
/** A label with its box. What cannot be read as a number is refused and the old value comes back. */
export function field(text, value, set, more = {}) {
  const id = `field-${++fields}`;
  return el('div', { className: 'field' }, el('label', { htmlFor: id, title: more.title }, text), el('input', { id, value: more.text ? value ?? '' : plain(value), inputMode: more.text ? 'text' : 'decimal', placeholder: more.placeholder ?? '', autocomplete: 'off', onchange: (e) => { const t = e.target.value.trim(); if (more.text) { set(t); return; } const v = t === '' ? null : readNumber(t); if (t !== '' && v == null) { toast(`${text} needs a number`); render(); return; } set(v); } }));
}

// Sequence --------------------------------------------------------------

const number = (what, put, above) => (r, t) => { const v = t === '' ? null : readNumber(t); if ((t !== '' && v == null) || v < 0 || (above && v === 0)) return `${what} needs a number${above ? ' above 0' : ''}, not “${t}”`; put(r, v); return null; };
/** The cells of a row, in order. Pasting walks along them. */
function columns() {
  const names = traceNames(), u = unit() && ` (${unit().trim()})`;
  return [
    { head: 'Sample', get: nameOf, set: (r, t) => { r.sample = t && t !== r.run.sample ? t : null; }, wide: true },
    { head: 'Type', get: (r) => r.role, set: (r, t) => { const v = ROLE[t] ? t : readRole(t); if (!v) return `“${t}” is no sample type`; r.role = v; return null; }, options: () => Object.entries(ROLE) },
    { head: `Amount${u}`, get: (r) => (result(r).prepared ? '' : plain(r.amount)), hint: (r) => short(result(r).prepared?.amount), set: (r, t) => (t && result(r).prepared ? 'This amount comes from the weight and the volume. Empty those to type one' : number('Amount', (x, v) => { x.amount = v; })(r, t)), title: 'What a standard or check holds of every compound' },
    ...(S.each ? S.method.compounds.map((c) => ({ head: c.name, get: (r) => plain(r.amounts[c.name]), hint: (r) => (result(r).prepared ? short(result(r).prepared.amount) : plain(r.amount)), set: number(c.name, (r, v) => { if (v == null) delete r.amounts[c.name]; else r.amounts[c.name] = v; }), title: `What a standard or check holds of ${c.name}, where that is not the amount on the left` })) : []),
    { head: 'Dilution', get: (r) => plain(r.dilution), hint: () => '1', set: number('Dilution', (r, v) => { r.dilution = v; }, true), title: 'Times the sample was diluted. Its amounts are multiplied by it' },
    ...(S.weighed || prepared() ? prepColumns(number) : []),
    ...(names.length > 1 ? [{ head: 'Signal', get: (r) => String(r.trace), set: (r, t) => { try { setTrace(r, t); return null; } catch (e) { return e.message; } }, options: (r) => r.run.signals.map((s, i) => [String(i), s.name]) }] : []),
  ];
}
function sequence() {
  const cols = columns(), marked = S.runs.filter((r) => S.marked.has(r.id)), own = S.runs.some((r) => Object.keys(r.amounts).length), dated = S.runs.some((r) => r.run.acquired);
  if (own) S.each = true;
  const put = (r, c, t) => { let why; const ok = change(`Change ${c.head.replace(/ \(.*/, '').toLowerCase()}`, `${r.run.file}: ${c.options ? c.options(r).find(([v]) => v === t)?.[1] ?? t : t || 'none'}`, () => { why = c.set(r, t); if (why) throw new Error(why); }); return ok; };
  const cell = (r, i, c, j) => el('td', { className: c.wide ? 'l' : '' }, c.options ? select(`${c.head}, row ${i + 1}`, c.options(r), c.get(r), (v) => put(r, c, v), { 'data-cell': `${i}:${j}` })
    : el('input', { 'data-cell': `${i}:${j}`, 'aria-label': `${c.head}, row ${i + 1}`, value: c.get(r), placeholder: c.hint?.(r) ?? '', autocomplete: 'off', inputMode: c.wide || c.text ? 'text' : 'decimal', onchange: (e) => put(r, c, e.target.value.trim()),
      onpaste: (e) => { const t = e.clipboardData.getData('text/plain'); if (!/[\t\n]/.test(t.trimEnd())) return; e.preventDefault(); pasteCells(t, i, j, cols); },
      onkeydown: (e) => { const d = { ArrowDown: 1, Enter: 1, ArrowUp: -1 }[e.key]; if (!d) return; e.preventDefault(); const next = $(`[data-cell="${i + d}:${j}"]`); if (next) { next.focus(); next.select?.(); } else e.target.blur(); } }));
  const bulk = (word, act) => { const list = S.runs.filter((r) => S.marked.has(r.id)); change(word, list.map((r) => r.run.file).join(', '), () => list.forEach(act)); };
  return [
    el('div', { className: 'bar' }, el('h1', {}, 'Sequence'),
      ...(marked.length ? [el('span', { className: 'soft' }, `${marked.length} selected`), select('Set type of selected runs', [['', 'Set type'], ...Object.entries(ROLE)], '', (v) => v && bulk(`Change sample type to ${ROLE[v]}`, (r) => { r.role = v; }), { className: 'auto' }),
        button('Set amount', async () => { const t = await ask('Amount for every selected run'); if (t == null) return; const v = t === '' ? null : readNumber(t); if (t && !(v >= 0)) { toast('Amount needs a number'); return; } bulk(`Change amount to ${t || 'none'}`, (r) => { r.amount = v; }); }),
        marked.length > 1 && button('Compare', () => { S.chosen = new Set(S.marked); S.mode = 'Overlay'; S.at = marked[0].id; home(); go('Review'); }), button('Remove', () => removeRuns(marked)), button('Clear selection', () => { S.marked.clear(); render(); }, { className: 'btn quiet' })]
        : [button('Add files', chooseFiles), select('Sort runs', [['', 'Sort by'], ['name', 'Name'], ['time', 'Time acquired'], ['type', 'Type']], '', (v) => ({ name: () => sortRuns(nameOf, 'by name'), time: () => sortRuns((r) => clock(r.run.acquired) ?? Infinity, 'by time acquired'), type: () => sortRuns((r) => ['blank', 'standard', 'check', 'unknown'].indexOf(r.role), 'by type') })[v]?.(), { className: 'auto' }),
          S.method.compounds.length > 1 && button('Amount per compound', () => { if (S.each && own) { toast('Some runs have amounts of their own. Empty those cells first'); return; } S.each = !S.each; render(); }, { 'aria-pressed': String(S.each) }),
          button('Weights and volumes', () => { if (prepared()) { toast('Some runs have a preparation. Empty those cells first'); return; } S.weighed = !S.weighed; render(); }, { 'aria-pressed': String(!!S.weighed || prepared()), title: 'Work out amounts from what was weighed, dissolved and diluted' })]),
      el('div', { className: 'grow' }), button('Undo', undo, { className: 'btn quiet', disabled: !S.past.length }), button('Redo', redo, { className: 'btn quiet', disabled: !S.next.length })),
    el('div', { className: 'page' }, el('p', { className: 'lead' }, 'What each run is, and what the standards hold. Copy cells in a spreadsheet and paste them into any cell here: they fill to the right and down.'),
      el('table', { className: 'grid snug' }, heads([el('input', { type: 'checkbox', 'aria-label': 'Select every run', checked: marked.length === S.runs.length, indeterminate: marked.length > 0 && marked.length < S.runs.length, onchange: () => { if (marked.length) S.marked.clear(); else S.runs.forEach((r) => S.marked.add(r.id)); render(); } }), '', ...cols.map((c) => [c.head, c.wide || c.options ? 'l' : '', c.title]), ...(prepared() ? [['Comes to', 'l']] : []), ['File', 'l'], ...(dated ? [['Acquired', 'l']] : []), '']),
        el('tbody', {}, S.runs.map((r, i) => el('tr', { 'aria-selected': String(S.marked.has(r.id)) },
          el('td', {}, el('input', { type: 'checkbox', 'aria-label': `Select row ${i + 1}`, checked: S.marked.has(r.id), onclick: (e) => mark(e, i) })), el('td', {}, el('button', { type: 'button', className: 'link', title: 'Open in Review', onclick: () => { S.tab = 'Review'; pick(r.id); } }, String(i + 1))),
          cols.map((c, j) => cell(r, i, c, j)), prepared() && el('td', { className: 'l soft', title: sumOf(r) }, comesTo(r)), el('td', { className: 'l soft file', title: r.run.file }, r.run.file), dated && el('td', { className: 'l soft' }, when(r.run.acquired)), el('td', {}, button('Remove', () => removeRuns([r]), { className: 'btn quiet', 'aria-label': `Remove row ${i + 1}` }))))))),
  ];
}
/** The mean of repeats, with what it counts: an amount where there is one, else an area or a height. */
export const meanText = (g) => (g.mean == null ? '' : g.of === 'amount' ? `${short(g.mean)}${unit()}` : `${size(g.mean)} ${(S.method.calibration.height ? heightHead() : areaHead()).slice(2, -1) || (S.method.calibration.height ? 'height' : 'area')}`);
let lastMark = 0;
function mark(e, i) {
  const on = !S.marked.has(S.runs[i].id), [a, b] = e.shiftKey ? [lastMark, i].sort((x, y) => x - y) : [i, i];
  for (const r of S.runs.slice(a, b + 1)) if (on) S.marked.add(r.id); else S.marked.delete(r.id);
  lastMark = i; render();
}

// Calibration -----------------------------------------------------------

export const equation = (f) => { const [b0, b1, b2] = f.coefficients, part = (v, d, x) => (v ? ` ${v < 0 ? '−' : '+'} ${short(Math.abs(v), d)}${x}` : ''); return `y = ${short(b1, 5)}x${part(b2, 4, 'x²')}${part(b0, 4, '')}`; };
function toggleStandard(name, r) { const on = r.skip.includes(name); change(on ? 'Include standard' : 'Leave out standard', `${name}, ${r.run.file}`, () => { r.skip = on ? r.skip.filter((n) => n !== name) : [...r.skip, name]; }); }
function calibration() {
  const C = S.method.calibration, comps = S.method.compounds;
  const choose = (text, key, options) => segments(text, options, C[key], (v, t) => kitCurveChange(key, text, t, v, () => change('Change calibration', `${text}: ${t}`, () => { C[key] = v; })));
  const runOf = (id) => S.runs.find((r) => r.id === id), base = C.height ? 'height' : 'area';
  const card = (c, i) => {
    const f = c.fit, head = (right) => el('header', {}, el('h2', {}, el('span', { className: 'chip', style: `background:${colourAt(i)}` }), c.compound), right);
    if (c.internal) {
      const got = S.runs.map((r) => { const a = result(r).amounts[i]; return [r, a.peak == null ? null : result(r).peaks[a.peak][base]]; }).filter(([r]) => r.role !== 'blank'), have = got.map((x) => x[1]).filter((v) => v != null), mean = have.reduce((x, y) => x + y, 0) / have.length;
      return el('article', { className: 'card' }, head(el('span', { className: 'soft' }, 'Internal standard')), el('p', { className: 'soft' }, `Every other ${base} is divided by its ${base} in the same run. A run where it is far from the others deserves a look.`),
        el('table', {}, heads([['Run', 'l'], sentence(base), 'Of the mean']), el('tbody', {}, got.map(([r, v]) => el('tr', { className: 'pick', onclick: () => { S.tab = 'Review'; S.last = i; pick(r.id); } }, el('td', { className: 'l' }, nameOf(r)), el('td', {}, v == null ? el('span', { className: 'no' }, 'not found') : size(v)), el('td', { className: v != null && Math.abs(v / mean - 1) > 0.2 ? 'care' : '' }, v == null ? '' : `${fixed((v / mean) * 100, 0)}%`))))));
    }
    return el('article', { className: 'card' }, head(f && !c.brackets ? el('span', { className: c.pass === false ? 'no' : 'soft' }, f.r2 == null ? 'One point' : `R² ${f.r2.toFixed(4)}`) : null),
      c.problem && el('p', { className: 'note' }, c.points.length ? c.problem : 'No standard with a stated amount holds this compound yet. Set types and amounts under Sequence.'),
      c.points.length > 0 && el('canvas', { 'data-curve': i, role: 'img', 'aria-label': `Calibration curve of ${c.compound}. The table below holds the same numbers`, title: 'Click a standard to leave it out or bring it back', onclick: (e) => { const hit = e.currentTarget.spots?.find((s) => Math.hypot(s.x - e.offsetX, s.y - e.offsetY) < 11); if (hit) toggleStandard(c.compound, runOf(hit.p.run)); } }),
      f && el('p', { className: 'soft small' }, c.brackets ? 'The line shows all standards together. Samples use their own bracket below.' : equation(f), f.lod != null && !c.brackets && [el('br'), `Detection limit ${short(f.lod, 3)}${unit()}, quantitation limit ${short(f.loq, 3)}${unit()}`]), c.detection_note && !c.brackets && el('p', { className: 'soft small' }, `${c.detection_note}.`), curveMore(c), c.notes.map((n) => el('p', { className: 'note' }, n)),
      c.points.length > 0 && el('table', {}, heads([['Standard', 'l'], 'Stated', 'Found', 'Error', 'Used']), el('tbody', {}, c.points.map((p) => { const r = runOf(p.run), out = p.skipped || p.zero; return el('tr', { className: out ? 'out' : '' }, el('td', { className: 'l' }, nameOf(r)), el('td', {}, plain(p.amount)), el('td', {}, short(p.back)), el('td', { className: !out && Math.abs(p.error_percent) > S.method.limits.max_error_percent ? 'no' : '' }, p.error_percent == null ? '' : `${signed(p.error_percent)}%`), el('td', {}, el('input', { type: 'checkbox', 'aria-label': `Use ${nameOf(r)} for ${c.compound}`, checked: !out, disabled: p.zero, title: p.zero ? 'This calculation divides by the amount, so 0 cannot take part' : '', onchange: () => toggleStandard(c.compound, r) }))); }))));
  };
  return [el('div', { className: 'bar' }, el('h1', {}, 'Calibration'), choose('Curve', 'curve', [['linear', 'Line'], ['linear_zero', 'Through zero'], ['quadratic', 'Quadratic'], ['one_point', 'One point']]), C.curve !== 'one_point' && choose('Weighting', 'weight', [['none', 'No weighting'], ['1/x', '1/x'], ['1/x2', '1/x²']]), choose('Response', 'height', [[false, 'Area'], [true, 'Height']]), bracketChoice(),
    comps.length > 1 && select('Internal standard', [['', 'No internal standard'], ...comps.map((c) => [c.name, `Internal standard: ${c.name}`])], C.internal ?? '', (v) => change('Change internal standard', v || 'none', () => { C.internal = v || null; }), { className: 'auto', title: 'A compound added to every run in a known amount' })),
  kitCurveNote(), el('div', { className: 'page' }, !comps.length && noCompounds('Curves'), el('div', { className: 'cards' }, S.out.curves.map(card)))];
}
const noCompounds = (what) => el('div', { className: 'empty' }, el('p', { className: 'lead' }, `${what} appear here once a compound has a name. Open a run, select its peak and choose Name this peak. Every other run then finds the same compound at that time.`), button('Go to Review', () => go('Review'), { className: 'btn solid' }));

// Results ---------------------------------------------------------------

/** The tables of the page as they stand, one below the other. */
const shownRows = () => [...document.querySelectorAll('.page table')].flatMap((t, k) => [...(k ? [[]] : []), ...[...t.rows].map((r) => [...r.cells].flatMap((c) => [c.innerText.trim().replace(/\s+/g, ' '), ...Array(c.colSpan - 1).fill('')]))]);
function results() {
  const C = S.method.compounds, theirs = S.runs.filter((r) => r.run.signals.some((s) => s.vendor?.length)), parts = [['Amounts', 'Amounts'], S.method.related && ['Impurities', 'Impurities'], S.out.uniformity && ['Uniformity', 'Uniformity'], S.out.repeats.length && ['Repeats', 'Repeats'], theirs.length && ['Instrument', 'Against the instrument']].filter(Boolean);
  const part = parts.some(([v]) => v === S.part) ? S.part : 'Amounts', body = { Amounts: amounts, Impurities: relatedPart, Uniformity: uniformityPart, Repeats: repeats, Instrument: () => instrument(theirs) }[part]();
  return [el('div', { className: 'bar' }, el('h1', {}, 'Results'), parts.length > 1 && segments('Part', parts, part, (v) => { S.part = v; render(); }), el('div', { className: 'grow' }),
    C.length > 0 && button('Copy table', () => copyTable(part === 'Amounts' ? amountRows() : shownRows()), { title: part === 'Amounts' ? 'Every amount, with its unit' : 'What stands on this page' }), button('Export', (e) => menu(e.currentTarget, [C.length > 0 && ['Amounts as CSV', () => saveTable(amountRows(), 'amounts')], ['Every peak as CSV', () => saveTable(peakRows(), 'peaks')], ['Copy every peak', () => copyTable(peakRows())], ...takeWays()].filter(Boolean)), { 'aria-haspopup': 'menu' })),
  el('div', { className: 'page' }, body)];
}
function amounts() {
  const C = S.method.compounds; if (!C.length) return noCompounds('Amounts');
  markSoon();
  const best = C.map((_, c) => Math.max(1e-300, ...S.runs.filter((r) => r.role === 'unknown').map((r) => result(r).amounts[c]?.amount ?? 0)));
  // What bears on a compound in every sample stands in the head of its column. A row only says what is its own.
  const samples = S.runs.map((r) => against(r)).filter(Boolean), forAll = (c) => samples.length > 1 && c.compounds.length === 1 && samples.every((v) => v.causes.some((x) => x.hard === c.hard && x.f?.check === c.f?.check && x.compounds[0] === c.compounds[0] && (c.f || x.text === c.text)));
  const under = (name) => { const c = samples[0]?.causes.find((x) => x.compounds[0] === name && forAll(x)); return c && el('div', { className: `tiny wraps ${c.hard ? 'no' : 'care'}`, title: `${c.text}. ${c.detail ?? ''}` }, sentence(c.brief ?? c.text)); };
  const said = judged(), none = !S.runs.some((r) => result(r).amounts.some((a) => a.amount != null));
  return [none && el('div', { className: 'row lead' }, el('span', {}, S.runs.some((r) => r.role === 'standard') ? 'No amounts yet. Fill in under Sequence how much each standard holds.' : 'No amounts yet. They need at least one standard: a run whose amount is known. Say under Sequence which runs are standards and how much they hold.'), button('Go to Sequence', () => go('Sequence'), { className: 'btn solid' })),
    el('table', { className: 'fit' }, heads([['Sample', 'l'], ['Type', 'l'], ...C.map((c) => [[`${c.name}${unit() && ` (${unit().trim()})`}`, under(c.name)]])]),
    el('tbody', {}, S.runs.map((r) => el('tr', { className: 'pick', onclick: () => { S.tab = 'Review'; pick(r.id); } }, el('td', { className: 'l' }, nameOf(r)), el('td', { className: 'l soft' }, ROLE[r.role], said && result(r).verdict && el('div', { className: 'tiny wraps', title: 'What the standards, checks and blanks of this sequence say about it' }, verdictText(r, forAll))), result(r).amounts.map((a, c) => {
      const notes = [a.note !== 'not found' && a.note !== 'internal standard' && a.note, a.manual && 'set by hand'].filter(Boolean), off = a.amount != null && unfit(r, c);
      return el('td', { className: 'cell', onclick: (e) => { e.stopPropagation(); S.last = c; S.tab = 'Review'; pick(r.id); } }, a.peak == null ? el('span', { className: 'dim' }, 'none') : [a.amount == null ? el('span', { className: 'dim' }, a.note === 'internal standard' ? 'int. std.' : 'no amount') : off ? el('span', { className: 'no', title: `Not usable. ${against(r, a.compound).causes.map((x) => x.text).join('. ')}` }, short(a.amount)) : short(a.amount), wordMark(r, a.peak), flag(doubts(r, a.peak)), a.prepared && el('div', { className: 'tiny soft', title: a.prepared.sum }, contentText(a.prepared)), off && el('div', { className: 'no tiny' }, 'not usable'), notes.length > 0 && el('div', { className: 'care tiny' }, notes.join(', '))], r.role === 'unknown' && a.amount > 0 && el('i', { style: `width:${Math.min(100, (a.amount / best[c]) * 100)}%;background:${colourAt(c)}` }));
    }))))), ringKey(), reasons()];
}
/** Whether this compound of a sample is one that cannot be used. */
const unfit = (r, c) => { const v = result(r).verdict; return v?.state === 'not usable' || !!v?.not_usable?.includes(S.method.compounds[c].name); };
function repeats() {
  const of = (g) => S.runs.filter((r) => g.runs.includes(r.id)), max = S.method.limits.max_rsd_percent;
  return [el('p', { className: 'lead' }, 'Runs of the same sample, and standards or checks with the same amount. Give two runs one name under Sequence and they are repeats.'),
    el('table', { className: 'fit' }, heads([['Repeats of', 'l'], ['Compound', 'l'], 'Runs', 'Mean', ['Spread (RSD)', '', max == null ? 'Set a limit under Method' : `Limit: ${max}%`]]), el('tbody', {}, S.out.repeats.map((g) => { const list = of(g), c = S.method.compounds.findIndex((x) => x.name === g.compound); return el('tr', {}, el('td', { className: 'l', title: list.map(nameOf).join(', ') }, list[0].role === 'unknown' ? nameOf(list[0]) : `${ROLE[list[0].role]}${holds(list[0])}`), el('td', { className: 'l' }, el('span', { className: 'chip', style: `background:${colourAt(c)}` }), g.compound), el('td', {}, g.missing ? el('span', { className: 'care' }, `${g.count} of ${g.injections}`) : String(g.count)), el('td', {}, meanText(g)), el('td', { className: g.pass === false ? 'fail' : '' }, g.rsd_percent == null ? '' : `${fixed(g.rsd_percent, 2)}%`)); }))),
    [...new Set(S.out.repeats.flatMap((g) => g.notes))].map((n) => el('p', { className: 'note wide' }, n))];
}
const middle = (v) => { const a = [...v].sort((x, y) => x - y); return a.length ? (a[(a.length - 1) >> 1] + a[a.length >> 1]) / 2 : null; };
function instrument(list) {
  const r = list.includes(now()) ? now() : list[0], said = call('compare', { run: r.id, integration: { ...S.method.integration, peak_width_min: S.out.peak_width_min, widening: S.out.widening } });
  const off = (v, places = 2) => (v == null ? '' : Math.abs(v) < 0.0005 ? '0.000%' : `${signed(v, Math.abs(v) < 0.1 ? 3 : places)}%`), main = said.signals.flatMap((s) => s.rows).filter((x) => x.area_share_percent >= 1);
  const ours = middle(main.map((x) => x.area_difference_percent).filter((v) => v != null)), same = middle(main.map((x) => x.on_their_baseline_percent).filter((v) => v != null).map(Math.abs));
  return [list.length > 1 && el('div', { style: 'margin-bottom:12px;max-width:340px' }, select('Run to compare', list.map((x) => [x.id, nameOf(x)]), r.id, (id) => { S.at = id; S.peak = null; refit(); render(); })),
    el('p', { className: 'lead' }, 'The peaks the instrument software reported, beside the ones found here without your hand edits. ', same != null && 'Measured on their own baseline, areas should agree to the last digits. Whatever is left between the two columns is where each program puts the baseline.'),
    el('div', { className: 'tiles' }, tile('Typical difference in area', ours == null ? 'none matched' : off(ours), 'peaks above 1% of the total'), same != null && tile('On their baseline', same < 0.0005 ? 'under 0.001%' : `${fixed(same, 3)}%`, 'the same line, measured by both')),
    said.signals.map((s) => el('div', { style: 'margin-bottom:26px' }, el('h2', { className: 'part' }, s.signal), el('table', { className: 'fit' }, heads([countsIn(r) === 'min' ? 'Retention' : `Retention (${countsIn(r)})`, 'Share', 'Their area', 'Our area', 'Difference', ['On their baseline', '', 'Our measurement along the baseline their software drew'], 'Height', ['Why', 'l']]),
      el('tbody', {}, s.rows.map((x) => el('tr', {}, el('td', {}, fixed(x.retention_min, 3)), el('td', { className: 'soft' }, `${fixed(x.area_share_percent, 1)}%`), el('td', {}, size(x.their_area)), el('td', {}, x.our_area == null ? el('span', { className: 'care' }, 'not found') : size(x.our_area)), el('td', { className: Math.abs(x.area_difference_percent) > 5 ? 'care' : '' }, off(x.area_difference_percent)), el('td', {}, off(x.on_their_baseline_percent)), el('td', {}, off(x.height_difference_percent)), el('td', { className: 'l soft why', title: (x.warnings ?? []).join('\n') }, x.warnings?.[0] ?? (Math.abs(x.on_their_baseline_percent) > 1 ? 'Their software divided this peak from its neighbour another way' : ''))))))))];
}
export const tile = (what, value, note) => el('div', { className: 'tile' }, el('span', { className: 'soft' }, what), el('b', {}, value), el('small', { className: 'soft' }, note));

// Checks ----------------------------------------------------------------

const CHECKS = ['Resolution', 'Tailing', 'Plates', 'Signal to noise', 'Error %'];
export const checkText = (c) => (c.value == null ? 'not measurable' : (c.check === 'Error %' ? signed(c.value) : fixed(c.value, c.check === 'Plates' || c.check === 'Signal to noise' ? 0 : 2)));
const namesOfRuns = (ids) => { const list = [...new Set((ids ?? []).map((id) => S.runs.find((r) => r.id === id)).filter(Boolean).map(nameOf))]; return list.length > 2 ? `${list[0]} to ${list.at(-1)}` : list.join(' and '); };
/** Brackets that failed on their own fit, once the engine says which runs they serve. */
export const failedBrackets = (c) => (c.brackets ?? []).filter((b) => b.pass === false && b.fit?.r2 != null && Array.isArray(b.runs));
/** Why a curve did not pass. */
export const curveFault = (c) => {
  if (c.problem) return c.problem.startsWith(c.compound) ? c.problem : `${c.compound}: ${c.problem}`;
  const bad = failedBrackets(c), limit = plain(S.method.limits.min_r2);
  if (bad.length) return bad.map((b) => `${c.compound}: R² is ${b.fit.r2.toFixed(5)} for the bracket serving ${namesOfRuns(b.runs) || 'its samples'}, below the limit of ${limit}`).join('. ');
  const r = c.fit?.r2 ?? Math.min(...(c.brackets ?? []).map((b) => b.fit?.r2 ?? 1));
  return `${c.compound}: R² is ${r.toFixed(5)}, below the limit of ${limit}`;
};
/** What was not tested, and why, since that is not the same as passing. */
export function untestedText() {
  const by = new Map(); for (const u of S.out.untested) { const key = `${u.check}: ${u.why}`; by.set(key, (by.get(key) ?? 0) + 1); }
  return `Not tested. ${[...by].map(([k, n]) => `${k} (${n} time${n > 1 ? 's' : ''})`).join('. ')}`;
}
function checks() {
  const rows = S.runs.flatMap((r) => { const list = result(r).checks.filter((c) => r.role !== 'unknown'); return [...new Set(list.map((c) => c.compound))].map((name, k) => ({ r, name, first: !k, of: Object.fromEntries(list.filter((c) => c.compound === name).map((c) => [c.check, c])) })); });
  const curves = S.out.curves.filter((c) => c.pass === false), spread = S.out.repeats.filter((g) => g.pass === false), tested = S.out.passed + S.out.failed;
  // A cell is filled where this run stands out. A limit that most runs miss is in red letters only, and in words above.
  const failed = (x, k) => (faultIn(x.r, k, x.name)?.shared ? 'no' : 'fail');
  const table = (list) => el('table', { className: 'wide tests' }, heads([['Run', 'l'], ['Compound', 'l'], ...CHECKS.map((k) => (k === 'Signal to noise' ? ['S/N', '', k] : k))]),
    el('tbody', {}, list.map((x) => el('tr', { className: `pick${x.first ? ' first' : ''}`, onclick: () => { S.tab = 'Review'; S.last = S.method.compounds.findIndex((c) => c.name === x.name); pick(x.r.id); } }, el('td', { className: 'l' }, x.first ? nameOf(x.r) : ''), el('td', { className: 'l' }, x.name),
      x.of.Found ? el('td', { className: failed(x, 'Found'), colSpan: CHECKS.length }, 'Not found in this run') : CHECKS.map((k) => { const c = x.of[k]; return el('td', { className: c && !c.pass ? failed(x, k) : '', title: !c ? 'Not tested' : c.value == null ? 'This could not be measured, so it has not passed' : `Limit: ${c.at_least ? 'at least' : 'at most'} ${plain(c.limit)}` }, c ? checkText(c) : el('span', { className: 'dim' }, '–')); })))));
  return [el('div', { className: 'bar' }, el('h1', {}, 'System suitability'), !tested ? el('span', { className: 'soft' }, 'Nothing tested yet') : el('span', { className: S.out.failed ? 'no' : 'yes' }, S.out.failed ? `${S.out.failed} failed${S.out.failed > troubleCount() ? `, for ${troubleCount() === 1 ? 'one reason' : `${troubleCount()} reasons`}` : ''}` : S.out.not_tested ? 'What was tested passes' : 'Everything passes'), tested > 0 && el('span', { className: 'soft' }, `${S.out.passed} passed`)),
    el('div', { className: 'page' }, S.out.problems.map((x) => el('p', { className: 'note bad wide' }, `${nameOf(S.runs.find((r) => r.id === x.run))}: ${x.problem}`)), curves.map((c) => el('p', { className: 'note bad wide' }, curveFault(c))), (S.out.drift ?? []).filter((d) => d.pass === false).map((d) => el('p', { className: 'note bad wide' }, `${d.compound}: the standards drift by ${signed(d.percent, 2)}%, above the limit of ${plain(d.limit)}%`)),
      spread.map((g) => el('p', { className: 'note bad wide' }, `${g.compound} in ${[...new Set(g.runs.map((id) => nameOf(S.runs.find((r) => r.id === id))))].join(', ')}: ${g.rsd_percent == null || g.missing ? g.notes[0] : `repeats spread by ${fixed(g.rsd_percent)}%, above the limit of ${plain(S.method.limits.max_rsd_percent)}%`}`)),
      S.out.uniformity?.pass === false && el('p', { className: 'note bad wide' }, S.out.uniformity.problem ? `Content uniformity of ${S.out.uniformity.compound}: ${S.out.uniformity.problem}` : `Content uniformity of ${S.out.uniformity.compound}: the acceptance value is ${fixed(S.out.uniformity.acceptance_value, 2)}, and 15 is the most`), S.out.not_tested > 0 && el('p', { className: 'note wide' }, untestedText()),
      faults().length > 0 && el('div', { className: 'faults' }, faultCards()),
      rows.length ? el('div', {}, el('h2', { className: 'part' }, 'All standards and check samples'), table(rows)) : el('p', { className: 'lead', style: 'margin-top:14px' }, 'Standards and check samples are tested here against the limits in Method, once a compound has a name. Set the types under Sequence.'))];
}

// Method ----------------------------------------------------------------

function method() {
  const M = S.method, I = M.integration, L = M.limits, auto = (v) => (v ? `automatic, ${short(v, 3)}` : 'automatic');
  const f = (o, key, text, more) => field(text, o[key], (v) => change('Change method', `${text}: ${plain(v) || 'automatic'}`, () => { o[key] = v; }), more), off = { placeholder: 'not tested' };
  return [el('div', { className: 'bar' }, el('h1', {}, 'Method'), el('div', { className: 'grow' }), button('Load method', chooseFiles), button('Save method', saveMethod)), el('div', { className: 'page' }, el('div', { className: 'cards' }, kitTemplates(),
    el('article', { className: 'card' }, el('h2', {}, 'Finding peaks'), el('p', { className: 'soft small' }, 'Whatever is empty is measured from the runs. Leave it so unless a result looks wrong.'),
      f(I, 'peak_width_min', `Narrowest peak, width at half height (${methodIn()})`, { placeholder: auto(S.out.peak_width_min) }), f(I, 'widening', `Widening per ${methodIn() === 'min' ? 'minute' : methodIn()}`, { placeholder: S.out.widening === 0 ? 'automatic, none' : auto(S.out.widening), title: 'How much wider peaks get with time. 0 under a solvent gradient' }), f(I, 'slope', 'Slope that starts a peak', { placeholder: 'automatic' }), f(I, 'min_height', 'Smallest height', { placeholder: 'automatic' }), f(I, 'from_min', `Start integrating at (${methodIn()})`, { placeholder: 'start of run' }), f(I, 'to_min', `Stop integrating at (${methodIn()})`, { placeholder: 'end of run' }), f(M, 'void_min', methodIn() === 'min' ? 'Void time (min)' : `Void volume (${methodIn()})`, { placeholder: 'not set', title: 'For retention factors' }),
      el('div', { className: 'stack' }, el('span', { className: 'soft' }, 'Merged peaks'), segments('Merged peaks', [['auto', 'Automatic', 'Fits a curve to each peak where a cut would misplace area, and cuts elsewhere'], ['drop', 'Drop line', 'Always cuts at the lowest point between them, as most software does'], ['fit', 'Curve fit', 'Fits wherever the curves describe the trace']], I.overlap, (v, t) => change('Change method', `Merged peaks: ${t}`, () => { I.overlap = v; }))),
      el('div', { className: 'stack' }, el('span', { className: 'soft' }, 'Dips below the baseline'), segments('Dips below the baseline', [[false, 'Leave out', 'They are named, not measured'], [true, 'Count dips', 'Measures them as peaks too, with positive heights and areas. For refractive index and indirect UV']], I.dips ?? false, (v, t) => change('Change method', `Dips below the baseline: ${t}`, () => { I.dips = v; })))),
    el('article', { className: 'card' }, el('h2', {}, 'Limits for standards and checks'), el('p', { className: 'soft small' }, 'Empty means not tested.'), f(L, 'min_resolution', 'Resolution at least', off), f(L, 'min_tailing', 'Tailing at least', off), f(L, 'max_tailing', 'Tailing at most', off), f(L, 'min_plates', 'Plates at least', off), f(L, 'min_signal_to_noise', 'Signal to noise at least', off), f(L, 'min_r2', 'R² at least', off), f(L, 'max_error_percent', 'Error at most (%)', off), f(L, 'max_rsd_percent', 'Spread of repeats at most (%)', off),
      (S.out.drift || L.max_drift_percent != null) && f(L, 'max_drift_percent', 'Drift between standards at most (%)', off), S.runs.some((r) => r.role === 'blank') && f(L, 'max_blank_percent', 'Blank beside a sample at most (%)', { ...off, title: 'How much of a compound a blank may hold, as a percentage of the sample' }),
      M.calibration.internal && ['at least', 'at most'].map((word, i) => field(`Internal standard ${word} (%)`, L.internal_range_percent?.[i], (v) => change('Change method', `Internal standard ${word}: ${plain(v) || 'not tested'}`, () => { const old = L.internal_range_percent ?? [0, 1000]; L.internal_range_percent = v == null ? null : i ? [old[0], v] : [v, old[1]]; }), { ...off, title: 'Its response in a sample, as a percentage of that in the standards' }))),
    el('article', { className: 'card' }, el('h2', {}, 'Compounds'), field('Unit of amount', M.calibration.unit, (v) => change('Change unit', v || 'none', () => { M.calibration.unit = v; }), { text: true, placeholder: 'mg/L' }),
      M.compounds.length > 0 && el('table', { className: 'grid', style: 'margin-top:8px' }, heads([['Name', 'l'], ...(methodIn() === 'min' ? ['Retention', 'Window ±'] : [`Retention (${methodIn()})`, `Window ± (${methodIn()})`]), '']), el('tbody', {}, M.compounds.map((c, i) => el('tr', {}, ['name', 'retention_min', 'window_min'].map((k) => el('td', { className: k === 'name' ? 'l' : '' }, el('input', { value: k === 'name' ? c[k] : plain(c[k]), 'aria-label': `${{ name: 'Name', retention_min: 'Retention', window_min: 'Window' }[k]} of ${c.name}`, autocomplete: 'off', onchange: (e) => { const t = e.target.value.trim(); if (k === 'name') { if (t) renameCompound(i, t); else render(); return; } const v = readNumber(t); if (!(v > 0)) { toast('That needs a number above 0'); render(); return; } change('Change compound', `${c.name}, ${k === 'window_min' ? 'window' : 'retention'}: ${v} ${methodIn()}`, () => { S.method.compounds[i][k] = v; }); } }))), el('td', {}, button('Remove', () => removeCompound(i), { className: 'btn quiet', 'aria-label': `Remove ${c.name}` })))))),
      el('p', { className: 'soft small', style: 'margin:8px 0' }, 'To add one, select its peak in Review and choose Name this peak.'),
      M.compounds.length > 1 && el('div', { className: 'stack' }, el('span', { className: 'soft' }, 'When a run comes early or late'), segments('When a run comes early or late', [[false, 'Windows follow', 'When several compounds agree that a run moved, their time windows move along, and the run says so'], [true, 'Windows stay', 'Always looks where the method says']], M.fixed_windows, (v, t) => change('Change method', `When a run comes early or late: ${t}`, () => { M.fixed_windows = v; })))), testCards()))];
}

// Audit trail -----------------------------------------------------------

function audit() {
  const v = call('verify', { trail: S.trail }), earlier = troubles().length > 0;
  return [el('div', { className: 'bar' }, el('h1', {}, 'Audit trail'), el('span', { className: v.intact && !earlier ? 'yes' : 'no' }, !v.intact ? `Altered at entry ${v.first_problem + 1}` : earlier ? 'Opened with a problem' : 'Unbroken'), el('div', { className: 'grow' }), el('label', { className: 'soft', htmlFor: 'who' }, 'Your name'), el('input', { id: 'who', value: S.who, style: 'width:150px', onchange: (e) => { S.who = e.target.value.trim() || 'Analyst'; localStorage.setItem('isocratic-who', S.who); log('Change name', S.who); render(); } })),
    el('div', { className: 'page' }, el('p', { className: 'lead' }, 'Each entry is sealed together with the one before it, and each save also seals the method, amounts and hand edits. Change any of them outside Isocratic and it shows. This is a check on the file. It is not an electronic signature, and Isocratic is not validated for regulated work.'),
      el('table', { className: 'wide' }, heads(['', 'When', 'Who', 'Action', 'Detail', 'Seal'].map((t) => [t, 'l'])), el('tbody', {}, S.trail.map((t, i) => el('tr', {}, [String(i + 1), new Date(t.entry.when).toLocaleString(), t.entry.who, t.entry.action, t.entry.detail, el('code', {}, t.hash.slice(0, 12))].map((x, k) => el('td', { className: k === 4 ? 'l long' : 'l' }, x)))).reverse())))];
}

// Start page ------------------------------------------------------------

function welcome() {
  return el('main', { className: 'start' }, el('div', {}, el('canvas', { id: 'art', 'aria-hidden': 'true' }), el('h1', {}, 'Your chromatograms, without the vendor’s software'), el('p', {}, 'Open runs from different instruments, integrate them, build calibration curves and get amounts you can trace back to the raw file.'),
    el('div', { className: 'row' }, button('Open files', chooseFiles, { className: 'btn solid' }), button('Open folder', () => chooseFiles(null, true)), button('Try the demo', openDemo), button('Show me around', startTour, { className: 'btn quiet', title: 'A quick tour of the main parts, using the demo data' }), button('Compare two runs', pairMenu, { 'aria-haspopup': 'menu', title: 'Example pairs: a peptide, an antibody, a seized drug, an oligonucleotide, an e-liquid' }), button('See thirty runs together', openThirty, { title: 'Example injections of one product, with four planted faults' }), button('Plan a gradient', openPlanDemo, { title: 'Three example runs of one mixture, and what other gradients would do' })),
    kitCards(),
    el('p', { className: 'tiny' }, 'Reads Agilent ChemStation (.D folders, .ch, .uv) and OpenLab (.dx, .rslt, .sirslt), Shimadzu LabSolutions (.lcd, .gcd), Waters MassLynx (.raw folders), Chromeleon (.cmbx), Cytiva UNICORN (.zip), DataApex Clarity (.prm), AIA/ANDI (.cdf) from any vendor, the chromatograms in .mzML, Excel (.xlsx), and text exports from UNICORN, LabSolutions, Chromeleon, Empower, EZChrom (.asc) or a spreadsheet. Your files stay on this computer.')));
}

// Everything on the screen ----------------------------------------------

let shown = null;
export function render() {
  const page = shownPages().find((p) => p.name === S.tab) ?? PAGES[0], some = S.runs.length > 0;
  fields = 0;
  morph($('#app'), el('div', { id: 'app', className: some ? `${page.runs ? '' : 'no-runs'}${page.side ? '' : ' no-side'}`.trim() : 'empty' }, top(), ...(some ? [page.runs && sideList(), el('main', { className: 'main', 'data-page': S.tab }, page.body()), page.side?.()] : [welcome()]), footer()));
  bindChart($('#chart'));
  const row = $('.table tr[aria-selected="true"]'), box = $('.table');
  if (row) {
    // The chosen peak is brought into view, and no row is left half behind the headings.
    const head = $('.table thead').offsetHeight, tops = [...row.parentElement.rows].map((r) => r.offsetTop - head), end = box.scrollHeight - box.clientHeight, low = row.offsetTop + row.offsetHeight - box.clientHeight;
    if (row.offsetTop - head < box.scrollTop) box.scrollTop = row.offsetTop - head;
    else if (low > box.scrollTop) box.scrollTop = tops.find((t) => t >= low + row.offsetHeight && t <= end) ?? tops.find((t) => t >= low) ?? low;
  }
  if (some && page.side) { const p = result().peaks[S.peak], a = result().amounts[compoundAt(result(), S.peak)]; say(p ? `${a?.compound ?? `Peak ${S.peak + 1}`}, ${a?.amount != null ? `${short(a.amount)}${unit()}, ` : ''}${fixed(p.retention_min, 2)} ${now().signal.axis ?? 'minutes'}${doubts(now(), S.peak).length ? ', with a warning' : ''}` : ''); }
  $('.tabs [aria-current]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  markTabs();
  if (S.at !== shown) { shown = S.at; $('.run[aria-current="true"]')?.scrollIntoView({ block: 'nearest' }); }
  paint(); agentCheck();
}
/** Fades whichever end of the tab row can be scrolled to. */
function markTabs() {
  const t = $('.tabs'); if (!t) return;
  if (!t.marked) { t.marked = true; t.addEventListener('scroll', markTabs, { passive: true }); }
  t.classList.toggle('more-left', t.scrollLeft > 1);
  t.classList.toggle('more-right', t.scrollWidth - t.scrollLeft - t.clientWidth > 1);
}

function chooseFiles(_, folder) { const i = el('input', { type: 'file', multiple: true, onchange: () => openFiles([...i.files]) }); if (folder) i.webkitdirectory = true; i.click(); }
function theme() { const d = document.documentElement, dark = d.dataset.theme !== 'dark'; d.dataset.theme = dark ? 'dark' : 'light'; localStorage.setItem('isocratic-theme', d.dataset.theme); render(); }
function palette() {
  if ($('.veil')) return;
  const list = [['Open files', chooseFiles], ['Open a folder', () => chooseFiles(null, true)], ['Open the demo', openDemo], ['Show me around: a quick tour (help)', startTour], ['Open thirty example runs to compare', openThirty], ['Open example scouting runs to plan a gradient', openPlanDemo], ...pairNames().map((d) => [`Open two example runs: ${d.name}`, () => openPair(d.name)]), ...LINKS.map(([text, url, words]) => [text, () => openAddress(url), '', words]), ['Save project', () => saveProject(), '⌘S'], native && ['Save project as', () => saveProject(true), '⇧⌘S'], ['Print report', () => report(), '⌘P'], S.runs.length > 0 && ['Ask a question', openAsk],
    ['Draw a baseline', () => use('Draw'), 'I'], ['Split a peak', () => use('Split'), 'S'], ['Remove selected peak', removePeak, 'Delete'], ['Show the whole run', () => { home(); render(); }, 'F'], ['Zoom to the selected peak', zoomPeak, 'Z'], ['Undo', undo, '⌘Z'], ['Redo', redo, '⇧⌘Z'],
    ['Copy picture of the chart', copyPng], ['Save figure as PNG', savePng], ['Save figure as SVG', saveSvg], ['Make a figure for a journal', figure], ['Copy amounts for a spreadsheet', () => copyTable(amountRows())], ['Export amounts as CSV', () => saveTable(amountRows(), 'amounts')], ['Export every peak as CSV', () => saveTable(peakRows(), 'peaks')], ['Export an Excel workbook', () => takeAway('xlsx')], ['Export one tidy table as CSV', () => takeAway('csv')], ['Export this run as AIA', () => takeAway('aia')], ['Save method', saveMethod], ['Remove this run', () => removeRuns([now()])], ['Switch light or dark', theme],
    ...shownPages().map((p) => [`Go to ${p.name}`, () => go(p.name)]), ...S.runs.map((r, i) => [`Open run ${i + 1}: ${nameOf(r)}`, () => { S.tab = 'Review'; pick(r.id); }])].filter(Boolean);
  let on = 0, shown = list; const box = el('ul', { role: 'listbox', id: 'commands' });
  const run = (f) => { close(); f(); };
  const draw = () => { box.replaceChildren(...shown.map(([t, f, k], i) => el('li', { role: 'option', id: `command-${i}`, 'aria-selected': String(i === on), onclick: () => run(f) }, t, k && el('kbd', {}, k)))); input.setAttribute('aria-activedescendant', `command-${on}`); box.children[on]?.scrollIntoView({ block: 'nearest' }); };
  const input = el('input', { placeholder: 'Type a command or a run name', 'aria-label': 'Find a command', role: 'combobox', 'aria-expanded': 'true', 'aria-controls': 'commands', oninput: () => { const q = input.value.toLowerCase().split(/\s+/); shown = list.filter(([t, , , words]) => q.every((w) => `${t} ${words ?? ''}`.toLowerCase().includes(w))); on = 0; draw(); }, onkeydown: (e) => { const d = { ArrowDown: 1, ArrowUp: -1 }[e.key]; if (d) on = Math.max(0, Math.min(shown.length - 1, on + d)); else if (e.key === 'Enter') { e.preventDefault(); if (shown[on]) run(shown[on][1]); return; } else return; e.preventDefault(); draw(); } });
  const close = overlay(el('div', { className: 'box', role: 'dialog', 'aria-label': 'Commands' }, input, box)); draw();
}
function zoomPeak() { const p = result()?.peaks[S.peak]; if (p && S.mode === 'One') { zoomTo(p); render(); } }

addEventListener('keydown', (e) => {
  const mod = e.metaKey || e.ctrlKey, key = e.key.toLowerCase(), here = document.activeElement, typing = /INPUT|SELECT|TEXTAREA/.test(here?.tagName) && here.type !== 'checkbox';
  if ($('.veil')) return;
  if (mod && key === 'o') { e.preventDefault(); chooseFiles(); return; }
  if (mod && key === 'z' && !typing && (S.runs.length || S.past.length)) { e.preventDefault(); (e.shiftKey ? redo : undo)(); return; }
  if (mod && key === 'k') { e.preventDefault(); here?.blur?.(); palette(); return; }
  if (!S.runs.length) return;
  if (mod && 'ps'.includes(key)) { e.preventDefault(); here?.blur?.(); if (key === 'p') report(); else saveProject(e.shiftKey); return; }
  if (typing || mod || e.altKey || S.tab !== 'Review') return;
  const n = result()?.peaks.length ?? 0, row = here?.closest?.('.table'), along = (d) => () => { if (n) pickPeak(((S.peak ?? (d > 0 ? -1 : n)) + d + n) % n); if (row) $('.table tr[aria-selected="true"]')?.focus(); };
  const act = { ArrowUp: row ? along(-1) : () => stepRun(-1), ArrowDown: row ? along(1) : () => stepRun(1), ArrowLeft: along(-1), ArrowRight: along(1), i: () => use('Draw'), s: () => use('Split'), f: () => { home(); render(); }, z: zoomPeak, Delete: removePeak, Backspace: removePeak, Escape: () => { if (S.tool || S.draft) { S.tool = null; S.draft = null; } else S.peak = null; render(); } }[e.key];
  if (act) { e.preventDefault(); act(); }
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
  const take = async () => { for (const [place, text] of await native.core.invoke('waiting_projects')) if (await settled()) openProject(JSON.parse(text), place.name, place); };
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

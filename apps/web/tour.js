// A quick tour: each stop opens its tab, rings the real element and shows a small card beside it.
import { $, el, say } from './view.js';
import { S, openDemo } from './work.js';
import { go } from './app.js';

const TOUR_STOPS = [
  { title: 'The chart', tab: 'Review', find: () => $('#chart'),
    text: 'Drag across the chart to zoom in on a stretch, and drag the round handle at a peak’s edge to change where that peak starts or ends.' },
  { title: 'Peak table', tab: 'Review', find: () => $('.table'),
    text: 'Every peak has a row here with its retention time, amount, area and quality, and clicking a row selects that peak.' },
  { title: 'Amount and verdict', tab: 'Review', find: () => $('.info > section:first-child'),
    text: 'The amount for the selected peak and the verdict on the run sit here, with the reason below and a link to the check that failed.' },
  { title: 'Calibration', tab: 'Calibration', find: () => $('.main .cards .card canvas') ?? $('.main .cards .card'),
    text: 'Each compound has its calibration curve and standards here, and clicking a standard leaves it out or brings it back.' },
  { title: 'Method', tab: 'Method', find: () => $('.main .cards .card'),
    text: 'Method holds how peaks are found, the limits that standards and checks must meet, and the compounds Isocratic looks for.' },
  { title: 'Compare and Together', tab: 'Compare', find: () => $('#two'),
    text: 'Compare sets two runs against each other, peak by peak, and Together lays many runs out side by side.' },
  { title: 'Report, Excel and commands', tab: 'Results', find: () => $('.top .btn.solid'),
    text: 'Print the Report here, export an Excel workbook from Export on Results, and press Ctrl or Cmd K for the command list.' },
];

let tourRun = null;

const tourVisible = (node) => !!node && node.isConnected && node.getClientRects().length > 0 && getComputedStyle(node).visibility !== 'hidden';

/** The stops whose elements are on screen right now. A stop with nothing to point at is left out. */
function tourAvailable() {
  const was = S.tab, list = [];
  for (const stop of TOUR_STOPS) { go(stop.tab); if (tourVisible(stop.find())) list.push(stop); }
  go(was);
  return list;
}

function tourSetRing(run, rect) {
  const pad = 6, ring = run.ring;
  const left = Math.max(2, rect.left - pad), top = Math.max(2, rect.top - pad);
  const right = Math.min(innerWidth - 2, rect.right + pad), bottom = Math.min(innerHeight - 2, rect.bottom + pad);
  ring.style.left = `${left}px`;
  ring.style.top = `${top}px`;
  ring.style.width = `${Math.max(0, right - left)}px`;
  ring.style.height = `${Math.max(0, bottom - top)}px`;
}

function tourPlaceCard(run, rect) {
  const card = run.card, gap = 14, margin = 10, pad = 6;
  const vw = innerWidth, vh = innerHeight, w = card.offsetWidth, h = card.offsetHeight;
  const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
  const box = { l: rect.left - pad, t: rect.top - pad, r: rect.right + pad, b: rect.bottom + pad };
  const fits = (x, y) => x >= margin && y >= margin && x + w <= vw - margin && y + h <= vh - margin;
  const clears = (x, y) => x + w <= box.l || x >= box.r || y + h <= box.t || y >= box.b;
  const maxX = Math.max(margin, vw - margin - w), maxY = Math.max(margin, vh - margin - h);
  const raw = [
    [rect.right + gap, rect.top], [rect.right + gap, rect.bottom - h],
    [rect.left - gap - w, rect.top], [rect.left - gap - w, rect.bottom - h],
    [rect.left, rect.bottom + gap], [rect.right - w, rect.bottom + gap],
    [rect.left, rect.top - gap - h], [rect.right - w, rect.top - gap - h],
  ];
  let pick = null;
  for (const [x, y] of raw) {
    const at = [clamp(x, margin, maxX), clamp(y, margin, maxY)];
    if (fits(at[0], at[1]) && clears(at[0], at[1])) { pick = at; break; }
  }
  if (!pick) {
    // Nothing fits beside it, so put it below or above wherever there is room, still clear of the element.
    for (const [x, y] of raw) {
      const at = [clamp(x, margin, maxX), clamp(y, margin, maxY)];
      if (clears(at[0], at[1])) { pick = at; break; }
    }
  }
  if (!pick) pick = [clamp(rect.left, margin, maxX), clamp(rect.bottom + gap, margin, maxY)];
  card.style.left = `${pick[0]}px`;
  card.style.top = `${pick[1]}px`;
  card.style.right = '';
  card.style.bottom = '';
}

function tourLayout(run) {
  if (!run || !run.layer.isConnected) return;
  const stop = run.stops[run.i], target = stop?.find();
  if (!tourVisible(target)) return;
  let rect = target.getBoundingClientRect();
  const mobile = innerWidth <= 560;
  if (mobile) {
    // At phone width the card sits at the bottom, so scroll the element up until the card leaves it alone.
    run.card.style.left = ''; run.card.style.top = ''; run.card.style.right = ''; run.card.style.bottom = '';
    if (!run.nudging) {
      const cardTop = run.card.getBoundingClientRect().top;
      if (rect.bottom > cardTop - 10) {
        run.nudging = true;
        window.scrollBy(0, rect.bottom - (cardTop - 10));
        run.nudging = false;
        rect = target.getBoundingClientRect();
      }
    }
  } else {
    tourPlaceCard(run, rect);
  }
  tourSetRing(run, rect);
}

function tourShow(run, i) {
  const stop = run.stops[i], total = run.stops.length;
  run.i = i;
  run.count.textContent = `${i + 1} of ${total}`;
  run.heading.textContent = stop.title;
  run.text.textContent = stop.text;
  run.card.setAttribute('aria-label', `Tour, ${i + 1} of ${total}: ${stop.title}`);
  run.prev.disabled = i === 0;
  const target = stop.find();
  target.scrollIntoView({ block: 'center', inline: 'nearest' });
  tourLayout(run);
  run.card.focus({ preventScroll: true });
  say(`Tour, ${i + 1} of ${total}: ${stop.title}. ${stop.text}`);
}

function tourStep(dir) {
  const run = tourRun;
  if (!run) return;
  let i = run.i + dir;
  while (i >= 0 && i < run.stops.length) {
    const stop = run.stops[i];
    go(stop.tab);
    const target = stop.find();
    if (tourVisible(target)) { tourShow(run, i); return; }
    // That part is not on this page any more, so leave the stop out and keep going the same way.
    run.stops.splice(i, 1);
    if (!run.stops.length) { closeTour(); return; }
    if (dir > 0) i = Math.min(i, run.stops.length - 1);
    else i = Math.max(0, i - 1);
  }
  if (dir > 0) closeTour();
}

function tourTab(shift) {
  const stops = [...tourRun.card.querySelectorAll('button:not(:disabled)')];
  if (!stops.length) return;
  const at = stops.indexOf(document.activeElement);
  if (at < 0) { stops[shift ? stops.length - 1 : 0].focus(); return; }
  stops[(at + (shift ? -1 : 1) + stops.length) % stops.length].focus();
}

function tourKey(e) {
  if (!tourRun) return;
  const k = e.key;
  if (k === 'Escape') { e.preventDefault(); e.stopPropagation(); closeTour(); return; }
  if (k === 'ArrowRight' || k === 'ArrowDown') { e.preventDefault(); e.stopPropagation(); tourStep(1); return; }
  if (k === 'ArrowLeft' || k === 'ArrowUp') { e.preventDefault(); e.stopPropagation(); tourStep(-1); return; }
  if (k === 'Enter') {
    if (e.target?.closest?.('button')) { e.stopPropagation(); return; }
    e.preventDefault(); e.stopPropagation(); tourStep(1); return;
  }
  if (k === 'Tab') { e.preventDefault(); e.stopPropagation(); tourTab(e.shiftKey); return; }
  e.stopPropagation();
}

function tourReflow() { if (tourRun) tourLayout(tourRun); }
function tourOutside(e) { if (tourRun && !tourRun.card.contains(e.target)) closeTour(); }

/** Ends the tour and puts focus back where it was. */
export function closeTour() {
  const run = tourRun;
  if (!run) return;
  tourRun = null;
  removeEventListener('keydown', tourKey, true);
  removeEventListener('resize', tourReflow);
  removeEventListener('scroll', tourReflow, true);
  removeEventListener('pointerdown', tourOutside, true);
  run.layer.remove(); document.body.classList.remove('touring');
  const opener = run.opener, usable = opener && opener.isConnected && opener !== document.body && opener.matches?.('button, a, input, select, textarea, [tabindex]');
  if (usable) opener.focus({ preventScroll: true });
  else document.querySelector('.tabs [aria-current]')?.focus({ preventScroll: true });
}

/** Starts the tour on whatever is open. */
export function openTour() {
  if (tourRun) return;
  const opener = document.activeElement;
  const stops = tourAvailable();
  if (!stops.length) return;
  const count = el('span', { className: 'tour-count' });
  const heading = el('h2', { id: 'tour-title' });
  const text = el('p', { id: 'tour-text' });
  const skip = el('button', { type: 'button', className: 'tour-skip', onclick: () => closeTour() }, 'Skip');
  const prev = el('button', { type: 'button', className: 'btn tour-back', onclick: () => tourStep(-1) }, 'Back');
  const next = el('button', { type: 'button', className: 'btn solid tour-next', onclick: () => tourStep(1) }, 'Next');
  const card = el('div', { className: 'tour-card', role: 'dialog', 'aria-modal': 'true', 'aria-labelledby': 'tour-title', 'aria-describedby': 'tour-text', tabindex: '-1' },
    el('div', { className: 'tour-top' }, count, skip), heading, text, el('div', { className: 'tour-row' }, prev, next));
  const ring = el('div', { className: 'tour-ring', 'aria-hidden': 'true' });
  const layer = el('div', { className: 'tour-layer' }, ring, card);
  const run = { stops, i: 0, opener, card, ring, layer, count, heading, text, prev, next };
  tourRun = run;
  document.body.classList.add('touring'); document.body.append(layer);
  addEventListener('keydown', tourKey, true);
  addEventListener('resize', tourReflow);
  addEventListener('scroll', tourReflow, true);
  addEventListener('pointerdown', tourOutside, true);
  tourShow(run, 0);
}

/** Opens the demo first, then starts the tour on it. */
export async function startTour() {
  await openDemo();
  if (S.runs.length) openTour();
}

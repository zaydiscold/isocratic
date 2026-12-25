// The browser locates and measures targets, scrolls, moves focus and listens for keys.
import { $, grow, say } from './view.js';
import { askRuns } from './acts.js';
import { S, openDemo } from './work.js';
import { go } from './app.js';

let tourRun = null;
const tourVisible = (node) => !!node && node.isConnected && node.getClientRects().length > 0 && getComputedStyle(node).visibility !== 'hidden';
const tourFind = ([, selector, fallback]) => $(selector) ?? (fallback && $(fallback));

function tourLayout(run) {
  if (!run?.layer.isConnected) return;
  const target = tourFind(run.stops[run.i]);
  if (!tourVisible(target)) return;
  const { card, ring } = run;
  const measure = () => {
    const { left, top, right, bottom } = target.getBoundingClientRect();
    return askRuns('tourLayout', innerWidth, innerHeight, card.offsetWidth, card.offsetHeight, left, top, right, bottom, card.getBoundingClientRect().top);
  };
  let [frame, x, y, scroll] = measure();
  Object.assign(card.style, { left: x, top: y, right: '', bottom: '' });
  if (!x && !run.nudging) {
    // Reset desktop positioning before measuring the bottom sheet.
    [frame, , , scroll] = measure();
    if (scroll) {
      run.nudging = true;
      window.scrollBy(0, scroll);
      run.nudging = false;
      [frame] = measure();
    }
  }
  [ring.style.left, ring.style.top, ring.style.width, ring.style.height] = frame;
}

function tourShow(run, i) {
  const stop = run.stops[i], [, , , title, text] = stop;
  const [count, label, announcement, disabled] = askRuns('tourShow', i, run.stops.length, title, text);
  run.i = i;
  run.count.textContent = count;
  run.heading.textContent = title;
  run.text.textContent = text;
  run.card.setAttribute('aria-label', label);
  run.prev.disabled = disabled;
  tourFind(stop).scrollIntoView({ block: 'center', inline: 'nearest' });
  tourLayout(run);
  run.card.focus({ preventScroll: true });
  say(announcement);
}

function tourStep(dir) {
  const run = tourRun;
  if (!run) return;
  let i = askRuns('tourNext', run.i, dir, run.stops.length, false);
  while (typeof i === 'number') {
    const stop = run.stops[i];
    go(stop[0]);
    if (tourVisible(tourFind(stop))) return tourShow(run, i);
    run.stops.splice(i, 1);
    i = askRuns('tourNext', i, dir, run.stops.length, true);
  }
  if (i === 'close') closeTour();
}

function tourKey(e) {
  if (!tourRun) return;
  const act = askRuns('tourKey', e.key, !!e.target?.closest?.('button'));
  e.stopPropagation();
  if (act == null) return;
  e.preventDefault();
  if (act === 'close') closeTour();
  else if (act === 'focus') {
    const buttons = [...tourRun.card.querySelectorAll('button:not(:disabled)')];
    buttons[askRuns('tourFocus', buttons.indexOf(document.activeElement), buttons.length, e.shiftKey)]?.focus();
  } else tourStep(act);
}

function tourReflow() { if (tourRun) tourLayout(tourRun); }
function tourOutside(e) { if (tourRun && !tourRun.card.contains(e.target)) closeTour(); }

function tourDetach() {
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

function tourAttach() {
  if (tourRun) return;
  const opener = document.activeElement, was = S.tab;
  const stops = askRuns('tourStops').filter((stop) => { go(stop[0]); return tourVisible(tourFind(stop)); });
  go(was);
  if (!stops.length) return;
  const layer = grow(askRuns('tourLayer'), { close: closeTour, step: tourStep });
  const part = (selector) => layer.querySelector(selector);
  const run = { stops, i: 0, opener, layer, card: part('.tour-card'), ring: part('.tour-ring'), count: part('.tour-count'), heading: part('#tour-title'), text: part('#tour-text'), prev: part('.tour-back') };
  tourRun = run;
  document.body.classList.add('touring'); document.body.append(layer);
  addEventListener('keydown', tourKey, true);
  addEventListener('resize', tourReflow);
  addEventListener('scroll', tourReflow, true);
  addEventListener('pointerdown', tourOutside, true);
  tourShow(run, 0);
}

export const closeTour = () => tourDetach();
export const openTour = () => withTools(tourAttach);
export const startTour = async () => { await openDemo(); return withTools(() => { if (askRuns('tourStart')) tourAttach(); }); };

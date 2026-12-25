// A small surprise: on the empty first page of the website, holding the right arrow key plays the picture.
// Only the website has it, and it is fetched when somebody holds the key. With a run open the key steps through its peaks.
import { $, all, el } from './view.js';
import { S } from './work.js';
import { score, sketch } from './start.js';

let armed = false, spent = false, since = 0, dance = null;
const busy = () => S.runs.length > 0 || !$('#art') || document.querySelector('.veil, [role="menu"], .touring') || document.activeElement !== document.body;
const fetchDance = (from) => new Promise((ok, no) => {
  addEventListener('dance-ready', (e) => ok(e.detail), { once: true });
  fetch(from).then((a) => (a.ok ? a.text() : no(new Error('Not there')))).then((text) => { const code = el('script', { type: 'module' }); code.textContent = text; document.head.append(code); }).catch(no);
});

addEventListener('keydown', (e) => {
  const from = $('meta[name="dance"]')?.content; if (!from) return;
  if (e.key !== 'ArrowRight') { armed = false; return; }
  if (!e.repeat) { spent = false; armed = !(e.metaKey || e.ctrlKey || e.altKey || e.shiftKey || busy()); since = performance.now(); return; }
  if (spent) { e.preventDefault(); return; }
  if (!armed || busy()) return;
  e.preventDefault(); const mine = since; dance ??= fetchDance(from);
  if (performance.now() - since > 380) dance.then((play) => {
    if (!armed || mine !== since || busy()) return;
    const art = $('#art'); armed = false; spent = true;
    play({ ...score(art), canvas: art, stage: $('.start'), still: () => !S.runs.length, crowd: () => all('.start h1, .start p, .start .btn') }, () => sketch(art));
  }).catch(() => { dance = null; });
}, true);
for (const e of ['keyup', 'blur']) addEventListener(e, () => { armed = false; }, true);

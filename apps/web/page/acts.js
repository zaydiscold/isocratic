// Does what Blood decides. An element that Blood built names a deed; when it is used, Blood is asked
// the deed with what was typed or chosen and answers a list of acts (apps/page/deeds.blood). Nothing
// in here knows what a deed is about.
import { blood, bloodSees } from './blood.js';
import { isLastAnswer } from './engine.js';
import { $, ask, el, grow, overlay, toast } from './view.js';
import { S, change, log, nameOf, saveText } from './work.js';
import { appUses, go, pick, pickPeak, render } from './app.js';
import { spectraUses } from './spectra.js';
import { twoUses } from './two.js';
import { togetherUses } from './together.js';
import { figureUses } from './figure.js';

// What the page keeps of a run besides its file, as Blood sees it.
const SHOWN = ['role', 'amount', 'amounts', 'dilution', 'prep', 'sample', 'skip', 'repeat_group', 'block', 'blank', 'trace', 'floor'];
let looked;
/**
 * Asks about the page as it stands. Blood sees every new state once: the method, the runs with what the page keeps
 * of them, and what is on screen. The engine's answer to the runs it has kept itself, unless it was started anew.
 */
export function askRuns(name, ...args) { showBlood(); return blood(name, ...args); }
/** Lets Blood see the page as it stands. */
export function showBlood() {
  // Every new state with runs has a new answer of the engine. Without runs there is none, and the count of states tells them apart.
  bloodSees(S.out ?? S.turn, () => { const shown = { runs: S.runs.map((r) => ({ id: r.id, name: nameOf(r), ...Object.fromEntries(SHOWN.map((k) => [k, r[k] ?? null])) })), compounds: S.method?.compounds.length ?? 0, method: S.method }; if (!(isLastAnswer('process', S.out) && blood('see', shown))) blood('see', shown, S.out); looked = null; });
  const view = JSON.stringify([S.tab, S.at, S.peak, S.last, S.mode, S.part]);
  if (view !== looked) { blood('look', { tab: S.tab, at: S.at, peak: S.peak, last: S.last, mode: S.mode, part: S.part, name: S.name, version: S.version, who: S.who }); looked = view; }
}

// A patch is the way down from the page's state to one place, and what stands there after. Without a value the place is taken away.
export const patchState = ([way, ...value]) => { let o = S; for (const k of way.slice(0, -1)) o = o[k]; if (value.length) o[way.at(-1)] = value[0]; else delete o[way.at(-1)]; };
const ACTS = {
  plan: (...args) => planAct(...args),
  change: (action, detail, patches, more) => change(action, detail, () => patches.forEach(patchState), more),
  set: (patches) => { patches.forEach(patchState); render(); },
  toast: (text) => toast(text),
  // What is on screen: a page, a run, a peak.
  go: (tab) => go(tab), pick: (id) => pick(id), pickPeak: (k) => pickPeak(k),
  // A line for the audit trail without a change of the method or the runs.
  log: (action, detail) => { log(action, detail); render(); },
  // What only a browser can do: the clipboard, a file to keep, a question in a box, a box over the page.
  copy: (text, said) => copyWords(text, said),
  save: (name, body, type) => saveText(name, body, type),
  ask: async (title, value, deed) => { const typed = await ask(title, value ?? ''); if (typed != null) bloodDoes(deed, { target: { value: typed } }); },
  box: (tree) => { shutBox?.(); shutBox = overlay(grow(tree)); },
  // A use of the spectra or of runs compared, which Blood answers together with what is looked at.
  spectra: (what, ...more) => spectraUses(what, ...more), two: (what, ...more) => twoUses(what, ...more), together: (what, ...more) => togetherUses(what, ...more),
  // The box of a figure for a journal: shown anew, closed, or a file made of it.
  figure: (what, ...more) => figureUses(what, ...more),
  // What the pages behind a tab leave to the page itself.
  app: (what, ...more) => appUses(what, ...more),
  shut: () => { shutBox?.(); shutBox = null; },
};
let shutBox = null;
/** What using an element does: Blood hears the deed and what the element holds, and its acts are done in order. A deed that is refused changes nothing and says why. */
export function bloodDoes([name, ...args], e) {
  const box = e?.target, given = box?.type === 'checkbox' ? box.checked : box?.value ?? null;
  let acts;
  try { acts = askRuns('deed', name, args, given); } catch (err) { toast(err.message); render(); return; }
  for (const [act, ...more] of acts) if (ACTS[act](...more) === false) break; // a change that was refused
}

/** Puts words on the clipboard and says so. Where the browser keeps the clipboard to itself, a box that is selected and copied does it. */
export async function copyWords(text, said) {
  try { await navigator.clipboard.writeText(text); } catch {
    const box = el('textarea', { value: text }), back = document.activeElement; ($('.veil') ?? document.body).append(box); box.select(); document.execCommand('copy'); box.remove(); back?.focus();
  }
  toast(said);
}

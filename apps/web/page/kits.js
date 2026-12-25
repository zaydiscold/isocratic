import { askRuns } from './acts.js';
import { choose, grow, toast } from './view.js';
import { change, openDemo } from './work.js';
import { openPair } from './two.js';
import { openPlanDemo } from './plan.js';
import { go, render } from './app.js';

const KIT = { note: null };

// The welcome screen stands before either wasm file arrives. This is a snapshot of kits_cards.
const KIT_WELCOME = ["section",{"className":"kits","aria-label":"What do you work on?"},["h2",{},"What do you work on?"],["div",{"className":"kit-grid"},["button",{"type":"button","className":"kit-card","title":"Example: Nicotine liquid, label and content","onclick":["pair","Nicotine liquid, label and content"]},["b",{},"Drug assay and impurities"],["span",{"className":"soft"},"Nicotine liquid, label and content"],["small",{},"Start with the nicotine peak, then look for ethyl vanillin that only the online bottle has."]],["button",{"type":"button","className":"kit-card","title":"Example: Peptide, heat stress","onclick":["pair","Peptide, heat stress"]},["b",{},"Peptides and oligos"],["span",{"className":"soft"},"Peptide, heat stress"],["small",{},"Look first at the oxidised and deamidated peaks beside the main peptide after heat stress."]],["button",{"type":"button","className":"kit-card","title":"Example: Size exclusion, freeze and thaw","onclick":["pair","Antibody, freeze and thaw"]},["b",{},"Proteins"],["span",{"className":"soft"},"Size exclusion, freeze and thaw"],["small",{},"Compare the aggregate and dimer peaks before and after five freeze-thaw cycles."]],["button",{"type":"button","className":"kit-card","title":"Example: Seized methamphetamine, two bags","onclick":["pair","Seized methamphetamine, two bags"]},["b",{},"GC and forensics"],["span",{"className":"soft"},"Seized methamphetamine, two bags"],["small",{},"Look at impurities B and C, and the caffeine that appears in only one of the two bags."]],["button",{"type":"button","className":"kit-card","title":"The built-in sequence of example coffee and tea runs","onclick":["demo","Results"]},["b",{},"Food, water and environment"],["span",{"className":"soft"},"Coffee and tea"],["small",{},"Look at the caffeine amount in filter coffee, then the theobromine in cocoa."]],["button",{"type":"button","className":"kit-card","title":"Example: Scouting runs and the next gradient","onclick":["plan"]},["b",{},"Teaching lab"],["span",{"className":"soft"},"Scouting runs and the next gradient"],["small",{},"Look at the suggested next gradient and how it parts the peaks that overlap now."]]]];
export const kitCards = () => grow(KIT_WELCOME, { pair: openPair, plan: openPlanDemo, demo: async (tab) => { await openDemo(); go(tab); } });

export async function kitApply(id) {
  const [message, question, action, detail, patches, duration] = askRuns('kitApply', id);
  if (!patches) return toast(message);
  if (question && await choose(...question) !== question[2][0]) return;
  if (change(action, detail, () => patches.forEach(patchState))) toast(message, duration);
}

function kitChange(key, choice, act) {
  const before = askRuns('kitValues');
  if (!act()) return;
  KIT.note = askRuns('kitNote', key, choice, before);
  render();
}
export const kitCurveChange = (key, text, choice, value, act) => withTools(() => kitChange(key, choice, act));
export const kitCurveNote = () => KIT.note && grow(KIT.note);

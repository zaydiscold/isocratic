// Reading what people write: sample names, numbers, units, dates and pasted cells. The rules are in
// Blood (apps/page). These are their names for the parts of the page that are still JavaScript.
import { blood } from './blood.js';

export const readNumber = (text) => blood('readNumber', text);
export const fixed = (v, places) => blood('fixed', v, places);
export const short = (v, digits) => blood('short', v, digits);
export const size = (v) => blood('size', v);
export const plain = (v) => blood('plain', v);
export const signed = (v, places) => blood('signed', v, places);
export const convert = (value, from, to) => blood('convert', value, from, to);
export const guess = (name) => blood('guess', name);
export const inOrder = (a, b) => blood('inOrder', a, b);
export const clock = (text) => blood('clock', text);
export const when = (text) => blood('when', text);
export const toCsv = (rows) => blood('toCsv', rows);
export const toTabs = (rows) => blood('toTabs', rows);
export const readCells = (text) => blood('readCells', text);
export const readRole = (text) => blood('readRole', text);
export const merge = (base, over) => blood('merge', base, over);

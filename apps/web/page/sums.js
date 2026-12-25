// What a sample is worth: how it was prepared, what the standards around it say, its impurities, and
// content uniformity. Blood words all of it (apps/page/sums.blood, worth.blood, worth_first.blood,
// verdict.blood); here the answers meet the page's own runs, and a click is taken where it leads.
import { askRuns } from './acts.js';
import { blood } from './blood.js';
import { grow } from './view.js';
import { S, result } from './work.js';
import { pick, pickPeak } from './app.js';

// What stands in the page's own store, looked up run by run while a list of runs is drawn.
/** What a standard or check holds: worked out from its preparation, or as it was typed. */
export const stated = (r) => result(r)?.prepared?.amount ?? r.amount;

export const verdictWords = (v) => blood('verdictWords', v);
/** What the amount in the solution comes to in the sample itself. */
export const contentText = (p) => blood('contentText', p);
/** The verdict on one amount, for the panel in Review. */
export const verdictOn = (r, name) => grow(askRuns('verdictOn', S.runs.indexOf(r), name), WHY_DEEDS);

const toReview = (i) => { S.tab = 'Review'; pick(S.runs[i].id); };
export const WORTH_DEEDS = { pick: (i) => pick(S.runs[i].id), review: toReview, peak: (i, k) => { toReview(i); pickPeak(k); } };

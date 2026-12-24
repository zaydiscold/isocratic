# From areas to a result you can defend

What happens after the peaks are measured: preparations, one-point standards, drift, impurities, content uniformity, and a word on every sample. The code is in `assay.rs`, `related.rs` and `sums.rs` under `crates/core/src`. None of it shows in the app until a method or a run uses it.

## A weighed standard and a tablet

Choose **One point** under Calibration, and **Weights and volumes** under Sequence. Each run then takes a weight, a purity, a volume, dilutions written as `5/50` (5 taken, made up to 50), the average weight of one unit and its label claim. In a project file the same thing is called `prep`.

- Standard: weight × purity / volume × dilutions = amount. It takes the place of a typed amount.
- Sample: amount found × volume × dilutions × (weight of one unit / weight taken) = content of one unit, and that as a percentage of the label claim.

The whole sum is written out beside the result, in the report and in the workbook. Units are not converted: use mg and mL for mg/mL.

One point takes the mean response per amount over all injections, which is a line through zero. It has no R² and no detection limit, because one level proves neither. A sample below 80% or above 120% of the standard is marked. Those borders are ours.

In a project file the preparation is `prep` on a run: `weight`, `purity_percent` (default 100), `volumes` such as `[50, [5, 50]]` for a 50 mL flask and then a 5 to 50 dilution, `unit_weight`, `label_claim`, `label_claims` for different label strengths by compound, and `recovery_percent` (default 100). The app has cells for weight, purity, volume, dilutions, unit weight and label claim, but no cell for `label_claims` or `recovery_percent`; it keeps and uses them when a project file or agent supplies them. The full field list is in [agents.md](agents.md#every-field-of-a-project).

## Drift and bracketing

Standards that stand together in the running order form a set. Blanks between them do not part them. **Drift** is the mean response of the last set against the first, each measured against the curve through all of them.

| Setting | What a sample is measured against |
|---|---|
| No bracketing | One curve through all standards. Drift of 2% or more marks the samples |
| Standards before and after, one curve | The same curve, and a sample without standards on both sides is not usable |
| Nearest standards on each side | Only the set before and the set after. A slow drift cancels |

We found no public official text that defines these sums, so call them our rules. A compound's drift has no limit until you set one in Method.

## A word on every sample

When a sequence holds standards or checks, every sample gets one of four:

- **Nothing against it**: no standard, check or blank that belongs to it raised an objection. That is all it means.
- **Look**: a failed resolution, tailing or repeatability test, drift that nothing takes out, a blank that holds over 1% as much, a result outside the standards, an internal standard outside 50 to 150% of its usual response, or almost no peaks at all.
- **Partly usable**: what is said under "Not usable" is true of some compounds only. They are named, and the others stand. A caffeine check that fails says nothing about theobromine.
- **Not usable**: a standard or the nearest check is missing its compound or too far from its stated amount, the curve failed, an amount of internal standard is missing, or a bracket is open. Anything wrong with the internal standard, or with the run as a whole, takes every compound with it.

The reasons stand under the results. Something that could not be tested is counted and named. It has not passed.

## Impurities

Name the main compound under Method. Each other peak becomes a percentage of all peaks, of the main peak, or of a diluted standard that stands for a known percentage. An area is divided by the relative response of its compound before anything else.

- Only peaks **above** the reporting threshold are reported and added up. The threshold is compared with the unrounded value, as EDQM does [2]. `round_first` compares the rounded one, as ICH Q3B does [3].
- The total is added up unrounded and rounded once.
- Below 1% a value is shown and judged with as many places as the threshold and the limits have, and at least two, from there on with one [3]. Halves go up. `decimals` sets the places by hand: 1 for a threshold of 0.1% read the way ICH Q3B reads it.
- A blank counts only for samples recorded on the same channel in the same unit. Where there is no such blank, the sample is marked.
- A peak that also stands in a blank with at least half its area does not count, and the table says which blank. A smaller blank peak gives a note.
- Where a peak at the threshold would stand less than 10 times above the noise, the table says that small impurities may be missing.

In a project file, `method.related` holds `main` (the main compound), `against` (`total`, `main` or `reference`), `reference` (`{ sample, percent }` for a diluted solution), `threshold_percent`, `limit_percent` (each impurity), `limit_total_percent`, `ignore_before_min` and `round_first`. A compound in `method.compounds` may carry its own `relative_response` (default 1) and its own `limit_percent`, which overrides the shared limit for that compound. The app's cards on the Method and Results pages set the same fields.

## Content uniformity

For 10 or 30 single units, each with a volume and a label claim and without a weight of its own. AV = |M − mean| + k·s, with k = 2.4 for 10 units and 2.0 for 30. M is the mean, held between 98.5 and 101.5 (or the target, when that is higher). The limit is 15. After 30 units, none may lie outside 75 to 125% of M [4]. In a project file this is `method.uniformity`: `{ compound }` names the compound to judge, and optional `target_percent` (default 100, shown as **Aimed at (% of label)** in the app) sets the labelled strength it is compared with.

## How it was tested

The expected numbers come from NumPy sums or from published answers, never from this program. `crates/core/tests/sums.rs` and `apps/web/test/sums.test.mjs` hold them.

| Case | Expected | Got |
|---|---|---|
| 25.12 mg of 99.5% in 50 mL, 5 to 50 mL | 0.0499888 | the same |
| Two tablet injections against five of that standard | 98.1163% and 98.2494% of label | the same |
| Spread of the five standards | 0.18708% | the same |
| Three samples of 100% under −6.00% drift, nearest standards | 100.00 three times | the same |
| The same, one curve | 102.06, 100.00, 97.94 | the same, and marked |
| Impurities against a 0.1% solution | total 0.309, shown 0.31 | the same |
| Five data sets USP publishes for checking software | 13.97, 15.84, 10.73, 15.60, 14.94 | the same |

The fifth set fails because one unit lies too far out, although its value is below 15.

## What it cannot do

- It does not convert units of weight and volume, and does not correct for water or salt.
- Label claims for several compounds in one tablet, and a recovery, work in a project file (`label_claims`, `recovery_percent`). The app keeps and uses them but has no cell for them.
- Drift is judged between sets of standards. A jump that comes and goes between two sets is invisible.
- No dissolution profiles (f1, f2), and no table of the largest permitted RSD.
- The limit for the error of standards and checks is 15% unless you set another. That is loose for an assay.
- It follows published formulas. That does not make it validated.

## Sources

1. USP ⟨621⟩, [harmonised text, November 2021](https://www.usp.org/sites/default/files/usp/document/harmonization/gen-chapter/harmonization-november-2021-m99380.pdf)
2. EDQM, [questions on related substances](https://faq.edqm.eu/pages/viewpage.action?pageId=9110008)
3. ICH, [Q3B(R2)](https://database.ich.org/sites/default/files/Q3B%28R2%29%20Guideline.pdf), section 4 and attachment 2
4. USP ⟨905⟩, [harmonised text, 2011](https://www.usp.org/sites/default/files/usp/document/harmonization/gen-method/q0304_stage_6_monograph_25_feb_2011.pdf), and its [data sets for checking software](https://www.usp.org/frequently-asked-questions/uniformity-dosage-units)

Read on 22 December 2026.

# Other separations

`iso.sep` (engine/sep) covers size exclusion, simulated distillation, retention indices and fraction
collecting. Same way in as `iso.plan`: `iso.sep.call(op, params)`, one JSON object in and one out,
nothing for an operation that is not one of these, unknown settings refused, refusals in words. It
takes a trace (pairs of minute and signal) or slices, so it does not need the peak finder.

| Operation | What it answers |
|---|---|
| `sep_calibration` | a size exclusion calibration from standards, straight and cubic, with residuals |
| `sep_sec` | Mn, Mw, Mz, peak M and dispersity from the whole distribution |
| `sep_distillation` | boiling points by percent off, initial and final boiling point |
| `sep_index` | retention index on an alkane ladder, isothermal or programmed |
| `sep_fractions` | what is in each tube, given the delay volume and the flow |
| `sep_pool` | purity and recovery of a set of tubes, and which tubes to pool |

## Pass marks

Written before the code. Kinds: **published** (a worked example with a printed answer), **hand**
(worked on paper), **made up** (data built so the answer is known exactly). Web sources read
2026-12-24.

### Size exclusion

| | Kind | Case | Mark |
|---|---|---|---|
| S1 | published [1] | 9 g of chains 3000 long with 5 g of chains 5000 long; then 9 mol with 5 mol | number and mass averages 3500 and 3714.3; 3714.3 and 3961.5 |
| S2 | published [2] | 95 % by mass of M 10000 with 5 % of M 100 | Mw 9505. Mn is printed as 1684; the exact value is 1680.7 (the source rounds its mole fractions to 0.16), so Mn 1680.7, within 0.25 % of print |
| S3 | published [3] | polystyrene equivalent 1e5 read as PMMA (K 6.82e-3, a 0.77 to K 1.28e-2, a 0.69) | 1.19e5 |
| S4 | published [4] | polystyrene equivalent 1e5 read as PVC (K 1.60e-4, a 0.706 to K 1.50e-4, a 0.770) | 68,400 within 0.1 % |
| S5 | made up | Gaussian peak on a straight calibration, which is exactly a log-normal distribution: with `s` the standard deviation of ln M, Mn = M0 exp(-s²/2), Mw = M0 exp(s²/2), Mz = M0 exp(3s²/2), peak M = M0 | all four within 0.01 % at 20 samples per standard deviation, and at 1 sample per standard deviation |
| S6 | made up | 8 standards lying exactly on a cubic | every residual under 0.000001 % |
| S7 | made up | S5 with noise of 0.5 % of the height, window 4 standard deviations each side, 5 fixed noise runs | Mn and Mw within 2.5 %, Mz within 6 % |
| S8 | made up | S5 on a baseline drifting by 5 % of the height, corrected from two empty stretches | Mn, Mw, Mz within 0.5 % |
| S9 | refusals | one standard; two masses at one time; a cubic that turns round; times out of order; net area not above nought; one Mark-Houwink pair without the other | each refused in words |

### Retention index

| | Kind | Case | Mark |
|---|---|---|---|
| I1 | published [5] | programmed, a measured C2 to C4 ladder | ethene 251.1, propene 370.4, methylpropane 392.0, ethyne 395.9 |
| I2 | published [6] | programmed, C7 3.851, C8 5.094, peak 4.572 | 757.99 |
| I3 | published [7] | C10 8.37, C11 10.55, peak 9.02; programmed, then isothermal with dead time 1.2 | 1029.8 and 1032.7 |
| I4 | published [8] | isothermal, alkanes at 1.2 + 0.035 × 2.05ⁿ, C6 to C11 | 763, 855, 1060 |
| I5 | published [9] | isothermal, C4 to C9, dead time 100.7 s | 514.5 from a straight line through the whole ladder, 514.4 from the two alkanes either side |
| I6 | published [10] | adjusted times 5, 10, peak 7 | 1048.54 |
| I7 | refusals | alkanes out of order, one alkane, a peak outside the ladder | refused, or no index with the reason; an index outside the ladder only when asked for, and marked |

### Simulated distillation

No openly printed worked example was found. The method as described openly in [11]: blank subtracted,
area cut into slices, boiling point read from retention through an n-alkane run, initial boiling point
at 0.5 % off and final at 99.5 %.

| | Kind | Case | Mark |
|---|---|---|---|
| D1 | made up | Gaussian signal, alkanes whose boiling points lie on a straight line in time | points at 0.5, 10, 50, 90, 99.5 % off (normal quantiles -2.575829, -1.281552, 0) within 0.1 °C at 50 samples per standard deviation |
| D2 | made up | D1 with a rising blank in both runs | the same marks after subtraction |
| D3 | hand | a flat-topped signal: p % off is at p % of its width | within 0.1 °C |
| D4 | made up | D1 with noise of 0.2 % of the height | 0.5 and 99.5 % within 1.5 °C, the rest within 0.3 °C |
| D5 | published [12] | the built-in alkane boiling points | C5 36.0, C16 286.8, C40 515.9 °C |

### Fractions

No openly printed worked example with a delay volume and a changing flow was found, so those cases are
worked by hand. The pooling arithmetic has a printed one.

| | Kind | Case | Mark |
|---|---|---|---|
| F1 | hand | 1 mL/min stepping to 2 mL/min at 5 min, delay 0.5 mL, signal 10 from 4 to 6 min, tubes 4 to 5.5 and 5.5 to 6.5 | 15 in each, nothing lost |
| F2 | hand | flow rising as t mL/min, delay 6 mL, tube 4 to 6: it takes what passed the detector from 2 to √24 min | 10 for a signal of 1; 36.525 for a signal equal to t |
| F3 | made up | two Gaussian compounds, tube contents from the error function | every amount within 0.01 % of the compound's total |
| F4 | published [13] | two pools of stevia glycosides from their peak areas | purity 80.73 and 95.07 %; recovery 23.67, 2.28, 4.96, 18.28, 3.82 %. The table prints 99.88 % recovery for rebaudioside A, but its own areas give 94.95 %: the mark is 94.95 |
| F5 | made up | 200 sets of 12 tubes | the chosen pool is as good as the best found by trying every set |

## Asking

Every answer carries `warnings`, a list of sentences. A refusal is one sentence. A setting that is not
known is refused. Times are minutes.

From the shell:

```sh
export PATH="$HOME/.blood/bin:$PATH" BLOOD_JOBS=3
blood build sep_try.main -o bin/sep
bin/sep sep_index question.json
```

### sep_calibration and sep_sec

```json
{"standards": [{"name": "PS 1", "m": 1000000, "at_min": 9}, {"name": "PS 2", "m": 200000, "at_min": 10.6},
               {"name": "PS 3", "m": 50000, "at_min": 12}, {"name": "PS 4", "m": 10000, "at_min": 13.7},
               {"name": "PS 5", "m": 2000, "at_min": 15.2}],
 "curve": "line",
 "trace": [[10, 0.017], [10.5, 0.387], "..."],
 "window": [10, 15]}
```

- `curve` is `line` or `cubic` and must be said. `sep_calibration` takes only `standards` and shows
  both side by side, each with `log10_m` coefficients in `u = (minute - centre_min) / scale_min`,
  `residuals` (given mass, fitted mass, error in percent) and `worst_error_percent`. With the
  standards above the line is off by up to 6.9 % and the cubic by 2.6 %.
- A line needs 2 different masses, a cubic 4. A cubic that turns round between the first and last
  standard is refused, and so is a mass that rises with time. Past the standards the curve goes on
  straight at its last slope.
- Give a `trace` or `slices` (`[[minute, area], ...]`). A trace needs `window`, the limits of the
  polymer peak, and may have `baseline`: one or two stretches `[[from, to], [from, to]]` with no
  polymer in them.
- `mark_houwink`: `{"standard_k", "standard_a", "sample_k", "sample_a"}`, all four or none, both K in
  the same unit.

The answer (here cut down): `{"mn": 25708, "mw": 36698, "mz": 52325, "mp": 30715, "dispersity": 1.428,
"outside_standards": {"flag": false, "percent": 0.0, ...}, "negative_percent": 0.0,
"limits_drawn_in": {"mn": 25784, "mw": 36590, "mz": 51556, "from_min": 10.5, "to_min": 14.5},
"calibration": {...}, "warnings": ["The peak is covered by only 5 samples, too few to trust the
averages"]}`. `outside_standards` also gives the shares above the largest and below the smallest
standard, and `inside_only` averages when anything lies outside.

`limits_drawn_in` is the same calculation between the points where the signal first falls to 1 % of
the peak. When an average moves by more than 5 %, a warning says the tails are deciding it.

### sep_distillation

```json
{"alkanes": [{"carbon": 8, "at_min": 2.1}, {"carbon": 10, "at_min": 3.9}, {"carbon": 12, "at_min": 5.8},
             {"carbon": 14, "at_min": 7.5}, {"carbon": 16, "at_min": 9.1}],
 "trace": [[2.0, 2.19], [2.1, 3.09], "..."],
 "window": [2, 9.5], "percents": [10, 50, 90]}
```

`blank` is a second trace, taken off the first. `bp_c` on an alkane replaces the built-in boiling
point. Without `percents` the table is 0.5, 1, 5, 10, 20 to 90, 95, 99 and 99.5 % off. Answer:
`{"ibp_c": 148.2, "fbp_c": 265.6, "points": [{"off_percent": 10, "at_min": 4.219, "boiling_c": 181.2,
"outside_alkanes": false}, ...], "area", "negative_percent", "alkanes", "warnings"}`.

### sep_index

```json
{"kind": "programmed",
 "alkanes": [{"carbon": 8, "at_min": 2.1}, {"carbon": 9, "at_min": 3.0}, {"carbon": 10, "at_min": 3.9}],
 "peaks": [{"name": "limonene", "at_min": 3.6}, {"name": "late", "at_min": 5}]}
```

`kind` is `programmed` or `isothermal`; isothermal needs `dead_min`. Answer: `limonene` gets index
966.7 between C9 and C10; `late` gets `"index": null, "why": "comes out after the last alkane (C10);
not extrapolated"`. With `"extrapolate": true` it gets an index marked `"extrapolated": true`. An
isothermal ladder of three or more also gives `index_from_line` and how far the alkanes stray from a
straight line of log time, which shows a wrong dead time.

### sep_fractions

```json
{"flow": [[0, 1], [3.5, 1], [3.5, 2]], "delay_ml": 0.25,
 "tubes": [{"name": "1", "from_min": 2, "to_min": 3}, {"name": "2", "from_min": 3, "to_min": 3.5},
           {"name": "3", "from_min": 3.5, "to_min": 4}, {"name": "4", "from_min": 4, "to_min": 5}],
 "compounds": [{"name": "product", "trace": "..."}, {"name": "impurity", "trace": "..."}],
 "target": "product", "purity_percent": 98}
```

`flow` is `[minute, mL per minute]`, straight between points; two points at one minute are a step.
`from_min` and `to_min` are the collector's times, on the same clock as the traces. A compound may
have `baseline` and `response` (signal for each unit of amount, for every compound or none).
`detector` is `concentration` (the default: UV, refractive index; amounts are signal times volume) or
`mass_flow` (amounts are signal times time).

Each tube answers `amounts`, `purity_percent`, `recovery_percent`, `collected_ml` and the detector
times it came from; `waste` gives what was lost before, between and after the tubes. With `target` and
`purity_percent`, `pool` says which tubes to put together: here tubes 1 and 2, 98.46 % pure with
75.8 % of the product.

### sep_pool

```json
{"tubes": [{"name": "7", "amounts": {"product": 12, "impurity": 3}},
           {"name": "8", "amounts": {"product": 40, "impurity": 0.2}},
           {"name": "9", "amounts": {"product": 18, "impurity": 2}}],
 "target": "product", "purity_percent": 95}
```

Answer: tubes 8 and 9, 96.3 % pure, 82.9 % recovered. It takes the most of the target at or above the
purity, from any tubes, not only neighbours; `proven_best` is false if the search was cut short (seen
only with hundreds of nearly identical tubes). `"take": ["8"]` in place of `purity_percent` measures
a pool you chose. `totals` says how much of each compound there was, when the tubes are not all of it.

## What was got

The tests in `engine/sep` hold the marks. `tools/check_sep.py` checks the made-up ones again, on many
more cases, against figures worked out outside the package.

| Mark | Got |
|---|---|
| S1, S3, S4, S6, S8, S9 | met |
| S2 | met: Mn 1680.7 against the printed 1684, as expected |
| S5 | met: no difference in the fourth decimal of a percent, at 20 and at 1 sample per standard deviation. At 1 sample in 2 standard deviations the error is 1 to 1.6 %, at 1 in 3 it reaches 17 % |
| S7 | met: over 200 runs the worst were Mn 0.46 %, Mw 0.45 %, Mz 1.1 %, peak M 0.28 % |
| I1, I3 to I7 | met |
| I2 | **missed as written**: 758.00, not 757.99. The source's division 0.721 / 1.243 is written 0.5799 and is 0.58005 |
| D1, D2 | met: 0.003 °C. At 5 samples per standard deviation 0.25 °C, at 1 sample 5 °C (a warning says so) |
| D3, D5 | met |
| D4 | met on the five fixed runs; over 200 runs the worst initial or final point was 1.53 °C, **just over** 1.5 |
| F1 to F5 | met. 60 random flow programs with ramps, steps and pauses: within 0.01 % of a compound's total |

Found while trying to break it, and changed after the marks were written:

- Without integration limits, noise of 0.5 % on a long run put Mz out 150 times over. A trace now needs
  `window`, and `limits_drawn_in` was added: all of 100 such runs given a window far
  too wide were then refused or warned, and none of 100 given a sensible one was warned.
- A baseline drifting by 5 % and left in put Mn and Mz out by 30 %. The end-of-window and drawn-in
  warnings speak up; only the baseline correction puts it right.
- Peak M from the three highest samples wandered 4 % under noise. It is now fitted across the top.

## What this does not do

- Size exclusion: no correction for band spreading, no viscosity average, no light scattering or
  viscometer detectors.
- Distillation: no response factors, no internal standard for samples that do not all come off, no
  correlation to the physical distillation methods.
- Fractions: no spreading of the band between detector and collector, which makes real tubes overlap
  more than computed.
- Not yet joined to the engine: `iso.all` needs one line for each `sep_` operation.

## Choices that are judgement, not sourced

- Warning levels: signal at a window end above 2 % of the peak (size exclusion) or 1 % (distillation);
  negative slices above 1 %; area outside the standards above 0.01 %; fewer than 10 samples over a
  size exclusion peak, fewer than 30 in a distillation run; a 5 % change with the limits drawn in.
- Beyond the standards the calibration goes on in a straight line.
- Built-in boiling points above C8 are correlated values, and above about C20 differ by several degrees
  from the tables distillation standards use (C40: 515.9 °C here).
- A negative amount counts as none when purity is worked out.

## Sources

1. <https://kiarashfa.github.io/website/resources/files/Materials_PPE_Examples.pdf>
2. <https://websites.umich.edu/elements/7e/09chap/summary-example8.html>
3. <https://hugomvale.github.io/polykin/reference/distributions/convert_polymer_standards/>
4. <https://openstemlibrary.com/polymer-chemistry-chapter-3>
5. <https://lotusinstruments.com/wp/wp-content/uploads/Using-Kovats-Indices.pdf>
6. <https://spectrochrom.com/en/kovats-retention-index/>
7. <https://fibub.com/science/retention-index/>
8. <https://cpoli.github.io/chemistrykit/api/gallery/analytical/chromatography/plot_05_kovats_retention_index.html>
9. <https://mypage.concordia.ca/faculty/skinner/Example_Assignment1.pdf>
10. <https://nrtechstudio.com/tools/kovats-retention-index-calculator/>
11. Durand and others, Oil & Gas Science and Technology 54 (1999) 431,
    <https://ogst.ifpenergiesnouvelles.fr/articles/ogst/pdf/1999/04/durant_v54n4.pdf>
12. Lemmon and Goodwin, J. Phys. Chem. Ref. Data 29 (2000) 1, Table 2,
    <https://srd.nist.gov/jpcrdreprint/1.556054.pdf>
13. Rodenburg and others, J. Braz. Chem. Soc. 27 (2016) 1406, Table 2,
    <https://www.scielo.br/j/jbchs/a/LSx7qbcqj8PB8cQVZpdcq8N/?format=pdf&lang=en>

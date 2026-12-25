# More calibration curves and standard addition

Package `iso.curves` (`engine/curves`), with the cubic fitted beside the other polynomials in `engine/numbers/calibrate.blood`. New in 2.0. A method that names none of them is answered exactly as before.

## Choosing a curve

`calibration.curve` takes four more names. Everything that reads a curve works with them: `process`, bracketing, `together`, `two`, `steady`, `explain`, the report and the workbook. A method that uses one is refused by 1.0 (`unknown variant`), so a saved project cannot be reopened there with other numbers.

| `curve` | What is fitted | Weights | Needs |
|---|---|---|---|
| `cubic` | a third order polynomial | `none`, `1/x`, `1/x2`, as the line and the quadratic | 5 different amounts (EPA 8000D, 11.5, asks for 7) |
| `power` | response = a times amount to the power b, as the straight line through the logarithms of both | not used: the logarithms already count each standard by its relative error | 3 different amounts, all amounts and responses above zero |
| `point_to_point` | straight lines from the mean response of each level to the next | not used | 2 different amounts, each mean response higher than the one before |
| `average_factor` | response = f times amount, f the mean of response over amount | not used: the plain mean is the line through zero weighted by 1/x2 (EPA 8000D, 11.5.1.1) | 2 standards with an amount above zero, each with a response above zero |

When a method sets a weight that a curve does not use, the curve's notes say so. A standard of amount 0 is left out of `power` and `average_factor`, which cannot use it, and kept in `point_to_point`.

### What a curve carries

Beside the fields every curve had, `fit` names itself (`curve`) and has `cubic` (the fourth term), `levels` (amount and mean response, for point to point) or `factor_rsd_percent`. The compound's entry has `equation`, the curve written out, which the report and `explain` print.

`r2` of a power law is that of the line through the logarithms. An average factor and a point to point curve have no `r2`; the limit `min_r2` is then not tested and a note says so. `limits.max_factor_rsd_percent` sets the largest spread of the response factors of an average factor curve (EPA 8000D uses 20).

None of the four gives an estimate of the detection and quantitation limits.

### Limits of the range

As for the older curves, an amount below the lowest or above the highest standard is marked. What a curve does out there differs:

* `point_to_point` carries its first and last line on.
* `cubic` answers as far as it goes on rising. Beyond a top or a bottom there is no amount, and the run says the response does not fit the curve.
* A cubic that turns between its own lowest and highest standard is refused outright, because one response could then mean two amounts.

### What is refused

In these words, on the compound's curve, as every other refusal of a curve:

* "This curve needs at least N different amounts"
* "The response does not rise with the amount"
* "This curve turns within the range of the standards, so one response could mean two amounts. Use a curve of lower order, or point to point"
* "A power law needs every amount and response above zero"
* "The mean response does not rise from one level to the next, so one response could mean two amounts"
* "An average response factor needs at least 2 standards with an amount above zero. For one, choose one point"

### Intervals and the workbook

An average factor has the interval of the line it is (through zero, 1/x2). No interval is worked out for the other three, and `interval` and `intervals` say so.

In the exported workbook a power law and an average factor are written as formulas, as the older curves are. A cubic and a point to point curve cannot be solved in a cell: the Calibration sheet writes the curve out in words, and its amounts are values.

## Standard addition

The operation `standard_addition` finds what a sample held from the sample measured as it is and with known amounts added. The line through response against amount added is carried back to no response, unweighted, as in Harvey, Analytical Chemistry 2.1, section 5.4, which also gives the standard error used here.

Give either the points:

| Field | Means |
|---|---|
| `points` | `[amount added, response]` pairs, or `{"added", "response", "dilution"}`; `dilution` multiplies that response, for solutions made up to different volumes |

or what `process` takes, with `compound`. Every run that states an amount for the compound (`amount`, or its entry in `amounts`) is a solution, that amount being what was added, 0 for the sample as it is. Its response is the area, or the height where the method calibrates on heights, divided by the internal standard's where the method has one. The internal standard has to be at the same concentration in every solution. A run's `dilution` multiplies its response. Blanks and runs that state nothing are left out, and the notes count the latter.

Further: `level` (0.95), `scale`, which multiplies the amount and its error (for the volume of sample, say), and `weight`, which may only be `none`.

It answers with `amount`, `low`, `high`, `standard_error`, `level`, `t`, `intercept`, `slope`, `r2`, `points` and `notes`. The notes say when the sample holds more than the largest addition, and when nothing unspiked was measured.

Refused: fewer than 3 different amounts added, an amount added below zero or not a number, a response that does not rise, and a line that reaches zero with nothing added or less.

Example, from the test `curves: standard addition from points and from runs`:

```json
{"points": [[0, 2], [1, 3], [2, 4], [3, 5]]}
```

answers with `amount` 2.

## How it was checked

* `python3 tools/prove_curves.py`:
  * 3000 random sets of standards against `numpy.linalg.lstsq`, `numpy.roots`, `numpy.polyfit` and `numpy.interp`: the same 2487 fitted and 513 refused, the same responses, and 14818 amounts read back.
  * 600 standard additions against `scipy.stats.linregress` and `scipy.stats.t`, the standard error worked out a second way from the covariance of slope and intercept.
  * The workbook of the demo sequence with each curve: every saved number taken out and every formula calculated by LibreOffice, to the same values within 2e-13.
* `engine/curves/tests.blood` and `engine/numbers/curves_tests.blood`: the square root check of the power law (responses 3, 6, 9, 12 at 1, 4, 9, 16; 7.5 gives 6.25); Harvey's problem 5.9 (61.31 ng, standard error 0.197, 12.3 ppb); the data of Harvey's table 5.4.1; and the edge cases.
* `engine/all/curves_tests.blood`: each curve and standard addition through the whole engine.

Harvey's table 5.4.1 prints a mean response factor of 122.5. Its fifth factor is given as 122.8 where 60.42 / 0.5 is 120.84; the mean of the five quotients is 122.053, which is what this engine and NumPy give.

Sources: D. Harvey, Analytical Chemistry 2.1 and its solutions manual (CC BY-NC-SA 4.0), https://chem.libretexts.org and https://archive.org/details/2016AnalyticalChemistrySolutionManual; US EPA, SW-846 method 8000D, revision 5, March 2018, https://www.epa.gov/sites/default/files/2015-12/documents/8000d.pdf. Both read on 24 December 2026.

## Not done

* No interval for a cubic, a power law or a point to point curve.
* Point to point does not add an origin by itself. A standard of amount 0 puts one there.
* Standard addition is an operation of its own, not a way of calibrating a whole sequence: each sample needs its own additions.

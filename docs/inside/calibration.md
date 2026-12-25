# Calibration and reporting

25 December 2026. These are independent engine calls on measured tables. They do
not change a saved method or the answers of process.

## Checks set before implementation

* J8. Two different internal standards must give 2 and 3. A compound with twice
  the response must read 1 on the first curve. Fail just the affected rows.
* K4. Compare slopes, intercepts and inverse amounts to SciPy least squares
  within 1e-10 on uneven replicate counts. Check both residual degrees of
  freedom and the sequence on each result. Reject undefined weights.
* J3. An apex at a shared edge or in an overlap contributes its whole area
  once. Reordering peaks and spans must preserve the sum.
* J5. Check both width conventions and sample RSD independently. An absent
  measurement or absent limit must never give a pass.
* J4. Compare precedence, parentheses and functions with independent arithmetic.
  Reject bad names, division by zero, overflow and excessive nesting.
* Repeat requests in one session. Keep all 15,726 complete fixed calls unchanged
  and all 1,000 benchmark files within 1e-11 of 1.0.

## J8. internal_standards

Give one sample and the standard injections. Each compound can name its own
internal standard. Give the amount of that marker in every injection, using
1 throughout for a constant spike in arbitrary units. The fitted response is
area times marker amount divided by marker area. An external curve omits
internal throughout. A borrower names a direct curve with the same marker
and gives a positive factor (response relative to the owner at equal amount).
Divide the measured response by this factor before reading the curve.

```json
{"compounds":[{"name":"A","internal":"I"},{"name":"C","internal":"I","curve":"A","factor":2}],
 "standards":[
  {"peaks":[{"name":"A","amount":1,"area":2},{"name":"I","amount":1,"area":1}]},
  {"peaks":[{"name":"A","amount":2,"area":8},{"name":"I","amount":2,"area":4}]},
  {"peaks":[{"name":"A","amount":3,"area":6},{"name":"I","amount":1,"area":1}]}],
 "peaks":[{"name":"C","area":12},{"name":"A","area":12},{"name":"I","amount":1,"area":3}]}
```

```json
{"amounts":[{"name":"A","internal":"I","curve":"A","factor":1,"amount":2,"outside":false},
            {"name":"C","internal":"I","curve":"A","factor":2,"amount":1,"outside":false}]}
```

A missing peak, failed measurement (failed set to true), nonpositive area or
bad marker amount withholds that row with a reason. Failure flags come from
the caller. Repeated names invalidate a table. No substitution, omitted
injections or chained borrowing. The limit is 128 compounds, 256 standard
injections and 256 peaks per injection.

## Reference checks

Run `blood build ask.main -o bin/ask` and `python3 -I tools/prove_calibration.py`
in an environment with NumPy and SciPy. Each set runs twice in one engine.
The numerical references use no engine code. Sources checked 25 December 2026.

* J8. [SciPy simple regression](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.linregress.html).
  The two markers and a borrowed curve gave 2, 3 and 1 in both orders.
  [Chromeleon specifications, pp. 78 to 91](https://knowledge1.thermofisher.com/@api/deki/files/150303/Functional_Specifications_-_Chromeleon_7.3.2-MUf.pdf?revision=1)
  identify the options. The conventions here are explicit choices, with no
  claim of matching a commercial implementation.

## K4. calibration_options

```json
{"sequence":"May","replicates":"means","weight":"inverse_variance","basis":"relative_area",
 "standards":[{"amount":1,"area":9,"total_area":100},{"amount":1,"area":22,"total_area":200},
 {"amount":2,"area":18,"total_area":100},{"amount":2,"area":20,"total_area":100},
 {"amount":2,"area":22,"total_area":100},{"amount":3,"area":29,"total_area":100},
 {"amount":3,"area":35,"total_area":100}],"samples":[{"name":"new","area":50,"total_area":200}]}
```

Answer rounded here.

```json
{"basis":"relative_area","replicates":"means","weight":"inverse_variance",
 "intercept":-0.6086956522,"slope":10.4782608696,"df":1,"df_means":1,"df_injections":5,
 "amounts":[{"name":"new","sequence":"May","amount":2.4439834025,"outside":false}]}
```

Supply the standards from the named sequence. The sequence label travels with
each answer. The engine cannot verify the source file or fetch it by label.
The default fits all injections using area and weight none. For relative_area
give the total for each injection. The response is 100 times area divided by
total area. Equal stated amounts form one level. Use means to fit one point
per level. Residual degrees of freedom are the number fitted less two.

For inverse_variance, use 1/s² per injection or n/s² for the level mean.
For inverse_rsd, use the level mean divided by s in either mode. Here s is
the sample standard deviation of individual responses. Both refuse fewer
than two replicates or zero spread at any level. These are measured weights,
which can be unstable with few injections. There is no interval on this fit.

[SciPy least squares](https://docs.scipy.org/doc/scipy/reference/generated/scipy.linalg.lstsq.html)
on the square-root weighted design and [sample variation](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.variation.html),
25 December 2026. All 246 fits and 492 amounts agreed within 1e-10 absolute
or relative. Without weights the example gives 2.4025974026 for injections
and 2.3939393939 for means. With inverse variance the two slopes agree.

All three calibration calls use a rising straight line with a free intercept
and at least three distinct amounts. Outside identifies extrapolation. Negative
inverse amounts are refused. No blank, dilution or curve selection is implicit.

## J3. calibrate_group

```json
{"name":"impurities","curve":"main","members":["A"],
 "windows":[{"start_min":0,"end_min":2},{"start_min":2,"end_min":4},{"start_min":3,"end_min":5}],
 "peaks":[{"id":"1","name":"A","retention_min":2,"area":4},{"id":"2","retention_min":3.5,"area":6},
          {"id":"3","retention_min":6,"area":80}],
 "standards":[{"amount":1,"area":5},{"amount":2,"area":10},{"amount":3,"area":15}]}
```

```json
{"name":"impurities","curve":"main","area":10,"factor":1,"amount":2,"outside":false,
 "peaks":["1","2"],"overlaps":2,
 "rule":"Each matching apex contributes its whole peak area once, including shared edges and overlaps."}
```

One call fits one union. Use names, closed windows in minutes, or both.
The sum uses integrated peak areas, including unnamed peaks selected by time.
It does not integrate the trace again. A missing named member or an empty
group is a refusal. Give each peak a unique text id. The overlaps field
counts peaks with multiple matches, including membership by name and time.
Independent calls may share peaks, so do not add those answers together.

Omit curve to fit the group's own standards. Give each standard an amount
and a peaks list with the same selection rules as the sample. For a borrowed
curve supply the owner's name and measured standard areas as above. An optional
positive factor divides the sample sum before inversion, default 1.

Checked 25 December 2026 against a set union of peak ids and
[SciPy regression](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.linregress.html).
The two multiple matches gave area 10 in either order. The named group's
own standards gave amount 2 at area 4.

## J5. suitability_tests

```json
{"runs":[{"name":"x","peaks":[{"name":"A","retention_min":4,"width_half_min":0.2,"width_tangent_min":0.4}]}],
 "tests":[{"name":"N","metric":"plates_half","peak":"A","runs":["x"],"statistic":"value","min":2000}]}
```

```json
{"tests":[{"name":"N","metric":"plates_half","peak":"A","runs":["x"],"statistic":"value","min":2000,
 "plates_half":{"formula":"Half height plates = 5.54 (t / w_half)^2","value":2216},
 "plates_tangent":{"formula":"Tangent plates = 16 (t / w_tangent)^2","value":1600},
 "value":2216,"pass":true}]}
```

Name the runs in test order. Use value for one run, mean, maximum, rsd
(sample standard deviation as a percentage of the absolute nonzero mean)
or difference (second minus first, exactly two). Limits min and max are
inclusive, in the units of the statistic. Without a limit there is no pass
field. Unevaluable tests give why and no pass. Repeating a selection is an
error even if the readings agree. A failed run or peak cannot supply a value.

Choose area, height, amount, area_percent, retention_min, width_half_min,
width_tangent_min, tailing, asymmetry, signal_to_noise, retention_factor,
peak_to_valley, plates_half, plates_tangent, resolution_half or
resolution_tangent. Give other for the second peak in resolution. Both
conventions appear together. The requested one alone determines the verdict.
Provide measured widths in minutes. Amount, signal to noise and peak to
valley must be nonnegative. Area percent is between 0 and 100 inclusive.
Tailing and asymmetry must be positive. Differences may have either sign.
These checks also apply to the corresponding peak fields in formulas. Tangent width is the distance between
baseline intercepts of inflection tangents. No automatic tangent placement
or substitution of integration endpoints. The separate suitability call
in [looks](looks.md) works from opened runs.

Checked 25 December 2026 against [column efficiency](https://chem.libretexts.org/Courses/Sewanee%3A_The_University_of_the_South/Instrumental_Analysis_%28CHEM_311%29/10%3A_Chromatographic_and_Electrophoretic_Methods/10.01%3A_Introduction_to_Chromatographic_Separations/10.1.03%3A_Zone_Broadening_and_Column_Efficiency),
[baseline resolution](https://www.hplc.eu/Downloads/AKN0003_Resolution.pdf),
[half-height conventions](https://www.pmda.go.jp/files/000280222.pdf) and
[SciPy variation](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.variation.html).
Use 1.18 as in the engine for half-height resolution. The two-peak check
gave 2.36 and 2.00. Areas 100, 98, 102 gave 2% RSD.

## J4. formula_column

```json
{"formula":"peak.A.area / run.mass + 2 * sqrt(9)",
 "runs":[{"name":"a","values":{"mass":4},"peaks":[{"name":"A","area":12}]},
         {"name":"b","values":{"mass":0},"peaks":[{"name":"A","area":12}]}]}
```

```json
{"rows":[{"name":"a","formula":"peak.A.area / run.mass + 2 * sqrt(9)","value":9},
         {"name":"b","formula":"peak.A.area / run.mass + 2 * sqrt(9)","why":"The formula divides by zero."}]}
```

One formula is applied to each named run. Use decimal and scientific numbers,
unary signs, parentheses, +, -, *, /, abs, sqrt, min and max. Products and
quotients precede sums and differences. Equal precedence goes left to right.
Use run.key for an entry in values, peak.A.area for one named peak's field,
or peak["β acid"].height for a name with spaces. No quote escapes inside
a peak name. Peak fields are the single-peak metrics of J5. No strings as
values, commands, user functions, references between rows or unit conversions.
At most 512 UTF-8 bytes, 24 nested signs, parentheses or calls, 256 runs
and 256 peaks per run. A missing name cannot turn into zero.

Checked on 25 December 2026 against independent arithmetic with
[NumPy minimum](https://numpy.org/doc/stable/reference/generated/numpy.minimum.html)
and maximum. 207 expressions agreed and 26 bad expressions were refused.
A first overflow test had written 12 / 1e30 * 10, which correctly divides
first. Parenthesising the product tests the intended range check.

## Shared limits

Use consistent units and a unique, case-sensitive text name (1 to 128 bytes)
per entry in each table. JSON object keys must also be unique. The common
JSON reader keeps the last duplicate key before these operations see it.
Supply finite numbers. Zero is allowed where defined. Nonzero inputs and
reported calculations are limited to magnitudes from 1e-30 through 1e30.
A JSON number already rounded to zero by the shared reader is indistinguishable
from a typed zero. Formula literals have a separate underflow check. These
operations do not add controls to the page, command line, or workbook.

# Studies

Pass marks set on 25 December 2026 before implementation. Check measured ratios against known triangle areas. No missing, duplicated, ambiguous or off-time channel may qualify a peak. Compare the study and paired estimates with SciPy to 1e-8 relative or absolute, and the published Passing-Bablok example to its printed precision. A changed baseline must be explicit. Appending a point must preserve limits and earlier flags exactly. Exercise refusals, reordered data and repeated calls. Preserve every complete reply recorded from 1.0 and the 1e-11 threshold on the thousand files.

Run the independent calculations with Python 3, NumPy and SciPy 1.17.1. No engine code is imported.

```sh
python3 -m venv --without-pip --system-site-packages target/studies-env
target/studies-env/bin/python tools/studies.py
```

## D3. qualify

With four open runs as in [the test](https://github.com/zaydiscold/isocratic/blob/main/engine/all/studies_tests.blood), triangular peaks one minute wide, height 30 on A and 15, 12, 18 and 0 on B, ask for the first run.

```json
{"op":"qualify","params":{"run":1,"compound":"X","main":"A","retention_min":1.5,"window_min":0.1,"integration":{"peak_width_min":0.3,"widening":0},"standards":[2,3],"qualifiers":[{"signal":"B","relative_percent":5}]}}
```

Answer, rounded and abridged, is `{"found":true,"why":"","main_area":900,"checks":[{"signal":"B","area":450,"ratio":0.5,"standard_ratios":[0.4,0.6],"expected":0.5,"bounds":[0.475,0.525],"within":true}]}`. With only standard 2 the ratio fails. Run 4 fails for lack of a peak.

Use unique signal names, including bands already added to the run. Each must have one peak inside the stated half window in minutes. Count every peak in the stated window before testing distance from the main peak. The sole qualifier peak must also be within that distance of the main peak. Areas are in each channel's own units times seconds. The same channel must have the same units in every run. Compare to the arithmetic mean of individual standard ratios, or omit standards and supply a positive `ratio` per channel. Give one tolerance per channel, `absolute` in ratio units or `relative_percent` of the expectation. Endpoints count. All channels must pass. This is a separate identification operation. It neither changes the legacy process results nor applies hand edits or blanks. The calculation checks supplied criteria, without establishing chemical identity or resolving coelution.

Independent area check on 25 December 2026 with [SciPy trapezoidal integration](https://docs.scipy.org/doc/scipy/reference/generated/scipy.integrate.trapezoid.html). Standard and measured ratios agree to 1e-8.

## D8. validation

```json
{"op":"validation","params":{"levels":[
 {"amount":10,"responses":[21,22],"found":[9,10,11],"groups":[[9,11],[10,12,11],[13,12,14,13]]},
 {"amount":20,"responses":[39,42]},
 {"amount":30,"responses":[59,60,61],"found":[29,30,31],"groups":[[29,31],[28,32],[29,31]]},
 {"amount":40,"responses":[83,81]},
 {"amount":50,"responses":[100,101],"found":[49,50,51],"groups":[[48,49],[50,51],[52,53]]}],
 "limits":{"min_p":0.05,"min_recovery":90,"range_low":10,"range_high":50}}}
```

Answer, abridged and rounded, is `{"studied_range":[10,50],"checks":{"min_p":true,"min_recovery":false,"range_low":true,"range_high":true},"meets_supplied_limits":false,"linearity":{"slope":1.995,"intercept":0.968182,"r2":0.998046,"f":1.281340,"p":0.362916,"dl":2.176818,"ql":6.596419}}`. The reply echoes all inputs. Without limits both decision fields are absent.

* Supply at least five distinct concentrations with responses in detector units. Ordinary least squares with intercept uses all replicates. Residuals follow input order. Pure error sums squared deviations from each level mean. Lack of fit sums squared differences between level means and fitted responses weighted by counts. The F ratio divides the respective mean squares (lack first), with k-2 and N-k degrees of freedom. Give replicates with measurable pure error. Optional minima are `min_p` and `min_r2`.
* At three or more positive levels give independent reference determinations in `found` and separate precision data in `groups`. The studied range spans those levels. `range_low` and `range_high` check coverage of requested endpoints. Each endpoint must lie inside the studied range even when supplied alone. Neither interpolation nor a validated reportable range is certified. Each recovery is 100 found / reference. The entire two-sided 95% Student interval about the mean must meet any `min_recovery` and `max_recovery`. At 10 the interval is 75.158623 to 124.841377%.
* Each precision group represents one condition, for example a day. One random factor only. With g groups, N readings, sizes n and mean squares B between and W within, effective size h = (N - sum(n²)/N)/(g-1). Repeatability variance is W. Add max(0,(B-W)/h) for intermediate variance V. At 10, h = 2.888889, W = 1, B = 7 and intermediate SD = 1.754116. At 30 the raw estimate of -2 becomes zero. `max_repeat_rsd` and `max_intermediate_rsd` apply to point estimates in percent of the grand mean. Report 95% chi-square intervals on SD. For intermediate SD use approximate Satterthwaite degrees of freedom V² / ((B/h)²/(g-1) + (W(1-1/h))²/(N-g)), using N-g at the zero boundary. Unequal group sizes make this approximation less reliable. Review the intervals separately.
* Estimated DL = 3.3 sigma / slope and QL = 10 sigma / slope. Give `blanks` as replicate responses for sample SD, otherwise sigma is residual SD on N-2 degrees of freedom. Use a suitable low-range calibration for that estimate. Optional maxima are `max_dl` and `max_ql`. Confirm the estimates experimentally. No assessment of specificity, matrix effects, study design, regulatory compliance or reproducibility between sites is made.

Sources checked 25 December 2026. [ICH Q2(R2), sections 3.2 and 3.3](https://database.ich.org/sites/default/files/ICH_Q2%28R2%29_Guideline_2023_1130.pdf) guides the study. The design restrictions and choice of intervals here are implementation decisions. [NIST lack of fit](https://www.itl.nist.gov/div898/handbook/pmd/section4/pmd446.htm), [DLMF incomplete beta](https://dlmf.nist.gov/8.17), [SciPy regression](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.linregress.html), [ANOVA](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.f_oneway.html), [chi square](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.chi2.html) and [Student t](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.t.html) support the calculations and independent checks.

## D7. compare_methods

```json
{"op":"compare_methods","params":{"variance_y_over_x":2,"margin":1,"pairs":[[7,7.9],[8.3,8.2],[10.5,9.6],[9,9],[5.1,6.5],[8.2,7.3],[10.2,10.2],[10.3,10.6]]}}
```

Answer in brief, rounded. Bias y minus x is 0.0875 (95% CI -0.577480 to 0.752480). The limits are -1.471505 (CI -2.660166 to -0.282845) and 1.646505 (CI 0.457845 to 2.835166). Deming gives slope 0.734198 and intercept 2.366755. Passing-Bablok gives slope 0.80332 (0.55 to 1.45), intercept 1.88811 (-4.1925 to 3.9375), modified CUSUM 0.89443, below the 5% critical value 1.36. Paired TOST gives p = 0.003077 and 0.007079. The mean bias is equivalent within 1, although individual differences can exceed 1.

Use 5 to 1024 independent specimens in the same units. Each pair can instead be an object with unique `name`, `x` and `y`. Reference amounts x must be nonnegative so the intercept bounds are ordered. Supply the error variance of y divided by that of x, and a positive symmetric margin in measurement units.

* Bland-Altman uses the sample SD s of differences and limits at bias ± 1.96 s. Student half widths multiply the 97.5th percentile on n-1 degrees of freedom by s / sqrt(n) for bias, or s sqrt(1/n + 1.96²/(2(n-1))) for either limit. Limit intervals are approximate, especially in small samples. Inspect differences versus means for nonconstant variance. Two one-sided paired t tests each need p < 0.05. Only the mean difference is tested.
* Ordinary Deming assumes constant independent errors with known variance ratio. The independent check fits an orthogonal line by singular value decomposition after scaling y.
* Passing-Bablok assumes strong positive association. Omit identical pairs and slopes -1, count verticals after finite slopes and shift the median by the count below -1. For N slopes use the ceiling of (N - 1.959964 sqrt(n(n-1)(2n+5)/18))/2 for the first rank before shifting. This matches NIST's printed program 1 and the NCSS convention. NIST's nearest-integer prose gives different bounds. The intercept is median(y - slope x). The rank interval is approximate without tie correction. CUSUM orders scores by x + slope y, combining tied projections, excluding residuals within 1e-14 times the sum of absolute terms. Scores are sqrt(negative/positive) above the line and minus its reciprocal below. Divide the largest absolute cumulative score by sqrt(negative + 1). Refuse unbounded ranks or too few points on either side. No repeated-measures correction.

Sources checked 25 December 2026. [Bland and Altman](https://www-users.york.ac.uk/~mb55/meas/ba.htm), [NIST Passing-Bablok program 1](https://itl.nist.gov/div898/software/dataplot/refman1/auxillar/pb_fit.htm), [NCSS interval convention](https://www.ncss.com/wp-content/themes/ncss/pdf/Procedures/NCSS/Passing-Bablok_Regression_for_Method_Comparison.pdf), [SciPy t tests](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.ttest_1samp.html) and [NumPy SVD](https://numpy.org/doc/stable/reference/generated/numpy.linalg.svd.html).

## D6. trends

```json
{"op":"trends","params":{"chart":"individuals","baseline":[49.6,47.6,49.9,51.3,47.8,51.2,52.6,52.4,53.6,52.1],"results":[60,51,55,54,54,54,54,54]}}
```

The NIST flow-rate example gives center 50.81, limits 45.8159 and 55.8041, moving range center 1.87778 and limits 0 and 6.1347. The first new reading has moving range 7.9 and triggers WE1 and MR. WE2 fires at reading 3, WE3 at 5 and WE4 at 8. Appending -1e25 leaves every earlier result and limit identical.

Choose a stable historical `baseline` explicitly and keep the returned baseline with the chart. Only those measurements set the limits. The first moving range uses the last historical result. Rule windows start with the first new point and require a full window. The four Western Electric rules are one beyond three sigma, two of three beyond two sigma on the same side, four of five beyond one sigma on the same side, and eight consecutive on one side of center. Equality does not count. Each signal names the rule at the end of its window. Apply the upper limit alone to moving ranges.

For individuals use average moving range / 1.128 as sigma and 3.267 times average moving range for its upper limit. For `chart:"xbar"` give arrays of equal-size subgroups for both lists. Use mean sample SD / (c4 sqrt(size)) as sigma of the means. In the independent four-subgroup example, center 10.75 and sigma 1.308351 give limits 6.824947 and 14.675053. A minimum of two historical points or subgroups allows a calculation. It does not establish process stability. No automatic recentering, smoothing, exclusion of flagged points or missing-value substitution.

Sources checked 25 December 2026. NIST [individuals and flow rates](https://www.itl.nist.gov/div898/handbook/pmc/section3/pmc322.htm), [subgroup charts and factors](https://www.itl.nist.gov/div898/handbook/pmc/section3/pmc321.htm), [Western Electric rules](https://www.itl.nist.gov/div898/handbook/pmc/section3/pmc32.htm) and [SciPy chi mean](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.chi.html).

## J10. project_trends

For a host with projects already processed, pass full result tables in chronological order. Example with only the fields needed for the calculation shown.

```json
{"op":"project_trends","params":{"settings":{"chart":"individuals","baseline":[9,10,11],"metric":"area","compound":"X","role":"check"},"projects":[
 {"name":"one","result":{"runs":[{"role":"check","sample":"A","signal":"UV","area_unit":"mAU s","amounts":[{"compound":"X","peak":2}],"peaks":[{"peak":1,"area":1},{"peak":2,"area":12}]}]}},
 {"name":"two","result":{"runs":[{"role":"check","sample":"A","signal":"UV","area_unit":"mAU s","amounts":[{"compound":"X","peak":1}],"peaks":[{"peak":1,"area":14}]}]}}]}}
```

Answer, abridged, is `{"unit":"mAU s","limits":{"center":10,"sigma":0.886525},"points":[{"index":1,"value":12,"moving_range":1,"rules":[]},{"index":2,"value":14,"moving_range":2,"rules":["WE1: one beyond three sigma"]}]}`. Each point also has a matching entry in `sources` giving project, one-based run, sample, file, value and count of failed checks in the project when available. Each source also preserves the sample verdict and reasons when supplied. Unusable observations stay visible in their original order. A point without a rule signal can still be unusable.

For a folder, save just the settings object in a file. The separate Blood reader uses the same calculation, loading one project at a time. It reads non-hidden .isocratic files in filename order, so use sortable dates or zero-padded names. Runs stay in saved order. No recursion or linked projects. It checks for an audit trail, uses the existing project's seal and file checks, and requires identical saved methods. Numerical results are recomputed with the current engine. Project files are untouched. A direct `project_trends` request trusts its caller to make these checks and supply the CLI's full, one-based tables. The raw engine's internal peak numbers start at zero and lack the external table's peak labels. The file reader uses the CLI's outward conversion before selecting any peak.

Use `role` and optionally exact `sample` to identify comparable runs. Use `amount` with a declared unit, `error_percent`, `retention_min`, `width_half_min`, `area`, `height`, `plates`, `resolution`, `asymmetry`, `tailing` or `signal_to_noise`. Time metrics require results in minutes. The same sample label can occur many times. Project names must be distinct. Supply the fixed baseline in the chosen units. Each selected run contributes one individual or each project one fixed-size Xbar subgroup. A missing result, absent matching run, mixed unit or signal stops the chart. Files with the same contents are not deduplicated. A chart cannot establish that the materials, batches or instruments are comparable.

```sh
blood build trends.main -o bin/trends
bin/trends path/to/folder settings.json
blood build iso.cli.main -o bin/isocratic
blood build ask.main -o bin/ask
target/studies-env/bin/python tools/studies.py --check
```

Checked 25 December 2026. With two locally saved demo projects, Caffeine in check runs 8 and 14 gave 10.197726 and 10.216265 mg/L in each. The reader also formed two retention subgroups and refused a copy with a changed standard. This exercises saved demo projects, not instrument files. The chart references are the same as D6. The independent Python check uses seed 4388 and compares 7045 numbers from 90 engine calls with SciPy and NumPy at relative and absolute tolerance 1e-8.

## Numerical limits

Give finite readings and criteria, zero or magnitude 1e-30 through 1e30. Change units before working near machine precision. Nearly constant data may be refused. Each calculation has size limits, including 4096 calibration readings, 1024 paired specimens, 10000 historical points, 100000 new points and 1024 projects. The engine has no background monitor or stored control chart state. Preserve the baseline and selected observations when appending new results.

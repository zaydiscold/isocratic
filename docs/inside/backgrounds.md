# Backgrounds, residuals and column estimates

## Checks chosen before implementation, 25 December 2026

The free-program audit found background-sensitive areas on c067 and c111
and fit scores that no longer described the returned components. Compare
on fixed boundaries, recompute from the final fit and keep ordinary answers
unchanged. Check repeated requests in one session.

* K1. Compare areas against independent SciPy solves to 1e-6 relative or
  absolute, including the two audit traces. Time 300,000 samples with peak
  resident memory. Require bounded storage and withhold unsettled areas.
* K2. Compare signed residuals, RMS and integrals with NumPy and SciPy.
  Require no flags on a constant run and find a planted gap peak. Count
  alarms on known negatives and report real-run flags separately.
* K3. Compare both solvents to published measurements and check units
  against a worked pressure example. A limit below the estimate must
  exclude the condition. Refuse extrapolation and invalid inputs.
* Repeat every recorded answer of 1.0 and the thousand-file comparison after integration.

## K1, windows with published backgrounds

Add `published` once at the top. Omit it to keep the previous response.
The full trace supplies context even for a window specified by `"peak":0`.
For example, this compares the whole run.

```json
{"op":"windows","params":{"times":[0,1,2,3,4],"values":[0,2,2,2,0],"peaks":[],"windows":[{"name":"all","baseline":"straight","start_min":0,"end_min":4}],"published":{}}}
```

The row includes `whole_area: 360`, `by_baseline.snip: 240` and
`published.snip.change: -120` (minus 33.33%). The other alternatives also
appear in `by_baseline`. The range includes every available area. Change
is relative to the selected whole area after the same exclusions and blank,
in signal seconds. Percent divides by its absolute value, null at zero.
For a peak, `recorded` remains the comparison with the drawn baseline.
Nothing changes the pick, fitted area or recorded baseline.

Sources checked 25 December 2026. Baek et al.
[arPLS](https://doi.org/10.1039/C4AN01061B), Eilers and Boelens
[AsLS and weighting equations](https://pybaselines.readthedocs.io/en/latest/algorithms/whittaker.html).
Use the published pybaselines defaults for
[arPLS](https://pybaselines.readthedocs.io/en/latest/generated/api/pybaselines.Baseline.arpls.html)
and [AsLS](https://pybaselines.readthedocs.io/en/latest/generated/api/pybaselines.Baseline.asls.html).
Second differences, lambda 100000 and 1000000 respectively, p 0.01 for
AsLS, initial weights one. Stop below 0.001 relative L2 weight change or
after `max_iter` solves (1 to 50, default 50). An unstable solve, missing
negative scatter or failure to settle returns null with a reason. An exact
chord needs no solve. Each solve takes linear time and memory.

[SNIP](https://pybaselines.readthedocs.io/en/latest/generated/api/pybaselines.Baseline.snip.html)
uses increasing second-order clipping without smoothing or transformation.
Keep unpaired edge samples. The library default estimates width automatically.
Here `snip_half_window` defaults to min(40, floor((n-1)/2)), adjustable from
1 through min(256, floor((n-1)/2)). Choose about half the peak width in samples.
All methods need at least four points and even spacing (0.02% tolerance
for rounded times). A broad peak can become background. These are sensitivity
checks, with no automatic selection or claim of accurate component recovery.

Build `blood build ask.main -o bin/ask`. With an isolated Python environment
containing NumPy and SciPy, run `python -I tools/prove_backgrounds.py --free /path/to/beat/free --long`.
Five generated runs plus the 24-channel means of c067 and c111 agreed on
all three areas with independent sparse solves and clipping within 1e-6
absolute plus 1e-6 relative. Repeating the batch gave the same answers.
One shared-machine run including JSON and C5 noise estimation took 0.294 s
and 104.61 MiB peak child RSS for 300,000 points, 8 solves each and 40
clipping passes. This is a practical check, not a speed comparison.

## K2, residuals

```json
{"op":"residuals","params":{"times":[0,1,2,3,5,6],"values":[1,5,7,7,5,1],"background":[1,1,1,1,1,1],"components":[],"peaks":[],"noise_sd":1}}
```

The answer includes the following fields.

```json
{"residuals":[0,4,6,6,4,0],"signed_area":1500,"rms":4.163331998932265,"rms_over_noise":4.163331998932265,"groups":[],"unpicked":[{"start_min":1,"end_min":5,"height":6,"area":1260}]}
```

Supply the final `fitted` trace including background, or the sampled
`background` plus up to 64 additive `components` above it. Use the same
channel and time grid throughout. Supply the reported `peaks` as for
windows. Touching or overlapping spans form a group. The residual trace is
observed minus predicted, in input order. Scores cover the whole run and
each group, from first through last enclosed sample. Sample RMS weights
each reading equally. Areas use trapezoids on actual times in minutes,
converted to signal seconds. No refitting, inference from peak area or
interpolation of the drawing. A multichannel fit needs one call per channel.

Use `noise_sd`, or a `quiet` interval as for windows, or the C5 local noise
estimate. Zero SD gives a warning and null ratio. Outside peaks flag four
or more consecutive readings above three times `detection_sd` with a maximum
at least five times that SD. Report the area of the residual between these
samples, without extrapolating to threshold crossings. These are review
candidates. Drift, sampling gaps and a poor background can all cause flags.

The first version used only short differences. It flagged all 200 controls
with Gaussian AR(1) noise at lag-one correlation 0.85 (seed 247101).
For automatic noise on at least 32 readings, detection now takes the larger
of that estimate and residual MAD divided by 0.67448975. A broad misfit can
raise this floor and hide a miss. The RMS denominator stays the run noise.
The rule and thresholds are local choices. See
[hplc-py](https://doi.org/10.21105/joss.06270) for the reconstruction
idea and [SciPy MAD](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.median_abs_deviation.html)
for the normal scaling, checked 25 December 2026.

On fresh
seed 247102, the known two-peak fits had 0/200 runs flagged with white noise
and 0/200 with AR(1) noise. With a third peak of height eight SD omitted,
200/200 in each arm flagged its center. The script checks residuals, signed
area, RMS, flags and gap areas independently. The known fits have exact shapes.
On the Agilent run and ten numbered real runs, using the original
finder's picks and noise with a 41-point grey opening as a background,
11/11 triggered review (132 stretches). The background is only a proxy for
the gaps. There is no exhaustive truth for these runs, so 132 is an upper
bound on false flags. The real false-positive rate is unknown.

## K3, plan_pressure

```json
{"op":"plan_pressure","params":{"limit_bar":100,"methods":[{"column":{"length_mm":150,"id_mm":4.6,"particle_um":5,"porosity":0.68},"flow_ml_min":1,"solvent":"methanol","temperature_c":25,"organic_pct":40,"spread":{"a_um":5,"b_um_mm_s":2,"c_um_s_mm":2,"retention_min":4,"extra_sd_ul":15}}]}}
```

The answer echoes the inputs and includes these fields (rounded).

```json
{"estimate":true,"resistance":1000,"scale":1,"limit_bar":100,"kept":[],"methods":[{"estimate":true,"pressure_bar":147.93,"excluded":true,"viscosity_cp":1.672,"speed_mm_s":1.475,"height_um":9.306,"column_plates":16119,"observed_plates":13140,"total_sd_min":0.03489}]}
```

Supply 1 to 1000 methods. `kept` gives the zero-based indices at or below
the optional limit. Without a limit both `kept` and each `excluded` are null. All rows remain visible. To scale, give `measured` at
the top with one method's column, flow, solvent, temperature, organic
percentage and measured column drop `bar`, omitting `spread`. The ratio
of measured to estimated pressure multiplies all candidates. Use comparable
beds. A system pressure containing a large tubing contribution will bias it.

* [Guillarme, Heinisch and Rocca](https://doi.org/10.1016/j.chroma.2004.08.052),
  [Table 2 and equations 26, 27 and 29, page 46](https://electronicsandbooks.com/edt/manual/Magazine/J/Journal%20of%20Chromatography%20A/2004%20%28Vol%201022-1061%29/Volume%201052%2C%20Issues%201%E2%80%932%2C%20Pages%20N1-N2%2C%201-248%20%2815%20October%202004%29/39_51.pdf#page=8).
  The reciprocal-temperature terms use 1000 divided by absolute temperature
  in kelvin, as inferred from the printed values. Use 25 through 180 C,
  the tabulated temperature span, and 0 to 100 volume percent methanol or
  acetonitrile in water. The two regressions differ even at zero organic.
  Replace `organic_pct` with a planner `program` of [minute, percent] pairs
  to screen the most viscous mixture, including an interior maximum. This
  assumes the full bed at that composition. The gradient's spatial profile,
  compressibility, heating, salts and other solvents are outside this calculation.
* [Darcy pressure, equation 1.69](https://ass-ets.org/docs/course/05-liquid-chromatography/).
  Speed u is length divided by dead time using total porosity. In SI units
  the drop is resistance times viscosity times length times u divided by
  particle diameter squared. Resistance defaults to 1000 and can be supplied.
* [Van Deemter et al.](https://doi.org/10.1016/0009-2509%2856%2980003-1).
  Supply coefficients for H = A + B/u + Cu with u in mm/s and H in microns.
  Column plates are L/H. Divide retention time by their square root for
  column SD. Combine with extra-column volume SD divided by flow in quadrature.
  Observed plates equal squared retention time divided by total time variance.
  Coefficients and column retention are inputs. There is no prediction of
  gradient focusing, retention or the effect of solvent on those coefficients.
* [Worked transfer](https://www.chromatographyonline.com/view/lc-method-scaling-part-i-isocratic-separations-0).
  A 250 by 4.6 mm column, 5 micron particles, 1 mL/min and 110 bar scales to
  150 by 2.1 mm, 3 microns, 0.2 and 0.3 mL/min, at equal viscosity and
  porosity. The script finds 175.93 and 263.90 bar versus 175 and about 265
  printed. A 200 bar limit keeps only the first.

Sources checked 25 December 2026. The script checks 36 pressures and plate
counts in SI and ten gradient maxima with SciPy. On the 36 printed viscosity
values at 25, 60 and 90 C, median absolute relative difference was 3.72%.
The initial 15% check failed at 90 C, 80% methanol (0.348 cP calculated,
0.42 printed, 17.1% low). The script checks this discrepancy explicitly.
A later review extends the check to 140 and 180 C.
At 180 C the accessible Table 2 text gives inconsistent zero-organic values.
Treat the high-temperature comparison with particular care. A pressure screen cannot
establish safe operating conditions.

## Integrated split check

The merged engine's `standard_areas` supplies the samples needed by K2.
For channel w take column w of the scan-major baseline. For each component
multiply its scan-major profile by its reported spectrum at w. Pass those
vectors as `background` and `components` alongside the original channel
and picked intervals. The script checks 404 residual readings and four
group RMS values against a two-standard split to 1e-10 absolute tolerance.
It also repeats the timing with the merged engine (0.286 s, 100.22 MiB).

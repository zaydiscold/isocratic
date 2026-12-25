# Method development (iso.plan)

`iso.plan.call(op, params)` takes an operation name and one JSON value and gives one JSON value back,
or a refusal in words. The command line, agents, the browser and Python use it unchanged.

## Part 1: the planner of 1.0

"plan", "plan_match" and "plan_demo", ported from 1.0's plan.rs. Same shapes, same words, same bytes.

`sh tools/prove_plan.sh` asks every recorded call again and compares the whole line. 24 December 2026,
Blood 0.0.22, Mac arm64: **33 calls (6 refusals), 0 different.** The one cut-off line in the recording
(isocratic.main.2403.1.jsonl) holds no planner call.

All 10 tests of 1.0's tests/plan.rs are in engine/plan/plan_tests.blood with the same expected values.
One of them needs peaks found in the demo files. Finding peaks belongs to another package, so the
peaks 1.0 found are written into the test, and the test checks by SHA-256 that the files are the same.

## Part 2: what is new

The pass marks below were written before any of this part's code. A mark that is missed stays
written here, with what was got.

Sources:

| Short | What |
|---|---|
| R | The research notes of 24 December 2026, `beat/paid/REPORT.md`, sections 5 to 10 |
| Zhu | Zhu, Dolan, Snyder et al. 1996, https://doi.org/10.1016/S0021-9673(96)00721-2, Eq. 5: ln k = a + b/T |
| Euerby | Euerby, Scannapieco, Rieger, Molnar 2006, https://doi.org/10.1016/j.chroma.2006.04.073, Tables 2 to 6 |
| Schmidt | Schmidt and Molnar 2013, https://doi.org/10.1016/j.jpba.2013.01.032, Table 2 |
| Hanson | Hanson, Foster, Piccolo, Grinias 2024, https://doi.org/10.1016/j.jcoa.2024.100190, Eq. 3 and 5 |
| RepoRT | https://doi.org/10.1038/s41592-023-02143-z, the 17 sets measured at 30, 40 and 50 C |
| pH model | https://pubmed.ncbi.nlm.nih.gov/11873997/ and /21255784/: k = (k_HA + r k_A) / (1 + r), r = 10^(pH - pKa) |

The measured tables of Euerby, Schmidt and RepoRT stay outside this repository (no open licence for
the journal tables). `sh tools/prove_methods.sh` reads them from `$ISO_DATA`.

### Pass marks

**Transfer between columns, flows and delay volumes** (R section 5, Hanson)

1. Twice the bore at the same length gives 4 times the flow and the same dead time. Injection volume
   scales as d^2 L. 1100 uL at 2 mL/min is a delay of 0.55 min.
2. Simulated with 1.0's own gradient solver, on 1,000 random methods, columns, instruments and
   compounds: every time on the transferred method is s times the old one, s the ratio of the dead
   times, to within 1e-9 min. This holds with the hold or the delayed injection that the reply gives.
3. What cannot be worked out from these sources (another particle size) is said in words, not guessed.

**Gradient time by temperature** (R section 6, Zhu)

1. A constant k of 4 and a dead time of 1 min gives 5 min. Halfway in 1/T between k = 2 and k = 8 is
   k = 4 to within 1e-6.
2. Schmidt Table 2: from the four runs 1 to 4 (2.7 and 3.3 min, 54 and 66 C) predict run 0 (3.0 min,
   60 C) for all 8 compounds. Mean error at most 0.025 min, worst at most 0.06 min. The table gives
   no dead or delay time, so the mark must hold for every dead time from 0.1 to 0.4 min and every
   delay from 0.05 to 0.5 min. (The paper's own predictions: mean 0.014 min.)
3. RepoRT, same gradient at 30 and 50 C, predict 40 C. One gradient per temperature cannot say more
   than that. Over all sets together, median and 95th percentile of the error no worse than the
   plain middle of the two times.

**Solvent blends** (R section 7, Euerby)

1. The node runs are predicted back to within 1e-8 min. A total of 65% organic with half methanol is
   35% water, 32.5% methanol, 32.5% acetonitrile.
2. Which rule goes between blends is decided before the check tables are looked at: fit the blends 0,
   75 and 100%, predict the two 25% runs, take whichever of straight lines or a curve through three
   blends misses less. Its mean error there at most 0.10 min.
3. With all eight runs: Tables 3 and 4 each mean error at most 0.030 min and worst at most 0.08 min;
   Table 6 mean at most 0.05 min. No pair called resolved (1.5) that was measured below 1.5. Widths:
   middle error at most 10%. (The paper's own: 0.009, 0.007 and 0.011 min.)

**pH** (R section 8, pH model)

1. At pH = pKa with k = 2 and 8 the result is 5.
2. Made-up acids and bases with known answers, 3 pH values times 2 gradients: times at pH values in
   between within 0.02 min, and a pKa inside the range found within 0.05.
3. The stepwise solver this needs agrees with 1.0's exact one to within 1e-6 min.
4. Times that hardly move with pH claim no pKa. Two pH values are refused, naming the run to add.
5. No measured pH series with its training runs is known to us, so nothing here is checked against a
   laboratory. The replies say so.

**Three axes** (R section 8)

1. Every cell of a three-axis map equals the single prediction at that condition, and a slice equals
   the two-axis map. 2. A missing corner is refused, naming the runs to add. 3. Times 0.6 apart with
   both sigma 0.1 give a resolution of 1.5; a change of order gives a cell near zero, never smoothed.

**Robustness** (R section 9)

1. Six settings make 729 points. When only the high flow fails: 243 failures and flow ranked first.
2. The counts equal those of asking for each point on its own.

**Columns compared** (R section 10)

1. Maps [1.8, 1.4, 2] and [1.6, 1.7, missing] at 1.5 give pass, fail, unknown.
2. A column compared with its own copy gives its own map.

**Scouting and next experiment** (R sections B, 6 to 8)

1. From nothing: two gradient times 3 times apart, crossed with two temperatures 30 C apart and three
   blends or three pH values 0.6 apart, when those are wanted. 2 by 2 by 3 is 12 runs.
2. With one run missing, exactly that run is named. 3. A proposed run lies inside the ranges and is
   not one already made.

**Solvent and time of a sequence** (volume = flow times fraction, summed over time)

1. A worked example by hand is matched to within 1e-9 mL and min: each solvent, the total time, and
   the injection at which a bottle runs dry.

### What was got

24 December 2026, Blood 0.0.22, Mac arm64.

**Transfer.** 1 to 3 met: 1,000 random transfers agree within 1e-9 min (engine/plan/transfer_tests.blood).

**Temperature.** 1 and 2 met, 3 missed.

| Mark | Got |
|---|---|
| 1 | Both exact, in the tests |
| 2 | All 16 pairs of dead time (0.1 to 0.4) and delay (0.05 to 0.5): 8 of 8 compounds, mean 0.0021 to 0.0039 min, worst 0.0081 |
| 3 | **Missed.** 5,032 compounds: median 0.0080 min against 0.0070 for the plain middle; 95th percentile 0.0892 against 0.0895; mean 0.0198 against 0.0193; lower mean in 6 of 17 sets |

Mark 2 was missed at first. With a long dead time and delay the earliest compounds leave before the
gradient reaches them, and they were dropped, as 1.0 does. Their time is still known from temperature
alone, and a dropped early peak can hide an overlap, so a study now keeps them and says what it does
not know. The port of 1.0 is unchanged.

Mark 3 stays missed. With one gradient at each temperature, the two ways differ only in where 40 C
falls between 30 and 50: 0.516 of the way by 1/T, 0.5 by the plain middle. That is about a thousandth
of a minute here, which is the rounding of the data. No other rule was tried against these files.

**Robustness.** Both met. 729 points and 243 failures with flow ranked first when only the high flow
fails (engine/plan/robust_tests.blood). The counts and the worst value equal those of 27 points asked
one by one.

**Blends.** 1 and 2 met. 3 met except Table 4's mean.

| Mark | Got |
|---|---|
| 1 | Node runs given back within 1e-8 min; 35, 32.5, 32.5 |
| 2 | Straight lines 0.0315 min, the curve 0.0357: straight lines are the rule |
| 3, Table 3 | mean 0.0080 min, worst 0.013 (the paper: 0.009) |
| 3, Table 4 | **Missed.** mean 0.043 min, worst 0.050, against 0.030 and 0.08 (the paper: 0.007) |
| 3, Table 6 | mean 0.0135 min (the paper: 0.011) |
| 3, resolution | No pair called resolved that was measured below 1.5; all 14 printed pairs within 0.2 |
| 3, widths | middle error 1.5% |

On Table 4 all eight peaks come about 0.045 min early. The curve would give 0.028 there, but the rule
was fixed by the 25% runs before this table was looked at, so it stays. A study can ask for the curve
with `"between_blends": "curve"`.

Widths and resolution were first missed: middle width error 31%, resolutions about twice the measured
ones, one pair wrong. The model had only the column's broadening. What the tubing and detector add
does not depend on how long a compound is held, and variances of such broadenings add. Each study now
finds that constant part from its own measured widths, never from the check runs. This changed the
new tools only, not the port of 1.0.

**pH.** 1 to 5 met, all on made-up compounds.

| Mark | Got |
|---|---|
| 1 | 5 to within 1e-6 |
| 2 | Times at pH 4, 5.5 and 6 within 0.0006 min of a fine-step sum; pKa within 0.0004 |
| 3 | The piece by piece sum agrees with 1.0's exact answer within 1e-6 min |
| 4 | A compound that does not move claims no pKa; two pH values are refused naming the run |
| 5 | Every pH reply says it was never checked against measured data |

Those numbers are for compounds held exactly as the model assumes. With two runs at each setting the
bent model leads. On compounds with no bend it is off by up to 0.08 min between the gradients run,
and `other_model_min` is then the right one. That gap between the two is what the reply offers as a
measure of doubt; a third gradient at a setting lets the runs choose.

**Three axes.** 1 to 3 met: 27 cells equal 27 single predictions and a slice equals the two axis map;
a missing corner is refused by name; 1.5 exactly; a map through a change of order reaches nought.

**Columns compared.** 1 and 2 met.

**Scouting and next experiment.** 1 to 3 met.

**Solvent and time.** Met: 215 min, 123.7 mL of A, 91.3 mL of B, and a 100 mL bottle of A dry in the
tenth injection (engine/plan/budget_tests.blood has the working).

**Damaged questions.** Some 80,000 questions made by damaging the examples and recorded calls, over
every operation: no crash and no hang. One reply held a non-number (a dead time of 1e-300 min); a
study now refuses a dead time under 0.0001 min.

## Shapes

The operations: `plan`, `plan_match` and `plan_demo` as in 1.0; new are `plan_transfer`, `plan_at`,
`plan_map`, `plan_robust`, `plan_columns`, `plan_next` and `plan_budget`.

Every new operation takes one object and refuses a key it does not know. `null` means not given.
Times are minutes, gradients are `[[minutes, percent strong solvent], ...]` as set at the pump.
To try one: `blood build plan_try.main -o bin/plan && bin/plan <operation> question.json`.

### plan_transfer: the same method on another column, flow or instrument

```
{ "method": {"flow_ml_min", "program", "injection_ul"?, "dead_min"?},
  "from":   {"length_mm", "id_mm", "dwell_ml", "particle_um"?, "porosity"?},
  "to":     {the same},
  "flow_ml_min"?: the new flow, if not the one that keeps the solvent's speed,
  "peaks"?: [{"name", "at_min"}] }
```

Reply: `method` (flow, program, `inject_after_min`, injection, dead time), `time_factor` s,
`volume_ratio`, `dwell_min_old`, `dwell_min_new`, `dead_min_old`?, `peaks`? (times times s),
`resolution_factor` (square root of the length ratio; null when the particle or the speed changes)
and `notes`. The dead time is the measured one when given, else worked out from `porosity`.

Example:

```json
{"method":{"flow_ml_min":1.0,"program":[[0,5],[20,95]],"injection_ul":10,"dead_min":1.55},
 "from":{"length_mm":150,"id_mm":4.6,"particle_um":5,"dwell_ml":1.1},
 "to":{"length_mm":100,"id_mm":2.1,"particle_um":5,"dwell_ml":0.35},
 "peaks":[{"name":"main","at_min":9.3}]}
```

gives flow 0.208 mL/min, program `[[0,5],[13.33,95]]`, inject 0.946 min after the gradient starts,
1.39 uL, the peak at 6.2 min, and 0.82 times the resolution.

### A study: what the runs showed

Every operation below reads the same object.

```
{ "runs": [{"name", "program", "temp_c"?, "blend_pct"?, "ph"?}],
  "compounds": [{"name", "at_min": [one per run, or null], "width_half_min"?: [the same], "pka"?}],
  "dead_min", "dwell_min", "flow_ml_min"?: of the runs, "goal"?: resolution wanted, 1.5 if not given,
  "between_blends"?: "straight" (if not given) or "curve" }
```

`blend_pct` is for two strong solvents mixed: the part of the second (C) in the two together (B and
C), in percent. The `program` gives B and C together against the weak solvent A. Between two blends
ln k follows a straight line; with `curve`, a curve through the three nearest blends.

Widths, when given, set each compound's plate number and the constant part that the tubing and
detector add.

With `ph`, each compound is taken as one acid or base step: k = (k_HA + r k_A) / (1 + r),
r = 10^(pH - pKa). That needs three pH values, or two and every compound's `pka`. The pKa is read
where the compound leaves; what the step misses at the run pH values is carried between them, so the
runs come back. Where no pKa explains the times (they hardly move, or do not follow one step) ln k
goes on straight lines between the pH values, and the compound's notes say which. `compounds` gives
each `pka` or null. Compounds with two steps are not modelled.

A factor (`temp_c`, `blend_pct`, `ph`) is given in every run or in none. Each setting of the factors needs two different
gradients; a missing one is refused by name. One gradient at each of two or more temperatures is also
taken: then only that gradient can be predicted, and `dead_min` and `dwell_min` may be left out. The
dwell time is never guessed.

A compound that left before the gradient reached it at some settings borrows its answer to the
solvent from the others, and its notes say so. If it did so everywhere, its time holds only while it
would still leave first; elsewhere `outside` names it.

### plan_at: one condition

```
{ "study": {..},
  "at"?: {"gradient_min"?, "start"?, "end"?, "program"?, "temp_c"?, "blend_pct"?, "ph"?, "flow_ml_min"?, "dwell_min"?} }
```

`dwell_min` is the delay at the flow the runs were made at; with another flow it is scaled, as the
dead time is. What is not given: the middle temperature and blend, the middle pH run, the lowest start, the highest end, and the geometric mean
of the shortest and longest gradient.

Reply: `condition` (everything filled in), `peaks` in order (`at_min`, `name`, `width_half_min`,
`other_model_min`), `resolution` (the smallest, by the worse of the two models),
`other_model_resolution`, `pair`, `last_min`, `inside` and `outside` (in words, what goes beyond the
runs), `compounds` (notes on each), `goal`, `model`, `notes`. With blends, `condition.mix` gives the
part of A, B and C `at_start` and `at_end`.

Example (the study of the next section, `"at": {"temp_c": 40, "gradient_min": 20}`):

```json
{"condition":{"temp_c":40.0,"start":5.0,"end":95.0,"gradient_min":20.0,"program":[[0.0,5.0],[20.0,95.0]]},
 "peaks":[{"name":"acid","at_min":8.881,"width_half_min":0.068,"other_model_min":8.923},
          {"name":"imp","at_min":10.312,"width_half_min":0.054,"other_model_min":10.341},
          {"name":"main","at_min":10.566,"width_half_min":0.059,"other_model_min":10.597}],
 "resolution":2.643,"other_model_resolution":2.659,"pair":["imp","main"],"last_min":10.597,
 "inside":true,"outside":[],"goal":1.5,"model":"bent"}
```

### plan_map: a map over one to three settings

```
{ "study": {..},
  "axes": [{"of", "values": [..]} or {"of", "from", "to", "steps"}],
  "at"?: what the axes do not move }
```

`of` is one of `gradient_min`, `start`, `end`, `temp_c`, `blend_pct`, `ph`, `flow_ml_min`. One to three axes, at most
100,000 cells. The first axis moves fastest in every list: cell `i + size0 * (j + size1 * k)`. A slice
is the same map with one setting held in `at`.

Reply: `axes`, `names` (what the numbers in `pair` point at), and per cell `resolution`, `pair`,
`last_min` and `words`: `safe` (passes here and next door), `maybe`, `no`, `beyond` (outside the
runs, a guess), `none` (something does not come out). Then `best`, `fastest` and `teaches_most` (where
the two models disagree most, so the next run is worth most there), each a `plan_at` reply or null.

Example:

```json
{"study":{"dead_min":1.0,"dwell_min":0.8,
  "runs":[{"name":"10 min at 30 C","program":[[0,5],[10,95]],"temp_c":30},
          {"name":"30 min at 30 C","program":[[0,5],[30,95]],"temp_c":30},
          {"name":"10 min at 50 C","program":[[0,5],[10,95]],"temp_c":50},
          {"name":"30 min at 50 C","program":[[0,5],[30,95]],"temp_c":50}],
  "compounds":[{"name":"acid","at_min":[6.375,11.635,6.001,10.573]},
               {"name":"main","at_min":[7.115,14.448,6.683,13.167]},
               {"name":"imp","at_min":[6.795,13.875,6.578,13.227]}]},
 "axes":[{"of":"gradient_min","values":[10,20,30]},{"of":"temp_c","values":[30,40,50]}]}
```

gives `resolution` [5.07, 4.87, 4.29, 3.35, 2.64, 1.84, 1.66, 0.45, 0.45] and `words` three times
`safe`, four times `maybe`, twice `no`. In the last cell `main` and `imp` have changed places.

### Blends: a worked example

```json
{"study":{"dead_min":1.0,"dwell_min":0.8,
  "runs":[{"name":"10 min, 0% C","program":[[0,5],[10,95]],"blend_pct":0},
          {"name":"30 min, 0% C","program":[[0,5],[30,95]],"blend_pct":0},
          {"name":"10 min, 100% C","program":[[0,5],[10,95]],"blend_pct":100},
          {"name":"30 min, 100% C","program":[[0,5],[30,95]],"blend_pct":100}],
  "compounds":[{"name":"acid","at_min":[6.182,11.084,6.576,12.556]},
               {"name":"main","at_min":[6.892,13.786,6.979,14.18]},
               {"name":"imp","at_min":[6.683,13.541,7.276,15.42]}]},
 "at":{"blend_pct":50,"end":65,"gradient_min":20}}
```

`plan_at` gives, at the end of the gradient, 35% A, 32.5% B and 32.5% C; `acid` at 11.87, `main` at
13.99 and `imp` at 14.52 min; resolution 3.89 between `main` and `imp`.

### pH: a worked example

Six runs: gradients of 10 and 30 min from 5 to 95% at pH 3, 5 and 7, dead time 1 min, delay 0.8 min.
Times in run order (both gradients at pH 3, then 5, then 7):
`acid` [6.414, 11.464, 4.975, 8.031, 4.502, 6.913], `base` [6.223, 11.324, 6.785, 12.695, 8.511, 16.855], `neutral` [7.359, 13.906, 7.359, 13.906, 7.359, 13.906].
`"at": {"ph": 4.5, "gradient_min": 20}` gives `acid` 7.554, `base` 9.388, `neutral` 10.916 min
(a fine-step sum of the made compounds: 7.555, 9.388, 10.917), pKa 4.20 for `acid`, 5.80 for `base`,
none for `neutral`.

### plan_robust: is the chosen setting safe

```
{ "study": {..},
  "at"?: as in plan_at,
  "tolerances": {"gradient_min"?, "start"?, "end"?, "temp_c"?, "blend_pct"?, "ph"?, "flow_ml_min"?, "dwell_min"?} }
```

Each tolerance is a plus or minus. Every setting is tried low, as set and high, in every combination:
six of them make 729 points. A tolerance that leads to a setting that cannot be made is refused.

Reply: `verdict` (`robust`, `robust, partly outside the runs`, `not robust`, `fails as set`),
`points`, `valid`, `invalid` (something does not come out), `failures` (below `goal`), `outside`,
`worst` (`resolution`, `pair`, `settings`, `condition`), `factors` with the one the failures follow
most first (`of`, `nominal`, `tolerance`, the part failing at `fail_low`, `fail_as_set`, `fail_high`,
`swing` between them, and `largest_shift_min` when it alone is off), `nominal` (a `plan_at` reply),
`compounds`, `model`, `notes`.

Example: the study above with `"goal": 2.0` and `"flow_ml_min": 1.0`,

```json
{"at":{"gradient_min":20,"temp_c":38},
 "tolerances":{"gradient_min":2,"temp_c":5,"flow_ml_min":0.1,"start":2,"end":2,"dwell_min":0.2}}
```

gives 129 failures of 729, `not robust`. The worst is 1.53 between `imp` and `main`. Temperature is
first: nothing fails from it at 33 or 38 C, 53% of the settings fail at 43 C.

### plan_columns: the same compounds on several columns

```
{ "columns": [{"name", "study": {..}}, ..], "axes": as in plan_map, "at"?, "goal"? }
```

Each column has its own runs and its own study: nothing about one column is worked out from another.
`goal` when not given is the strictest one among the studies. A setting that no axis moves and `at`
does not give must mean the same for every column, or it is refused and named.

Reply: `axes`, `words` per cell (`pass` when every column passes, `fail` when any fails, `unknown`
otherwise: outside a column's runs, or nothing comes out), `resolution` (the lowest over the columns,
null where one is missing), `passing`, `best` (`settings`, `resolution`, and each column's `plan_at`
reply there; null when nothing passes), `columns` (`name`, `words`, `resolution`, `pair`, `compounds`,
`notes`), `notes` (among them each compound one column's study lacks).

Example: two columns, the temperature example of plan_map as `C18` and the same study as `copy`, give
`resolution` equal to that map and `words` `pass` in its first seven cells, `fail` in the last two.

### plan_next: what to run next

```
{ "study"?: the runs made so far, with compounds once they are identified,
  "temp_c"?: [values] or false, "blend_pct"?: true or [values], "ph"?: the middle value or [values],
  "gradient_min"?: the short one, or [short, long], "start"?, "end"?, "dead_min"? }
```

Reply: `design` (`scouting` with nothing run, `complete the set`, `measured` when the runs are all
there but no times are given, `teaches most` or `confirm` with a whole study), `runs` ready to put
into a study, `why`, `made`, `notes`.

With nothing run the design is two gradients, the long one three times the short, at 30 and 60 C,
crossed with 0, 50 and 100% blend or three pH values 0.6 apart when asked for. Without
`gradient_min` the short gradient is ten dead times; that factor of ten is a rule of thumb, not from
the sources.

Example: `{"dead_min": 1, "ph": 4}` gives 12 runs, the first `"10 min, 30 C, pH 3.4"`:

```json
{"name":"10 min, 30 C, pH 3.4","program":[[0,5],[10,95]],"temp_c":30,"ph":3.4}
```

The study of the plan_map example gives `teaches most`: `17.3 min, 30 C`, where the two models
disagree by 0.046 min for `acid`.

### plan_budget: solvent and time of a sequence

```
{ "flow_ml_min"?, "program"?, "blend_pct"?, "return_min"?: 0, "dwell_min"?: 0,
  "equilibration_min"?, or "equilibration_volumes"?: 10 with "column"? or "dead_min"?,
  "column"?: {"length_mm", "id_mm", "porosity"},
  "sequence": [{"name", "count", "program"?, "flow_ml_min"?, "blend_pct"?}],
  "bottles"?: {"A"?: mL, "B"?, "C"?} }
```

A line's own `program`, `flow_ml_min` and `blend_pct` come before the sequence's. Before each
injection the pump goes from where the last run ended to where this one starts (`return_min`), then
equilibrates there. Without `equilibration_min` that is the delay volume plus ten column volumes of
the starting mixture, a rule of thumb; `porosity` has no default.

Reply: `injections`, `minutes`, `solvent_ml` (`A`, `B`, and `C` when a blend is used), `total_ml`,
`lines` (each line's minutes and solvent), `bottles` (`need_ml`, `have_ml`, and `runs_out`:
`injection`, `name`, `after_min` when that injection starts, or null), `notes`. Nothing is added for
priming, purging or washing the seals.

Example:

```json
{"flow_ml_min":1,"program":[[0,5],[10,95],[12,95]],"return_min":1,"equilibration_min":5,
 "sequence":[{"name":"blank","count":2},{"name":"sample","count":10}],"bottles":{"A":100,"B":100}}
```

gives 12 injections, 215 min, 123.7 mL of A and 91.3 mL of B; A runs out during injection 10, a
`sample`, which starts after 161 min.

For the optional pressure and dispersion screen see [plan_pressure](backgrounds.md#k3-plan_pressure).

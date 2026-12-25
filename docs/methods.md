# Methods

What Isocratic computes and where each formula comes from. Times are in minutes, areas in signal units times seconds. The code is in `crates/core/src`.

## Finding peaks (`integrate.rs`)

Everything below is measured from the run itself. A setting is only needed to overrule it.

**Stray readings.** One or two readings more than 12 times further from their neighbours than those are from each other are no peak, since even a very sharp peak lifts the readings beside it. The line between the neighbours is used instead. A signal that jumps away, stays level for a short while and jumps back has dropped out: a curve across the gap is used, and a peak above it says that its area is partly a guess. Notes give the places. The trace itself is not changed. Too many of them are taken as the nature of the data and left alone: more than three in a short run, more than one for every 250 readings in a long one, and never more than 20.

1. **Peak width.** The run is searched once with a guess, the widths of the clear peaks are measured, and the search repeats with a width just under the narrow ones until it stops changing. Under a constant solvent peaks widen with time. When time explains most of the difference in width, the run is searched in stretches, each with a window twice as wide as the one before.
2. **Smoothing.** The trace is smoothed with a quadratic Savitzky-Golay filter [1] as wide as the narrowest peak. The filter also gives the slope at every point.
3. **Noise and wander.** Noise is estimated from second differences, which drift and peaks hardly affect. Slow wander is measured over the length of a peak. Both use only the calm parts of the trace, and what is calm depends on where the peaks are. So the engine starts strict, sets the tallest peaks aside, measures again, and goes on until nothing new turns up. It stops earlier when what is left are many small bumps, a tiny share of the tall peaks, that cover a quarter of the run: looking closer would only turn the baseline into peaks. A trace in whole numbers is taken to be at least as noisy as its rounding.
4. **Course of the baseline.** A smooth curve through the middle level of the calm stretches, as stiff as the trace allows. The first guess at it removes everything as narrow as a peak (a morphological opening). Near both ends of the run, where the opening would mistake a steady climb for a peak, it follows the usual slope there, the median of the slopes between all pairs of points [8].
5. **Peaks.** With that course taken out, a peak starts where the slope stays above a threshold and ends where it settles. The threshold is four times the noise of the slope, or three times what the calm parts show, whichever is larger. A peak has to stand clear of the noise (ten standard deviations) and of the wander. When a detector reads so fast that the smoothing window has more points than anyone needs, less of the noise counts: such a trace is noisier from point to point, not blinder.
6. **A peak goes up and comes down again.** Where the baseline itself moves under a candidate, its sides must be steeper than the ground at both feet, one upwards and one downwards. That is what keeps solvent steps from being reported as peaks.
7. **Broad and narrow company.** A pass three times wider finds broad humps and long tails. Two finer passes look for narrow peaks on the side of tall ones.
8. **A crowd of specks.** A blank gradient or a wandering detector can leave dozens of bumps that pass every test above. When at least eight peaks, and a quarter of all, stand less than three times above the noise, those are left out and the noise is measured again without them. Three is where a peak counts as detected [5]. The same goes for a run with at least twenty peaks of which half stand less than four and a half times above the noise, unless they tower over the scatter from point to point: there, bumps of the usual height go too. A note says how many went. Fewer than that are left in, because then they are mostly real, but one below three times the noise carries a warning. A smallest height or slope of your own turns this off.
9. **A width set too small.** When you set a peak width under nine tenths of what the run itself shows, the search also tries wider ones, so that a wide peak is not missed or measured by one of its ripples.

The peak type shows how each side ends: `B` on the baseline, `V` at a valley, `T` on the tail of a larger peak. So a small peak that rides on a tail is `TT`. `MM` is set by hand, `Fit` separated by fitting.

### A baseline that swings, ripples or gets rough

- **A slow wave**, as from a room that warms and cools. It is recognised when highs and lows take turns in even steps and by a similar height through at least three quarters of the run, and stand ten times above the noise. The wave is taken out, the run is searched again, and each peak is measured from the wave beside it. The crests are not counted. A note gives the time from crest to crest and the height. A slope of your own turns this off.
- **A fast ripple**, as from pump strokes. At least twelve crests of like height, evenly spaced from the first minutes to the last with no level ground between them, are left out. A note says so, and a peak whose area the ripple could change by more than 2% says how much.
- **A rough stretch.** Where one part of a run is more than twice as noisy as the rest, a bump there has to stand clear of the noise of that part.

### Dips

What goes below the baseline is not measured unless you ask. A note names the places and the depth of dips that are deeper than 1% of the tallest peak. For a refractive index detector or indirect UV, choose **Count dips** under Method, or `--dips` on the command line. Each dip is then folded up about its own baseline and measured like any other peak. Height and area are given as positive numbers, and a note says how many dips were counted.

The way back up from a dip looks like the front of a peak. Where a peak would start or end in a dip, the search is repeated with the dips folded up, and they are left out of what it finds.

## Drawing the baseline and measuring the area

Peaks that touch share one straight baseline and are cut at the lowest point between them. Where the trace dips below that line, the line breaks there. Under a short stretch of a bent baseline the line follows the bend, and when straight or bent would change the area by more than 5%, the peak says so.

**Small peaks on a tail.** A cut at the valley gives a small peak on the tail of a large one all of the tail beneath it, often more than its own area. So with merged peaks on automatic, and no slope of your own, the small one is measured from the tail.

- It has to hold less than a fifth of what the larger one does, by height times width, and to stand at least three widths behind it.
- The tail is drawn through the trace on both sides of the small peak as an exponential, or one whose rate changes. When neither runs through both sides as well as the noise allows, a plain curve is tried.
- The feet move outwards until the area changes by less than 2%. When that is never reached, the best tail found is used and the peak warns that its area may be off.
- The tail below counts for the larger peak. Where the trace goes on falling behind the last small peak, the tail of the larger one is followed to the ground.
- Where next to nothing of the tail lies under the small peak, the cut stays.

A note names every peak measured this way.

**A level bridge.** Two forms that turn into each other on the column leave a level stretch between their peaks. When it stands at 1 to 30% of the lower peak's height, and the trace outside the pair is far lower, it is split in the middle. Both peaks say so and give its height.

**Feet that slide.** On a slope that is not its own, the feet of a peak can end up far down the hill. Where the trace on both sides lies on one smooth curve and that changes the area by 3% or more, the peak is measured from that curve. A slow tail of the peak itself is recognised by its shape and stays with it.

Each end of the line rests on the quiet trace outside the peak, as far out as that stays in line, because an average over many points is steadier than one.

For heights, borders and areas the trace is smoothed again, point by point. A wide window averages the noise away on flat ground but rounds off a steep front. So every point takes the widest window that agrees with all the narrower ones within four standard deviations (Lepski's method [9]).

## Merged peaks (`fit.rs`)

Each peak in a merged group becomes an exponentially modified Gaussian [2], a Gaussian with an exponential tail. All peaks in the group and a straight baseline are solved together by least squares (Levenberg-Marquardt). Neighbours are gently pulled towards the same shape, as peaks of one run have. The function needs a scaled error function, computed with the coefficients of the Cephes library by Stephen L. Moshier.

- **Automatic**, the default: a group is fitted when a valley is higher than 15% of a peak beside it, or when a side shows a shoulder. Deeper valleys are cut.
- **Always cut** and **always fit** overrule that.

A fit is used only when what it leaves unexplained is below 1.3 times the noise, or below 3% of the smallest peak's height, and when no curve is over three times as wide as another. Otherwise the group is cut. The warning stands on the peaks on both sides of a shallow valley. Beside a deep one it stands on a peak whose neighbour holds more than 5% of its area. When the curves miss the trace by more than 1% of the smallest peak, the peaks say so.

**Hidden peaks.** The logarithm of a single peak, tailing or not, only ever bends downwards. Between two peaks it bends upwards. So a side that bends upwards by more than the noise and the baseline can explain is marked as a shoulder. It gets a peak of its own when an extra curve there halves what is left unexplained and is about as wide as the main peak (at most 1.4 times wider or narrower). A much wider curve describes a slow tail. Then the shoulder is only named in a warning, with its height.

**Riders on a bad tail.** A small peak can be much narrower than the tall one whose tail it sits on. It gets its own curve when the curves then explain the trace down to its noise and a single curve misses it by more than ten times that. A second curve much *wider* than the first is still refused, because that is how a slow tail looks. In 600 simulated runs this raised the riders measured from 283 to 415. 600 lone peaks with tails of three kinds stayed whole.

## Which peak is which (`identify.rs`)

Each compound takes the nearest peak in its time window. The closest pair goes first and a peak is used once.

When a run came out early or late, the windows move along, all by the same time (as after a change in dead volume) or all by the same proportion (as after a change in flow), by at most three windows. It takes agreement: at least two compounds have to sit better, one of them by gaining a peak three times larger, none may lose such a peak, and those that sit better must outnumber those that sit worse by more than two to one. The run then carries a note. `fixed_windows` turns this off.

A peak that is much larger than the chosen one in the same window, or a chosen peak 30% wider than in the standards, gets a flag.

## Warnings

A warning means that the number beside it may be wrong for a reason the engine can see: a cut at a shallow valley, a fit that failed, a shoulder, a baseline that bends or starts in a dip, a flat top from a saturated detector, a level bridge to a neighbour, less than three times the noise, too few points, missing points, a peak cut off by the end of the run, or one more than twelve times as wide as its neighbours. A run gets a note when it ends on a rising trace, has no quiet stretch, stands high above its baseline where no peak was found, or was rounded too coarsely for its smallest peaks. No warning does not mean no error: see the weak spots in [accuracy.md](accuracy.md).

**Flat tops** are found in two ways. A top that is longer and flatter than a round one can be is one. So is the same highest reading many times in a row, more often than a round top in whole numbers would give. Noise does not do that, so a detector at its limit is recognised in a noisy trace too, and when that limit is low.

**A slow front or tail** looks like drift, and drift is what a peak is measured from. But drift does not level out. Where the trace keeps falling beyond one end of a peak, ever more slowly, and then stays level, the peak says for how long, and by how much its area would grow if that is its own. This is said from 3% on. The area itself is not changed.

## What we tried and dropped

- **Skimming small peaks off a tail with a tangent.** USP prefers it for riders. On riders of known area our skim came out typically 58% too small and the plain cut 19% off. The tail is drawn as an exponential now, as described above, and not as a straight tangent.
- **Cutting a failed group at its deepest valley and fitting the parts.** The areas got no better.
- **An error bar on every area.** Ours should have held the truth in 95% of the peaks and held it in 88%, so it is not shown.
- **Following the slope of the whole run everywhere in the baseline**, and not only in the first guess. Better on simulated drift, worse on real files.

## Peak measurements

| Measure | Formula | Source |
|---|---|---|
| Plates | N = 5.54 (t / W½)² | USP ⟨621⟩, Ph. Eur. 2.2.46 [3, 4] |
| Tailing (symmetry) | W₀.₀₅ / 2f, at 5% of height. Accepted from 0.8 to 1.8 unless the method says otherwise | [3, 4] |
| Resolution | 1.18 (t₂ - t₁) / (W½₁ + W½₂) | [3, 4] |
| Signal to noise | 2H / h, h being the peak-to-peak noise | [3, 4] |
| Asymmetry | back over front at 10% of height | common practice |
| Retention factor | (t - t₀) / t₀ | [3] |

The void time t₀ is not measured from the run. Give it with `--void` or `void_min` in a method (`isocratic help project`); without it retention factors are left empty. The fixed and moving time-window rules are set by `fixed_windows`; see [agents.md](agents.md#every-field-of-a-project) for every project field and default.

Ph. Eur. asks for the noise to be measured over 20 widths at half height, and permits 5 when there is no room [4]. Isocratic takes the nearest quiet stretch of 20 widths, then 10, 5, 3 and 2, and shows which one it used. Where a detector writes whole numbers and the noise is smaller than one of them, points are first averaged by 5, 15 or 45. Below 5, treat the figure as a rough guide. USP takes the noise from a blank injection. Isocratic takes it from the run itself.

## Calibration (`calibrate.rs`)

Weighted least squares with a straight line, a line through zero or a quadratic, weighted by 1, 1/x or 1/x². A curve needs at least one more level than it has terms, except for one point, which draws a line through zero and a single level. Preparations, bracketing, impurities and content uniformity are in [sums.md](sums.md). Amounts outside the range of the standards are marked. With an internal standard, the response is the ratio to its area. Its amount is given in every run, or in none when it is always the same. A run that lacks it while others have it gets no amount. A standard with amount 0 is left off the curve where the calculation divides by the amount, and a note says so.

**Units do not mix.** An area in AU is a thousandth of the same one in mAU. A run in another unit than the first standard (or the first run, where there is no standard) gets no compounds and no amounts, and a failed check that says why. This works for AU, V, A and RIU with their usual prefixes. A unit that is not among these is let through.

**A copy is no check.** When a check holds exactly the same data as a standard, point for point, it agrees with it whatever the instrument did. That counts as a failed check, and every sample is marked for a look.

Detection limit 3.3σ/S and quantitation limit 10σ/S, with S the slope and σ the residual standard deviation of the regression, as described in ICH Q2(R2), section 3.2.3.3 [5]. With weighting, σ is taken at the lowest standard. The guideline asks for such estimates to be confirmed with samples near the limit, and so do we.

## How steady a result is (`steady.rs`)

Each peak is measured again with other peak widths, and each amount with other reasonable choices. How that works, how often it is wrong and what it cannot see: [steady.md](steady.md).

## Records

Each source file is stored with the SHA-256 of its exact bytes. Each entry in the audit trail holds the hash of the one before it, so changing or reordering entries breaks the chain. Each save adds an entry with a hash of everything that can change a result: the method, and each run's role, amount, preparation, hand edits, left-out standards and fingerprint. A project must end with a save that matches what is in it. That also catches entries cut from the end, which a chain alone cannot show.

A project that fails is still opened, with a warning, and the problem goes into its trail, so saving it again does not make it look clean. The same goes for one whose trail was taken out altogether.

**What this cannot do.** Someone who writes a program for it can rebuild the whole chain, and an older copy of a project still looks sound, because it was. Names in the trail are typed in, not proven. This detects accidents and casual edits. It is not an electronic signature.

## File formats

| Format | What is read | Notes |
|---|---|---|
| AIA/ANDI `.cdf` (ASTM E1947) [6] | Trace, sample details, stored peak table | netCDF classic and 64-bit offset. Times in seconds or minutes, as the file states |
| Agilent `.ch` | One detector signal per file, layouts 30, 81, 130, 179 and 181 | ChemStation, OpenLab and MassHunter GC. Signals of one injection join into one run |
| Agilent ChemStation `.D` | Every `.ch` inside and the spectra in `.uv`, with `Report.TXT` or `Result.xml` | The report's areas appear beside ours. Spectra: see [spectra.md](spectra.md) |
| Agilent OpenLab `.dx`, `.rslt`, `.sirslt` | Every detector trace inside, and the spectra | See [spectra.md](spectra.md). A note names mass spectra and instrument traces that are not read |
| Shimadzu LabSolutions `.lcd`, `.gcd` | Every chromatogram, the spectra of a diode array, sample details | See [spectra.md](spectra.md). Mass spectra are named in a note |
| Waters MassLynx `.raw` folder | Every detector trace, the spectra of a diode array, sample details | Absorbance in mAU. Mass spectra and instrument traces are named in a note |
| Chromeleon 7 `.cmbx` | Every signal of the injection you choose | The unit of a signal is not read |
| UNICORN 6 and 7 result `.zip` and text | Every curve, fractions, injection, UNICORN's own peaks | Counted in ml from the injection |
| LabSolutions, Chromeleon, Empower and EZChrom text | Traces, sample details, and the peak table where LabSolutions prints one | Decimal point or comma |
| DataApex Clarity `.prm` | Every detector trace, the spectra of a diode array, sample details | Older layouts are refused by name. Pressure and the like are named in a note |
| mzML | Every chromatogram, or the total ion current put together from the spectra | Spectra are not shown |
| Excel `.xlsx`, `.xlsm` | One run for each sheet with columns of time and signal | Hidden sheets are not read |
| CSV and text | Time, then one or more signals | Commas, semicolons or tabs. A file that does not say whether its times are minutes or seconds gets a note |

How each one was worked out and tested: [readers.md](readers.md).

A run is counted along one axis: minutes, or millilitres, microlitres or column volumes where the file says so. Everything that has a length follows that unit: retention, width, windows, noise. Areas are signal times seconds for runs in minutes, as every program gives them, and signal times ml for runs in ml. A method belongs to the axis of its first standard, or of its first run where there is no standard. A run on another axis, or in another unit of signal, gets peaks with automatic settings, no compounds, and a failed check that says why.

Times that are even, give or take the rounding in the file, keep their readings as they are. Rounding goes up and down from one time to the next. A pace that changes smoothly does not: it adds up over the width of a peak and would change its area by as much. So the times are also compared over 8 and 24 steps, and where they run away, the trace is drawn onto an even grid with straight lines between the readings. The grid follows the finer steps in the file, with at most four times as many points. Uneven volumes are put on an even grid too: the grid step is the one at which the first half of the volume was recorded, and each new point is the mean of the trace around it, so areas stay as they were. Missing points are bridged with a straight line, and peaks above such a stretch carry a warning.

## Sources

1. A. Savitzky, M. J. E. Golay, *Anal. Chem.* 1964, 36, 1627. [doi](https://doi.org/10.1021/ac60214a047)
2. E. Grushka, *Anal. Chem.* 1972, 44, 1733. [doi](https://doi.org/10.1021/ac60319a011)
3. USP ⟨621⟩ Chromatography, [harmonised text, November 2021](https://www.usp.org/sites/default/files/usp/document/harmonization/gen-chapter/harmonization-november-2021-m99380.pdf)
4. EDQM, [Ph. Eur. 2.2.46 Chromatographic separation techniques, 11th edition](https://www.edqm.eu/en/-/general-chapter-2.2.46.-chromatographic-separation-techniques-now-published-in-ph.-eur.-11th-edition)
5. ICH, [Q2(R2) Validation of analytical procedures](https://database.ich.org/sites/default/files/ICH_Q2(R2)_Guideline_2023_1130_ErrorCorrection_2025.pdf), 2023, with the corrections of 2025
6. ASTM, [E1947 Analytical Data Interchange Protocol for Chromatographic Data](https://store.astm.org/e1947-98r22.html)
7. The other peak shape in the accuracy test: R. D. B. Fraser, E. Suzuki, *Anal. Chem.* 1969, 41, 37. [doi](https://doi.org/10.1021/ac60270a007)

8. P. K. Sen, *J. Am. Stat. Assoc.* 1968, 63, 1379. [doi](https://doi.org/10.1080/01621459.1968.10480934)
9. O. V. Lepskii, *Theory Probab. Appl.* 1991, 35, 454. [doi](https://doi.org/10.1137/1135065)

Pages 3 to 6 were read on 22 December 2026.

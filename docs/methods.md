# Methods

What Isocratic computes and where each formula comes from. Times are in minutes, areas in signal units times seconds. The code is in `crates/core/src`.

## Finding peaks (`integrate.rs`)

Everything below is measured from the run itself. A setting is only needed to overrule it.

**Stray readings.** A single reading more than 12 times further from its neighbours than they are from each other is no peak, since even a very sharp peak lifts the readings beside it. The line between its neighbours is used instead, and a note gives its time and value. The trace itself is not changed. More than three of these in a run are taken as the nature of the data and left alone.

1. **Peak width.** The run is searched once with a guess, the widths of the clear peaks are measured, and the search repeats with a width just under the narrow ones until it stops changing. Under a constant solvent peaks widen with time. When time explains most of the difference in width, the run is searched in stretches, each with a window twice as wide as the one before.
2. **Smoothing.** The trace is smoothed with a quadratic Savitzky-Golay filter [1] as wide as the narrowest peak. The filter also gives the slope at every point.
3. **Noise and wander.** Noise is estimated from second differences, which drift and peaks hardly affect. Slow wander is measured over the length of a peak. Both use only the calm parts of the trace, and what is calm depends on where the peaks are. So the engine starts strict, sets the tallest peaks aside, measures again, and goes on until nothing new turns up. It stops earlier when what is left are many small bumps, a tiny share of the tall peaks, that cover a quarter of the run: looking closer would only turn the baseline into peaks. A trace in whole numbers is taken to be at least as noisy as its rounding.
4. **Course of the baseline.** A smooth curve through the middle level of the calm stretches, as stiff as the trace allows. The first guess at it removes everything as narrow as a peak (a morphological opening). Near both ends of the run, where the opening would mistake a steady climb for a peak, it follows the usual slope there, the median of the slopes between all pairs of points [8].
5. **Peaks.** With that course taken out, a peak starts where the slope stays above a threshold and ends where it settles. The threshold is four times the noise of the slope, or three times what the calm parts show, whichever is larger. A peak has to stand clear of the noise (ten standard deviations) and of the wander.
6. **A peak goes up and comes down again.** Where the baseline itself moves under a candidate, its sides must be steeper than the ground at both feet, one upwards and one downwards. That is what keeps solvent steps from being reported as peaks.
7. **Broad and narrow company.** A pass three times wider finds broad humps and long tails. Two finer passes look for narrow peaks on the side of tall ones.
8. **A crowd of specks.** A blank gradient or a wandering detector can leave dozens of bumps that pass every test above. When at least eight peaks, and a quarter of all, stand less than three times above the noise, those are left out and the noise is measured again without them. Three is where a peak counts as detected [5]. A note says how many went. Fewer than that are left in, because then they are mostly real. A smallest height or slope of your own turns this off.
9. **A width set too small.** When you set a peak width under nine tenths of what the run itself shows, the search also tries wider ones, so that a wide peak is not missed or measured by one of its ripples.

The peak type shows how each side ends: `B` on the baseline, `V` at a valley, `MM` set by hand, `Fit` separated by fitting.

## Drawing the baseline and measuring the area

Peaks that touch share one straight baseline and are cut at the lowest point between them. Where the trace dips below that line, the line breaks there. Under a short stretch of a bent baseline the line follows the bend, and when straight or bent would change the area by more than 5%, the peak says so.

Each end of the line rests on the quiet trace outside the peak, as far out as that stays in line, because an average over many points is steadier than one.

For heights, borders and areas the trace is smoothed again, point by point. A wide window averages the noise away on flat ground but rounds off a steep front. So every point takes the widest window that agrees with all the narrower ones within four standard deviations (Lepski's method [9]).

## Merged peaks (`fit.rs`)

Each peak in a merged group becomes an exponentially modified Gaussian [2], a Gaussian with an exponential tail. All peaks in the group and a straight baseline are solved together by least squares (Levenberg-Marquardt). Neighbours are gently pulled towards the same shape, as peaks of one run have. The function needs a scaled error function, computed with the coefficients of the Cephes library by Stephen L. Moshier.

- **Automatic**, the default: a group is fitted when a valley is higher than 15% of a peak beside it, or when a side shows a shoulder. Deeper valleys are cut.
- **Always cut** and **always fit** overrule that.

A fit is used only when what it leaves unexplained is below 1.3 times the noise, or below 3% of the smallest peak's height, and when no curve is over three times as wide as another. Otherwise the group is cut, with a warning. When the curves miss the trace by more than 1% of the smallest peak, the peaks say so.

**Hidden peaks.** The logarithm of a single peak, tailing or not, only ever bends downwards. Between two peaks it bends upwards. So a side that bends upwards by more than the noise and the baseline can explain is marked as a shoulder. It gets a peak of its own when an extra curve there halves what is left unexplained and is about as wide as the main peak (at most 1.4 times wider or narrower). A much wider curve describes a slow tail. Then the shoulder is only named in a warning, with its height.

**Riders on a bad tail.** A small peak can be much narrower than the tall one whose tail it sits on. It gets its own curve when the curves then explain the trace down to its noise and a single curve misses it by more than ten times that. A second curve much *wider* than the first is still refused, because that is how a slow tail looks. In 600 made-up runs this raised the riders measured from 283 to 415. 600 lone peaks with tails of three kinds stayed whole.

## Which peak is which (`identify.rs`)

Each compound takes the nearest peak in its time window. The closest pair goes first and a peak is used once.

When a run came out early or late, the windows move along, all by the same time (as after a change in dead volume) or all by the same proportion (as after a change in flow), by at most three windows. It takes agreement: at least two compounds have to sit better, one of them by gaining a peak three times larger, none may lose such a peak, and those that sit better must outnumber those that sit worse by more than two to one. The run then carries a note. `fixed_windows` turns this off.

A peak that is much larger than the chosen one in the same window, or a chosen peak 30% wider than in the standards, gets a flag.

## Warnings

A warning means that the number beside it may be wrong for a reason the engine can see: a cut at a shallow valley, a fit that failed, a shoulder, a baseline that bends or starts in a dip, a flat top from a saturated detector, too few points, missing points, a peak cut off by the end of the run, or one more than twelve times as wide as its neighbours. A run gets a note when it ends on a rising trace, has no quiet stretch, stands high above its baseline where no peak was found, or was rounded too coarsely for its smallest peaks. No warning does not mean no error: see the weak spots in [accuracy.md](accuracy.md).

## What we tried and dropped

- **Skimming small peaks off a tail with a tangent.** USP prefers it for riders. On riders of known area our skim came out typically 58% too small and the plain cut 19% off, so the cut stayed, with fitting on top.
- **Cutting a failed group at its deepest valley and fitting the parts.** The areas got no better.
- **An error bar on every area.** Ours should have held the truth in 95% of the peaks and held it in 88%, so it is not shown.
- **Following the slope of the whole run everywhere in the baseline**, and not only in the first guess. Better on made-up drift, worse on real files.

## Peak measurements

| Measure | Formula | Source |
|---|---|---|
| Plates | N = 5.54 (t / W½)² | USP ⟨621⟩, Ph. Eur. 2.2.46 [3, 4] |
| Tailing (symmetry) | W₀.₀₅ / 2f, at 5% of height. Accepted from 0.8 to 1.8 unless the method says otherwise | [3, 4] |
| Resolution | 1.18 (t₂ - t₁) / (W½₁ + W½₂) | [3, 4] |
| Signal to noise | 2H / h, h being the peak-to-peak noise | [3, 4] |
| Asymmetry | back over front at 10% of height | common practice |
| Retention factor | (t - t₀) / t₀ | [3] |

Ph. Eur. asks for the noise to be measured over 20 widths at half height, and permits 5 when there is no room [4]. Isocratic takes the nearest quiet stretch of 20 widths, then 10, 5, 3 and 2, and shows which one it used. Where a detector writes whole numbers and the noise is smaller than one of them, points are first averaged by 5, 15 or 45. Below 5, treat the figure as a rough guide. USP takes the noise from a blank injection. Isocratic takes it from the run itself.

## Calibration (`calibrate.rs`)

Weighted least squares with a straight line, a line through zero or a quadratic, weighted by 1, 1/x or 1/x². A curve needs at least one more level than it has terms, except for one point, which draws a line through zero and a single level. Preparations, bracketing, impurities and content uniformity are in [sums.md](sums.md). Amounts outside the range of the standards are marked. With an internal standard, the response is the ratio to its area. Its amount is given in every run, or in none when it is always the same. A run that lacks it while others have it gets no amount.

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
| CSV and text | Time, then one or more signals | Commas, semicolons or tabs. A file that does not say whether its times are minutes or seconds gets a note |

How each one was worked out and tested: [readers.md](readers.md).

A run is counted along one axis: minutes, or millilitres, microlitres or column volumes where the file says so. Everything that has a length follows that unit: retention, width, windows, noise. Areas are signal times seconds for runs in minutes, as every program gives them, and signal times ml for runs in ml. A method belongs to the axis of its first standard, or of its first run where there is no standard. A run on another axis gets peaks with automatic settings, no compounds, and a failed check that says why.

Uneven times are drawn onto an even grid. Uneven volumes are too: the grid step is the one at which the first half of the volume was recorded, and each new point is the mean of the trace around it, so areas stay as they were. Missing points are bridged with a straight line, and peaks above such a stretch carry a warning.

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

# Methods

What Isocratic computes and where each formula comes from. Times are in minutes, areas in signal units times seconds. The code is in `crates/core/src`.

## Finding peaks (`integrate.rs`)

1. The trace is smoothed with a quadratic Savitzky-Golay filter [1] as wide as the narrowest peak you expect. The filter also gives the slope at every point. Only the search uses the smoothed trace. Areas and heights come from the raw one.
2. Noise is estimated from second differences, which drift and peaks hardly affect.
3. A peak starts where the slope stays above a threshold and ends where it settles. The threshold follows from the noise and from how much the baseline wanders, unless you set it.
4. A second pass, three times wider, finds broad humps and long tails.
5. Where the outer part of a peak is a straight line, it is drift. The line is carried inwards and the peak starts where the trace leaves it, but never within four half-widths of the top.
6. Peaks that touch share one straight baseline and are cut at the lowest point between them. Where the trace dips below that baseline, the baseline breaks there.

The peak type shows how each side ends: `B` on the baseline, `V` at a valley, `MM` set by hand, `Fit` separated by fitting.

## Fitting merged peaks (`fit.rs`)

Each peak in a merged group becomes an exponentially modified Gaussian [2], a Gaussian with an exponential tail. All peaks in the group and a straight baseline are solved together by least squares (Levenberg-Marquardt). The result is used only if the root mean square of what is left is below 1.3 times the noise, or below 1% of the smallest peak's height. Otherwise the group is cut at the valleys, with a warning.

## Peak measurements

| Measure | Formula | Source |
|---|---|---|
| Plates | N = 5.54 (t / W½)² | USP ⟨621⟩, Ph. Eur. 2.2.46 [3, 4] |
| Tailing (symmetry) | W₀.₀₅ / 2f, at 5% of height | [3, 4] |
| Resolution | 1.18 (t₂ - t₁) / (W½₁ + W½₂) | [3, 4] |
| Signal to noise | 2H / h, h being the peak-to-peak noise | [3, 4] |
| Asymmetry | back over front at 10% of height | common practice |
| Retention factor | (t - t₀) / t₀ | [3] |

Ph. Eur. asks for the noise to be measured over 20 widths at half height, and permits 5 when there is no room [4]. Isocratic takes the nearest quiet stretch of 20 widths, then 10, 5, 3 and 2, and shows which one it used. Below 5, treat the figure as a rough guide.

## Calibration (`calibrate.rs`)

Weighted least squares with a straight line, a line through zero or a quadratic, weighted by 1, 1/x or 1/x². A curve needs at least one more level than it has terms. Amounts outside the range of the standards are marked.

Detection limit 3.3σ/S and quantitation limit 10σ/S, with S the slope and σ the residual standard deviation of the regression, as described in ICH Q2(R2), section 3.2.3.3 [5]. With weighting, σ is taken at the lowest standard. The guideline asks for such estimates to be confirmed with samples near the limit, and so do we.

## Records

Each source file is stored with the SHA-256 of its exact bytes. Each entry in the audit trail holds the hash of the one before it, so changing or reordering entries breaks the chain. Each save adds an entry with a hash of everything that can change a result: the method, and each run's role, amount, hand edits, left-out standards and fingerprint. A project must end with a save that matches what is in it. That also catches entries cut from the end, which a chain alone cannot show.

A project that fails is still opened, with a warning, and the problem goes into its trail, so saving it again does not make it look clean.

**What this cannot do.** Someone who writes a program for it can rebuild the whole chain, and an older copy of a project still looks sound, because it was. Names in the trail are typed in, not proven. This detects accidents and casual edits. It is not an electronic signature.

## File formats

| Format | What is read | Notes |
|---|---|---|
| AIA/ANDI `.cdf` (ASTM E1947) [6] | Trace, sample details, stored peak table | netCDF classic and 64-bit offset. Times in seconds or minutes, as the file states. Unevenly sampled files are refused |
| Agilent ChemStation `.ch` | One detector signal per file, format 130 | Signals of one injection join into one run |
| Agilent ChemStation `.D` | Every `.ch` inside, and `Report.TXT` | The report's areas appear beside ours |
| CSV and text | Time, then one or more signals | Commas, semicolons or tabs, decimal point or comma. Uneven times are drawn onto an even grid |

## Sources

1. A. Savitzky, M. J. E. Golay, *Anal. Chem.* 1964, 36, 1627. [doi](https://doi.org/10.1021/ac60214a047)
2. E. Grushka, *Anal. Chem.* 1972, 44, 1733. [doi](https://doi.org/10.1021/ac60319a011)
3. USP ⟨621⟩ Chromatography, [harmonised text, November 2021](https://www.usp.org/sites/default/files/usp/document/harmonization/gen-chapter/harmonization-november-2021-m99380.pdf)
4. EDQM, [Ph. Eur. 2.2.46 Chromatographic separation techniques, 11th edition](https://www.edqm.eu/en/-/general-chapter-2.2.46.-chromatographic-separation-techniques-now-published-in-ph.-eur.-11th-edition)
5. ICH, [Q2(R2) Validation of analytical procedures](https://database.ich.org/sites/default/files/ICH_Q2(R2)_Guideline_2023_1130.pdf), 2023
6. ASTM, [E1947 Analytical Data Interchange Protocol for Chromatographic Data](https://store.astm.org/e1947-98r22.html)
7. The other peak shape in the accuracy test: R. D. B. Fraser, E. Suzuki, *Anal. Chem.* 1969, 41, 37. [doi](https://doi.org/10.1021/ac60270a007)

Pages 3 to 6 were read on 22 December 2026.

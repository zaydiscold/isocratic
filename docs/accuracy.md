# How accurate is it?

Agreeing with the instrument's software shows that two programs agree. It does not show which one is right. So the main test uses peaks whose true area is known. After that come the cases that go wrong in real laboratories, published benchmarks, real files, and other free software.

Everything here was measured with no settings at all, unless it says otherwise. Isocratic measures the noise, the peak width and the baseline from each run.

## Peaks with a known area

`scripts/truth.py` makes random runs: 8 to 30 peaks each, tails from none to strong, sampled 5, 10 or 20 times a second, with noise, straight drift and slow waves in the baseline. The area of each peak is exact by construction. The engine only gets the noisy trace, as a CSV file, through the ordinary command line.

The engine was developed on runs with other numbers. In runs 1,000,000 to 1,000,999, below, there are **16,322 peaks, and none was reported that is not there.**

| Situation | Height over noise | Peaks | Found | Typical area error | 95% within | Bias |
|---|---|---:|---:|---:|---:|---:|
| Separate peaks, flat baseline | 10 to 30 | 481 | 100.0% | 0.91% | 3.29% | -0.14% |
| Separate peaks, flat baseline | 30 to 100 | 706 | 100.0% | 0.33% | 1.15% | -0.06% |
| Separate peaks, flat baseline | 100 to 1000 | 1,358 | 100.0% | 0.06% | 0.32% | 0.00% |
| Separate peaks, flat baseline | over 1000 | 1,736 | 100.0% | 0.00% | 0.02% | 0.00% |
| Separate peaks, drifting baseline | 10 to 30 | 673 | 100.0% | 1.35% | 5.52% | -0.18% |
| Separate peaks, drifting baseline | 30 to 100 | 927 | 100.0% | 0.46% | 2.05% | -0.02% |
| Separate peaks, drifting baseline | 100 to 1000 | 1,734 | 100.0% | 0.09% | 0.48% | -0.01% |
| Separate peaks, drifting baseline | over 1000 | 2,215 | 100.0% | 0.01% | 0.05% | 0.00% |
| Partly merged, resolution 1.5 to 3 | 10 to 30 | 328 | 97.0% | 1.97% | 10.63% | -0.49% |
| Partly merged, resolution 1.5 to 3 | 30 to 100 | 399 | 99.2% | 0.69% | 3.72% | -0.28% |
| Partly merged, resolution 1.5 to 3 | 100 to 1000 | 858 | 100.0% | 0.19% | 2.04% | -0.03% |
| Partly merged, resolution 1.5 to 3 | over 1000 | 1,089 | 100.0% | 0.02% | 0.67% | 0.00% |
| Merged, resolution under 1.5 | 10 to 30 | 451 | 77.8% | 1.60% | 10.36% | -0.54% |
| Merged, resolution under 1.5 | 30 to 100 | 631 | 90.6% | 0.58% | 4.97% | -0.19% |
| Merged, resolution under 1.5 | 100 to 1000 | 1,205 | 98.0% | 0.14% | 2.38% | -0.03% |
| Merged, resolution under 1.5 | over 1000 | 1,531 | 100.0% | 0.02% | 1.12% | 0.00% |

"Height over noise" is the height divided by the standard deviation of the noise. Multiply by about 0.3 to compare with the signal to noise of the pharmacopoeias, which uses the peak-to-peak noise.

## Merged peaks: cutting against fitting

Cutting two merged peaks at the valley gives the tail of the first to the second. Fitting solves a curve for each. Isocratic cuts where the valley is deep, because a cut is good enough there. It fits where the valley is shallow, and only keeps the fit when the curves describe the trace.

The fitted curve is an exponentially modified Gaussian, and the peaks above have that very shape, which gives the fit a head start. The last two columns use log-normal peaks instead (Fraser and Suzuki, 1969), a shape the fit was not built for.

| Resolution under 1.5 | Always cut | Automatic | Always cut, other shape | Automatic, other shape |
|---|---:|---:|---:|---:|
| 10 to 30 times the noise | 4.60% (95% within 20.33%) | 1.60% (10.36%) | 4.11% (18.55%) | 2.69% (14.74%) |
| 30 to 100 times the noise | 2.85% (21.71%) | 0.58% (4.97%) | 2.00% (17.18%) | 1.41% (10.70%) |
| 100 to 1000 times the noise | 1.15% (15.50%) | 0.14% (2.38%) | 0.80% (11.06%) | 0.59% (6.51%) |
| over 1000 times the noise | 0.32% (4.18%) | 0.02% (1.12%) | 0.23% (2.28%) | 0.13% (2.33%) |

A large gain when peaks have the textbook shape, a modest one when they do not.

**A published benchmark.** Forssén and Fornstedt (*J. Chromatogr. A* 2026, [doi](https://doi.org/10.1016/j.chroma.2026.467393)) compared ways to split 35,465 noise-free pairs of merged Gaussian peaks. We ran the same grid with fewer steps, 1,777 pairs. The number is the share of pairs in which the smaller peak comes out within 0.1% of its true area.

| Method | Runs as in the paper | With six quiet minutes added |
|---|---:|---:|
| Cut at the valley, in the paper | 58.7% | |
| Best method in the paper | 84.9% | |
| Isocratic, always cut | 38.0% | 48.4% |
| Isocratic, automatic | 73.9% | 84.3% |
| Isocratic, always fit | 88.5% | 98.8% |

The paper's runs last six minutes and the peaks fill most of that. Isocratic has to find the baseline by itself, so it does better when the run has a quiet stretch, as real runs mostly do. The automatic choice leaves deep valleys to the cut, which misses the 0.1% mark but stays within 1% in 98% of the pairs. A Gaussian is a special case of our curve, so this is home ground for the fit.

## The cases that go wrong

`scripts/hard.py` makes runs that trip up peak finding. Again the engine was developed on others.

| Case | Result |
|---|---|
| 1,280 blanks: flat, climbing, bending, column bleed, slow wander | No peak invented in any |
| A last peak cut off by the end of the run, 30 times the noise and up | 630 of 630 marked, or left out with a note |
| The same at 10 times the noise | 57 of 210. The rest look like noise and get no word |
| 1,021 peaks on steep solvent steps | 1,015 found, 920 within 5%. 26 are further off without a warning. 16 invented, all with a warning |

**Is each name on its own peak?** A run that comes out early or late puts peaks outside their time windows. Isocratic moves the windows along when several compounds agree on it.

| 400 sequences | Fixed windows, right | Fixed windows, wrong peak | Isocratic, right | Isocratic, wrong peak |
|---|---:|---:|---:|---:|
| Nothing moved | 2,220 of 2,239 | 0 | 2,220 of 2,239 | 0 |
| Some compounds missing | 1,119 of 1,127 | 64 | 1,117 of 1,127 | 68 |
| Every peak early or late by the same time | 873 of 2,239 | 251 | 1,755 of 2,239 | 151 |
| Flow a little faster or slower | 1,303 of 2,239 | 158 | 1,931 of 2,239 | 98 |

The wrong ones are what time alone can do: when a compound is missing and a stranger comes out in its window, nothing in the trace gives it away. Look at the spectrum, or spike the sample.

## Against instrument software

`crates/core/tests/fixtures/agilent_hplc.cdf` is a real Agilent run from the public test data of [cheminfo/netcdfjs](https://github.com/cheminfo/netcdfjs), with the peak table the instrument's software stored in it. No setting was tuned on it. `isocratic compare` shows this:

| Retention (min) | Instrument's area | Ours | Difference | On the instrument's own baseline |
|---:|---:|---:|---:|---:|
| 3.268 | 556.8 | 555.3 | -0.26% | 0.00% |
| 5.543 | 419.8 | 393.9 | -6.17%, with a warning | 0.00% |
| 8.792 | 66.6 | 66.2 | -0.62% | 0.00% |
| 11.827 | 294.5 | 320.8 | +8.94%, with a warning | 0.00% |
| 12.249 | 244.5 | 224.9 | -8.03%, with a warning | 0.00% |
| 13.319 | 72.3 | 73.3 | +1.31% | 0.00% |
| 17.169 | 2314 | 2314 | -0.02% | 0.00% |
| 19.629 | 3948 | 3947 | -0.03% | 0.00% |

The last column is the useful one. When we draw the baseline where the instrument drew it, the areas agree to better than one part in a million. So the arithmetic is the same, and every difference is a choice of baseline or of how to split a pair. The two at 11.8 and 12.2 minutes are merged: the instrument cut them, Isocratic fitted them.

Other public files with a peak table, from [chromConverterExtraTests](https://github.com/ethanbass/chromConverterExtraTests) and [rainbow](https://github.com/evanyeyeye/rainbow/tree/main/tests/inputs). Peaks over 1% of the total area. "On their baseline" is again the typical difference with the baseline drawn where the instrument drew it. Text exports do not say where that was.

| File | Peaks | Typical difference | Largest | On their baseline |
|---|---:|---:|---:|---:|
| Agilent GC, flame ionisation | 15 | 0.01% | 3.9% | 0.0002% |
| The same run, second detector | 3 | 0.04% | 7.3%, warned | 0.0000% |
| The same run, third detector | 8 | 0.63% | 9.0% | 0.0000% |
| Agilent GC, crowded | 14 | 17% | 190%, warned | 0.21% |
| Shimadzu LC, detector B | 4 | 0.88% | 2.4% | |
| Shimadzu LC, detector A, channel 2 | 2 | 0.01% | 0.02% | |
| Shimadzu LC, detector A, channel 1 | 2 | 23% | 44%, warned | |
| Shimadzu diode array | 3 | 3.9% | 29%, warned | |
| Chromeleon, `jade.cdf` | 8 | 0.12% | 20%, warned | 0.0000% |
| Chromeleon, `ivory.cdf` | 4 | 20% | 80% | 0.0000% |
| Clarity, `cerise.cdf` and `denim.cdf` | 34 | over 90% | 100% | 0.03% or less |

The bottom rows deserve a word. In the two Clarity files the stored baseline runs far below the trace, so nearly all of the instrument's area is background. In `ivory.cdf` the instrument's baseline for the last peak starts in a dip. There we would trust neither number without looking. That is the point of the picture: **look at the baseline before you use an area, in any program.**

**Known amounts.** The authors of [hplc-py](https://github.com/cremerlab/hplc-py) published lactose solutions of known strength. A line through 0.5, 1, 3 and 6 mM gives the other four as follows.

| Made up | Found | Error |
|---:|---:|---:|
| 1.5 mM | 1.547 mM | +3.1% |
| 2 mM | 1.891 mM | -5.5% |
| 4 mM | 3.987 mM | -0.3% |
| 8 mM | 8.107 mM | +1.3% |

This includes the errors of whoever made up the solutions.

## Against other free software

360 runs with known areas: four peak shapes (one of them ours), three baselines, three kinds of noise, half of the runs crowded. 6,034 peaks at least 10 times as high as the noise. Every other program was told the noise and the usual peak width, and got the best of 12 settings, picked on separate runs. Isocratic got nothing. The rule for the score was written down before the first run: twice the peaks measured within 5%, divided by the true peaks plus the reported ones.

| | Score | 95% interval | Within 5% | Invented peaks |
|---|---:|---:|---:|---:|
| A tuned script: SciPy with an arPLS baseline from pybaselines | 0.802 | 0.783 to 0.821 | 78.3% | 0 |
| **Isocratic** | **0.797** | 0.777 to 0.816 | 77.8% | 0 |
| chromatographR 0.9.0 | 0.783 | 0.762 to 0.803 | 76.4% | 0 |
| pyOpenMS 3.6.0 | 0.768 | 0.749 to 0.787 | 76.2% | 132 |

So Isocratic is level with a script tuned by hand for these runs, probably a little ahead of chromatographR, and ahead of pyOpenMS. It leads on peaks of the textbook shape (0.904 against 0.859 for the script). It trails the script on noise that wanders from point to point (0.747 against 0.775) and on lopsided peaks without a tail (0.819 against 0.856).

We set the others up as well as we could from their documentation, but their authors might do better. Other programs were tried too. They are built for other work, such as many wavelengths at once or peak lists made by hand, and a ranking would not be fair to them. We could not test Empower, Chromeleon or OpenLab this way.

## Where it is weak

- **Small peaks merged into larger ones.** Below 30 times the noise, one in five is not found. A better separation helps. No setting does.
- **A peak hidden inside another.** When two peaks are so close that the trace shows one top and no clear shoulder, one peak is reported, with the area of both. There may be no warning. The same goes for a small impurity on the tail of a very large peak. No program that sees one wavelength can rule this out.
- **Steep solvent steps.** One peak in ten is off by more than 5%, mostly with a warning.
- **Runs with no quiet stretch.** Where peaks fill the whole run, areas come out up to 7% low. A note says so.

## Do it yourself

```sh
cargo build --release
pip install numpy scipy
python3 scripts/truth.py 1000 --fresh           # the first table
python3 scripts/truth.py 1000 --fresh --cut     # always cut at the valley
python3 scripts/truth.py 1000 --fresh --other   # the other peak shape
python3 scripts/hard.py --fresh                 # blanks, cut-off peaks, solvent steps, moved runs
```

Each takes under a minute. If you find a case where it goes badly wrong, that is a bug report we want.

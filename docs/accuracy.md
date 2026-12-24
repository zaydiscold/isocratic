# How accurate is it?

Agreeing with the instrument's software shows that two programs agree. It does not show which one is right. So the main test uses peaks whose true area is known. After that come the cases that go wrong in real laboratories, published benchmarks, real files, and other free software.

Everything here was measured with no settings at all, unless it says otherwise. Isocratic measures the noise, the peak width and the baseline from each run.

## Peaks with a known area

`scripts/truth.py` makes random runs: 8 to 30 peaks each, tails from none to strong, sampled 5, 10 or 20 times a second, with noise, straight drift and slow waves in the baseline. The area of each peak is exact by construction. The engine only gets the noisy trace, as a CSV file, through the ordinary command line.

The engine was developed on runs with other numbers. In runs 1,000,000 to 1,000,999, below, there are **16,322 peaks, and none was reported that is not there.**

| Situation | Height over noise | Peaks | Found | Typical area error | 95% within | Bias |
|---|---|---:|---:|---:|---:|---:|
| Separate peaks, flat baseline | 10 to 30 | 481 | 100.0% | 0.93% | 3.06% | -0.14% |
| Separate peaks, flat baseline | 30 to 100 | 706 | 100.0% | 0.32% | 1.12% | -0.05% |
| Separate peaks, flat baseline | 100 to 1000 | 1,358 | 100.0% | 0.06% | 0.35% | -0.01% |
| Separate peaks, flat baseline | over 1000 | 1,736 | 100.0% | 0.00% | 0.03% | 0.00% |
| Separate peaks, drifting baseline | 10 to 30 | 673 | 99.9% | 1.33% | 4.82% | -0.25% |
| Separate peaks, drifting baseline | 30 to 100 | 927 | 100.0% | 0.45% | 1.85% | -0.02% |
| Separate peaks, drifting baseline | 100 to 1000 | 1,734 | 100.0% | 0.08% | 0.47% | -0.01% |
| Separate peaks, drifting baseline | over 1000 | 2,215 | 100.0% | 0.01% | 0.05% | 0.00% |
| Partly merged, resolution 1.5 to 3 | 10 to 30 | 328 | 97.3% | 1.87% | 11.60% | -0.56% |
| Partly merged, resolution 1.5 to 3 | 30 to 100 | 399 | 99.7% | 0.73% | 4.04% | -0.19% |
| Partly merged, resolution 1.5 to 3 | 100 to 1000 | 858 | 100.0% | 0.18% | 1.68% | -0.03% |
| Partly merged, resolution 1.5 to 3 | over 1000 | 1,089 | 100.0% | 0.02% | 0.61% | 0.00% |
| Merged, resolution under 1.5 | 10 to 30 | 451 | 83.4% | 1.60% | 10.19% | -0.60% |
| Merged, resolution under 1.5 | 30 to 100 | 631 | 95.4% | 0.62% | 6.07% | -0.19% |
| Merged, resolution under 1.5 | 100 to 1000 | 1,205 | 99.3% | 0.13% | 2.21% | -0.03% |
| Merged, resolution under 1.5 | over 1000 | 1,531 | 100.0% | 0.01% | 0.62% | 0.00% |

"Height over noise" is the height divided by the standard deviation of the noise. Multiply by about 0.3 to compare with the signal to noise of the pharmacopoeias, which uses the peak-to-peak noise.

## Merged peaks: cutting against fitting

Cutting two merged peaks at the valley gives the tail of the first to the second. Fitting solves a curve for each. Isocratic cuts where the valley is deep, because a cut is good enough there. It fits where the valley is shallow, and only keeps the fit when the curves describe the trace.

The fitted curve is an exponentially modified Gaussian, and the peaks above have that very shape, which gives the fit a head start. The last two columns use log-normal peaks instead (Fraser and Suzuki, 1969), a shape the fit was not built for.

| Resolution under 1.5 | Always cut | Automatic | Always cut, other shape | Automatic, other shape |
|---|---:|---:|---:|---:|
| 10 to 30 times the noise | 4.29% (95% within 20.13%) | 1.60% (10.19%) | 3.83% (19.75%) | 2.69% (20.72%) |
| 30 to 100 times the noise | 2.53% (20.70%) | 0.62% (6.07%) | 1.73% (16.23%) | 1.42% (13.95%) |
| 100 to 1000 times the noise | 1.06% (13.20%) | 0.13% (2.21%) | 0.75% (10.04%) | 0.59% (7.13%) |
| over 1000 times the noise | 0.30% (3.92%) | 0.01% (0.62%) | 0.21% (2.21%) | 0.12% (2.31%) |

A large gain when peaks have the textbook shape, a modest one when they do not.

**A published benchmark.** Forssén and Fornstedt (*J. Chromatogr. A* 2026, [doi](https://doi.org/10.1016/j.chroma.2026.467393)) compared ways to split 35,465 noise-free pairs of merged Gaussian peaks. We ran the same grid with fewer steps, 1,777 pairs. The number is the share of pairs in which the smaller peak comes out within 0.1% of its true area.

| Method | Runs as in the paper | With six quiet minutes added |
|---|---:|---:|
| Cut at the valley, in the paper | 58.7% | |
| Best method in the paper | 84.9% | |
| Isocratic, always cut | 37.8% | 48.4% |
| Isocratic, automatic | 73.8% | 84.3% |
| Isocratic, always fit | 88.4% | 98.8% |

The paper's runs last six minutes and the peaks fill most of that. Isocratic has to find the baseline by itself, so it does better when the run has a quiet stretch, as real runs mostly do. The automatic choice leaves deep valleys to the cut, which misses the 0.1% mark but stays within 1% in 98% of the pairs. A Gaussian is a special case of our curve, so this is home ground for the fit.

## The cases that go wrong

`scripts/hard.py` makes runs that trip up peak finding. Again the engine was developed on others.

| Case | Result |
|---|---|
| 1,280 blanks: flat, climbing, bending, column bleed, slow wander | No peak invented in any |
| A last peak cut off by the end of the run, 30 times the noise and up | 630 of 630 marked, or left out with a note |
| The same at 10 times the noise | 96 of 210. The rest look like noise and get no word |
| 1,021 peaks on steep solvent steps | 1,014 found, 965 within 5%. 11 are further off without a warning. 17 invented, all with a warning |

**A second peak in the side of a taller one.** 2,279 pairs of the same shape, the smaller one 1% to 50% as tall and at least 10 times the noise. Each cell counts the pairs in which the small peak was measured / only named in a warning / passed over in silence.

| Resolution | 1% as tall | 3% | 10% | 20% | 50% |
|---:|---:|---:|---:|---:|---:|
| 0.4 | 0 / 0 / 53 | 0 / 0 / 60 | 0 / 0 / 60 | 0 / 0 / 60 | 0 / 0 / 60 |
| 0.5 | 0 / 0 / 44 | 4 / 1 / 54 | 6 / 3 / 51 | 4 / 3 / 53 | 10 / 6 / 44 |
| 0.6 | 2 / 0 / 37 | 25 / 8 / 27 | 34 / 9 / 17 | 51 / 4 / 5 | 42 / 18 / 0 |
| 0.7 | 21 / 3 / 20 | 35 / 10 / 15 | 48 / 11 / 1 | 46 / 14 / 0 | 55 / 5 / 0 |
| 0.8 | 33 / 7 / 13 | 43 / 14 / 2 | 50 / 10 / 0 | 52 / 8 / 0 | 60 / 0 / 0 |
| 1.0 | 27 / 9 / 4 | 49 / 10 / 0 | 58 / 2 / 0 | 60 / 0 / 0 | 60 / 0 / 0 |
| 1.2 | 30 / 6 / 8 | 60 / 0 / 0 | 60 / 0 / 0 | 60 / 0 / 0 | 60 / 0 / 0 |
| 1.5 | 46 / 0 / 0 | 58 / 1 / 0 | 60 / 0 / 0 | 60 / 0 / 0 | 60 / 0 / 0 |

Below a resolution of 0.6 two peaks look like one, and nothing is said. The other way round, 240 single peaks were never split or doubted. Of 240 single peaks with a slow tail, 3 were split in two and 172 got the warning that a second peak may be hidden there, or that the peak tails slowly.

**Is each name on its own peak?** A run that comes out early or late puts peaks outside their time windows. Isocratic moves the windows along when several compounds agree on it.

| 400 sequences | Fixed windows, right | Fixed windows, wrong peak | Isocratic, right | Isocratic, wrong peak |
|---|---:|---:|---:|---:|
| Nothing moved | 2,234 of 2,239 | 0 | 2,234 of 2,239 | 0 |
| Some compounds missing | 1,125 of 1,127 | 63 | 1,123 of 1,127 | 67 |
| Every peak early or late by the same time | 870 of 2,239 | 259 | 1,752 of 2,239 | 155 |
| Flow a little faster or slower | 1,306 of 2,239 | 160 | 1,933 of 2,239 | 100 |

The wrong ones are what time alone can do: when a compound is missing and a stranger comes out in its window, nothing in the trace gives it away. Look at the spectrum, or spike the sample.

## Broad peaks

Proteins and polymers can take a minute or more to come out, and a program that looks for narrow peaks sees
only noise there. `scripts/broad.py` makes 100 runs with one broad peak, half a minute to two minutes wide at half height
and 12 to 60 times the noise, and 200 runs with noise and drift alone. The engine was improved on these same runs.

| | Before | Now |
|---|---:|---:|
| Broad peaks missed, of 100 | 41 | **0** |
| Peaks reported in 200 empty runs | 0 | **0** |

Their areas are off by 1.9% in the middle and by 9.7% at the 95th percentile.

## Against instrument software

`crates/core/tests/fixtures/agilent_hplc.cdf` is a real Agilent run from the public test data of [cheminfo/netcdfjs](https://github.com/cheminfo/netcdfjs), with the peak table the instrument's software stored in it. No setting was tuned on it. `isocratic compare` shows this:

| Retention (min) | Instrument's area | Ours | Difference | On the instrument's own baseline |
|---:|---:|---:|---:|---:|
| 3.268 | 556.8 | 556.6 | -0.03%, with a warning | 0.00% |
| 5.543 | 419.8 | 417.2 | -0.62%, with a warning | 0.00% |
| 8.792 | 66.6 | 69.6 | +4.54%, with a warning | 0.00% |
| 11.827 | 294.5 | 310.1 | +5.29%, with a warning | 0.00% |
| 12.249 | 244.5 | 248.4 | +1.58%, with a warning | 0.00% |
| 13.319 | 72.3 | 81.2 | +12.32%, with a warning | 0.00% |
| 17.169 | 2314 | 2314 | 0.00% | 0.00% |
| 19.629 | 3948 | 3947 | -0.04%, with a warning | 0.00% |

The last column is the useful one. When we draw the baseline where the instrument drew it, the areas agree to better than one part in a million. So the arithmetic is the same, and every difference is a choice of baseline or of how to split a pair. The three from 11.8 to 13.3 minutes touch. Both programs cut them at the valleys, over a different baseline.

Other public files with a peak table, from [chromConverterExtraTests](https://github.com/ethanbass/chromConverterExtraTests) and [rainbow](https://github.com/evanyeyeye/rainbow/tree/main/tests/inputs). Peaks over 1% of the total area. "Typical" is the middle one, whatever its sign. "On their baseline" is the same with the baseline drawn where the instrument drew it. Text exports do not say where that was.

| File | Peaks | Typical difference | Largest | On their baseline |
|---|---:|---:|---:|---:|
| Agilent GC, flame ionisation | 15 | 0.28% | 5.2%, warned | 0.0002% |
| The same run, second detector | 3 | 0.15% | 7.3%, warned | 0.0000% |
| The same run, third detector | 8 | 0.59% | 13% | 0.0000% |
| Agilent GC, crowded | 14 | 20% | 174%, warned | 0.21% |
| Shimadzu LC, detector B | 4 | 0.47% | 1.4%, warned | |
| Shimadzu LC, detector A, channel 2 | 2 | 0.03% | 0.04% | |
| Shimadzu LC, detector A, channel 1 | 2 | 27% | 50%, warned | |
| Shimadzu LC, small peaks on a broad hump | 10 | 15% | 306%, warned | |
| Shimadzu diode array, detector at its limit | 23, four not found | 1.0% | 60%, warned | |
| Shimadzu diode array | 3 | 3.9% | 29%, warned | |
| Chromeleon, `jade.cdf` | 8 | 3.4% | 22%, warned | 0.0000% |
| Chromeleon, `ivory.cdf` | 4 | 20% | 80%, warned | 0.0000% |
| Clarity, `cerise.cdf` and `denim.cdf` | 34, six not found | over 90% | 100% | 0.03% or less |

The bottom rows deserve a word. In the two Clarity files the stored baseline runs far below the trace, so nearly all of the instrument's area is background. In `ivory.cdf` the instrument's baseline for the last peak starts in a dip. There we would trust neither number without looking. That is the point of the picture: **look at the baseline before you use an area, in any program.**

**119 runs from one laboratory.** Gas chromatograms of paper wasps with the instrument's own peak tables, about 37 peaks a run beside a solvent peak hundreds of millions of counts high. The data are in the public domain ([Dryad](https://doi.org/10.5061/dryad.wpzgmsbr8)). The engine was improved on 60 of them. These are the other 59, looked at once, at the end.

| The instrument's peaks | Number | Not found | Typical difference | 95% within | Over 20% off without a warning |
|---|---:|---:|---:|---:|---:|
| Over 5% of the area | 340 | 0 | 1.0% | 7.4% | 0 |
| Over 1% of the area | 936 | 1 | 2.3% | 21% | 4 |
| Over 0.1% of the area | 2,008 | 1 | 5.9% | 68% | 27 |

This table was made with version 0.1.0. On the 25 runs of that laboratory measured again with 0.2.0, the typical differences are the same to within 0.1% in all three rows.

Isocratic also reports about twice as many peaks as the instrument did, most of them tiny. Set a smallest height if you do not want them.

**Known amounts.** The authors of [hplc-py](https://github.com/cremerlab/hplc-py) published lactose solutions of known strength. A line through 0.5, 1, 3 and 6 mM gives the other four as follows.

| Made up | Found | Error |
|---:|---:|---:|
| 1.5 mM | 1.559 mM | +3.9% |
| 2 mM | 1.897 mM | -5.1% |
| 4 mM | 3.983 mM | -0.4% |
| 8 mM | 8.117 mM | +1.5% |

This includes the errors of whoever made up the solutions.

## Against other free software

360 runs with known areas: four peak shapes (one of them ours), three baselines, three kinds of noise, half of the runs crowded. 6,110 peaks at least 10 times as high as the noise. Every other program was told the noise and the usual peak width, and got the best of 12 settings, picked on separate runs. Isocratic got nothing. The rule for the score was written down before the first run: twice the peaks measured within 5%, divided by the true peaks plus the reported ones.

| | Score | 95% interval | Within 5% | Invented peaks |
|---|---:|---:|---:|---:|
| A tuned script: SciPy with an arPLS baseline from pybaselines | 0.802 | 0.783 to 0.821 | 78.3% | 0 |
| **Isocratic** | **0.792** | 0.772 to 0.812 | 77.5% | 16 |
| chromatographR 0.9.0 | 0.783 | 0.762 to 0.803 | 76.4% | 0 |
| pyOpenMS 3.6.0 | 0.768 | 0.749 to 0.787 | 76.2% | 132 |

So Isocratic is level with a script tuned by hand for these runs, probably a little ahead of chromatographR, and ahead of pyOpenMS. It leads on peaks of the textbook shape (0.915 against 0.859 for the script). It trails the script on noise that wanders from point to point (0.752 against 0.775) and on lopsided peaks without a tail (0.816 against 0.856).

The 16 invented peaks are all of one kind: a compound that leaves the column in two steps, so that its slow part shows as a second hump. Isocratic measures the hump as a peak of its own and warns that it shows only as a shoulder. An earlier version invented none here, but passed over far more peaks that were really there. These runs had been scored once before with that version.

We set the others up as well as we could from their documentation, but their authors might do better. Other programs were tried too. They are built for other work, such as many wavelengths at once or peak lists made by hand, and a ranking would not be fair to them. We could not test Empower, Chromeleon or OpenLab this way.

## Where it is weak

- **Small peaks merged into larger ones.** Below 30 times the noise, one in six is not found. A better separation helps. No setting does.
- **A peak hidden inside another.** When two peaks are so close that the trace shows one top and no clear shoulder, one peak is reported, with the area of both. Below a resolution of 0.6 there is usually no warning. The same goes for an impurity of 1% on the side of a large peak. No program that sees one wavelength can rule this out. In our trials a peptide with 1.3% of an impurity on its side was called 100% pure, and an antibody lost a charge variant of 10% the same way.
- **Slow tails.** They look much like a hidden second peak. Most get a warning that may be needless, and one in eighty is split in two.
- **Steep solvent steps.** One peak in twenty is off by more than 5%, mostly with a warning.
- **Runs with no quiet stretch.** Where peaks fill the whole run, areas come out up to 7% low. A note says so.

## Do it yourself

```sh
cargo build --release
pip install numpy scipy
python3 scripts/truth.py 1000 --fresh           # the first table
python3 scripts/truth.py 1000 --fresh --cut     # always cut at the valley
python3 scripts/truth.py 1000 --fresh --other   # the other peak shape
python3 scripts/broad.py                        # broad peaks in noise
python3 scripts/hard.py --fresh                 # blanks, cut-off peaks, solvent steps, moved runs, hidden peaks
```

Each takes about a minute. If you find a case where it goes badly wrong, that is a bug report we want.

# How accurate is it?

Agreeing with the instrument's software shows that two programs agree. It does not show which one is right. So the main test uses peaks whose true area is known.

## Peaks with a known area

`scripts/truth.py` makes random runs: 8 to 30 peaks each, tails from none to strong, sampled 5, 10 or 20 times a second, with noise, straight drift and slow waves in the baseline. The area of each peak is exact by construction. Widths and tailing factors are solved from the noise-free curve with SciPy. The engine only gets the noisy trace, as a CSV file, through the ordinary command line.

The engine was tuned on runs 0 to 299. These are runs 1,000,000 to 1,000,999, which it had never seen: **16,322 peaks, and none reported that are not there.** Peaks are cut at the valley, the default.

| Situation | Height over noise | Peaks | Found | Typical area error | 95% within | Bias |
|---|---|---:|---:|---:|---:|---:|
| Separate peaks, flat baseline | 10 to 30 | 481 | 100.0% | 1.76% | 6.52% | -0.31% |
| Separate peaks, flat baseline | 30 to 100 | 706 | 100.0% | 0.82% | 2.88% | -0.28% |
| Separate peaks, flat baseline | 100 to 1000 | 1,358 | 100.0% | 0.19% | 1.04% | -0.09% |
| Separate peaks, flat baseline | over 1000 | 1,736 | 100.0% | 0.02% | 0.13% | -0.01% |
| Separate peaks, drifting baseline | 10 to 30 | 673 | 99.1% | 2.09% | 7.74% | -0.55% |
| Separate peaks, drifting baseline | 30 to 100 | 927 | 100.0% | 0.84% | 3.51% | -0.36% |
| Separate peaks, drifting baseline | 100 to 1000 | 1,734 | 100.0% | 0.19% | 1.30% | -0.11% |
| Separate peaks, drifting baseline | over 1000 | 2,215 | 100.0% | 0.02% | 0.20% | -0.01% |
| Partly merged, resolution 1.5 to 3 | 10 to 30 | 328 | 86.0% | 3.64% | 14.20% | -2.65% |
| Partly merged, resolution 1.5 to 3 | 30 to 100 | 399 | 95.2% | 1.53% | 8.90% | -1.03% |
| Partly merged, resolution 1.5 to 3 | 100 to 1000 | 858 | 99.8% | 0.45% | 3.58% | -0.18% |
| Partly merged, resolution 1.5 to 3 | over 1000 | 1,089 | 100.0% | 0.05% | 0.88% | -0.01% |
| Merged, resolution under 1.5 | 10 to 30 | 451 | 65.9% | 6.80% | 21.63% | -6.41% |
| Merged, resolution under 1.5 | 30 to 100 | 631 | 85.4% | 3.86% | 21.30% | -3.34% |
| Merged, resolution under 1.5 | 100 to 1000 | 1,205 | 97.3% | 1.48% | 15.01% | -0.84% |
| Merged, resolution under 1.5 | over 1000 | 1,531 | 99.9% | 0.35% | 4.16% | +0.10% |

"Height over noise" is the height divided by the standard deviation of the noise. Multiply by about 0.3 to compare with the signal to noise of the pharmacopoeias, which uses the peak-to-peak noise.

**Where it is weak.** Small peaks merged into larger ones. Below 30 times the noise, a third of them are not found at all, and the ones that are found lose about 6% of their area. No setting fixes that. A better separation does.

## Cutting against fitting

Cutting two merged peaks at the valley gives the tail of the first to the second. Fitting solves a curve for each. The fitted curve is an exponentially modified Gaussian, and the test peaks above have that very shape, which gives the fit a head start. The last two columns use log-normal peaks instead (Fraser and Suzuki, 1969), a shape the fit was not built for.

| Merged peaks (resolution under 1.5) | Cut | Fit | Cut, other shape | Fit, other shape |
|---|---:|---:|---:|---:|
| 10 to 30 times the noise | 6.80% (95% within 21.63%) | 1.68% (95% within 14.61%) | 5.24% (95% within 20.36%) | 4.47% (95% within 18.63%) |
| 30 to 100 times the noise | 3.86% (95% within 21.30%) | 0.56% (95% within 14.28%) | 2.23% (95% within 16.54%) | 2.10% (95% within 13.63%) |
| 100 to 1000 times the noise | 1.48% (95% within 15.01%) | 0.11% (95% within 6.56%) | 1.10% (95% within 11.55%) | 0.91% (95% within 8.45%) |
| over 1000 times the noise | 0.35% (95% within 4.16%) | 0.01% (95% within 1.63%) | 0.27% (95% within 2.61%) | 0.19% (95% within 2.66%) |

So: a large gain when peaks have the textbook shape, a modest one when they do not. For peaks that are only partly merged (resolution 1.5 to 3) and not of the textbook shape there is no gain, and the worst cases are slightly worse. That is why cutting is the default and fitting is a choice.

A fit is only used when what it leaves unexplained is no larger than the noise allows, or under 1% of the smallest peak in the group. Otherwise the peaks are cut and carry a warning.

## Against an instrument

`crates/core/tests/fixtures/agilent_hplc.cdf` is a real Agilent run from the public test data of [cheminfo/netcdfjs](https://github.com/cheminfo/netcdfjs), with the peak table the instrument's software stored in it. No setting was tuned on it. Run `isocratic compare` on it to see this:

| Retention (min) | Instrument's area | Ours | Difference |
|---:|---:|---:|---:|
| 3.268 | 556.8 | 545.9 | -1.9% |
| 5.543 | 419.8 | 392.0 | -6.6% |
| 8.792 | 66.6 | 65.5 | -1.6% |
| 11.827 | 294.5 | 298.4 | +1.3% |
| 12.249 | 244.5 | 246.3 | +0.7% |
| 13.319 | 72.3 | 75.2 | +3.9% |
| 17.169 | 2314 | 2313 | -0.1% |
| 19.629 | 3948 | 3931 | -0.4% |

The peak at 5.543 is a broad hump over a minute wide, starting in a dip. Isocratic warns about it.

We also compared ten ChemStation runs that we may not share: four compounds from 4 to 1,000 ppm on a drifting baseline.

| Standard | Largest difference among the four compounds |
|---|---|
| 62.5 to 1,000 ppm | 2.5% |
| 16 and 31 ppm | 8.4% |
| 8 ppm | 15% |
| 4 ppm | 23%, and one of the four not found |

Two kinds of peak differ far more. In the solvent front, where the trace dips below zero, areas have little to do with each other, and Isocratic warns about it. A few small, wide peaks on the drift come out up to 70% smaller than in ChemStation, without a warning. There Isocratic draws the baseline close under the peak, and ChemStation draws a longer, lower one. Look at the baseline before you use such a peak, in either program.

## Do it yourself

```sh
cargo build --release
pip install numpy scipy
python3 scripts/truth.py 1000 --fresh                  # the first table
python3 scripts/truth.py 1000 --fresh --fit            # with curves
python3 scripts/truth.py 1000 --fresh --other --fit    # with the other shape
```

Each takes a few seconds. If you find a case where it goes badly wrong, that is a bug report we want.

# What else is there?

Isocratic is not the first free program for chromatograms, and for some jobs it is not the right one. This page says who does what, so you can pick. It was put together on 23 December 2026 from each project's own pages. If something is out of date or unfair, [tell us](https://github.com/zaydiscold/isocratic/issues).

## With a window, no code

| | Runs on | Reads | Good to know |
|---|---|---|---|
| **Isocratic** | Browser, Mac, Windows, Linux | Files of Agilent, Shimadzu, Waters MassLynx, Chromeleon 7, UNICORN and Clarity, text, Excel, AIA | Amounts, checks, spectra, gradient planning. New: few people have used it yet |
| [OpenChrom](https://github.com/OpenChrom/openchrom) | Windows, Mac, Linux | Many formats, through converters that come with the download but are not open source | The grown-up of the field. GC-MS, peak identification, many detectors. EPL-2.0 |
| [Peakly](https://github.com/jschmitt1531/peakly) | Browser | Text of most programs, Agilent `.ch`, Excel, AIA, mzML | Turns a photo of a printed chromatogram into a trace, which we cannot. Free to use, not open source. Its readers have so far been tested on simulated files, as its own page says |
| [ChromaTix](https://github.com/epb5030/chromatix) | Linux | AIA | A lab system with a shared database, versions and a reason for every change. Early. AGPL-3.0 |

## For people who write code

| | Language | Good to know |
|---|---|---|
| [chromatographR](https://github.com/ethanbass/chromatographR) with [chromConverter](https://github.com/ethanbass/chromConverter) | R | Alignment, peak tables across many samples, statistics straight after. GPL |
| [MOCCA2](https://github.com/Bayer-Group/MOCCA) | Python | Takes merged peaks apart by their diode array spectra, which we do not. MIT |
| [hplc-py](https://github.com/cremerlab/hplc-py) | Python | Fits overlapping peaks. Good teaching notes, and a [paper](https://doi.org/10.21105/joss.06270). GPL-3.0 |
| [rainbow](https://github.com/evanyeyeye/rainbow) | Python | A reader, not an analyser. Opens mass spectra, which we do not. Its published test files helped us check our own Waters reader. LGPL-3.0 |

How Isocratic, chromatographR, pyOpenMS and a script written with SciPy do on the same 360 runs with known areas, and how we set that up: [docs/accuracy.md](accuracy.md#against-other-free-software).

## Planning a gradient

[DryLab](https://molnar-institute.com/drylab/), ACD/Labs AutoChrom and ChromSword are the commercial names. Between them they cover temperature, pH, solvent mixtures and moving to another column. Isocratic plans one thing: another linear gradient of the same solvents on the same column, from two or three runs. It has been tried on simulated mixtures only. [What that means](plan.md).

[HPLC Simulator](https://github.com/pgboswell/hplc-simulator) is free, runs in a browser and is lovely for learning what each knob does.

## The program that came with the instrument

Empower, Chromeleon, OpenLab, LabSolutions and UNICORN control the instrument and hold the record that an inspector asks for. Isocratic does neither. It is for the hours after the run: reading the data at your own desk, checking a result a second way, making the figure, or getting back into runs whose licence is gone.

## Which one, then?

- **Regulated work, or running the instrument:** the vendor's program.
- **GC-MS, or finding out what a peak is:** OpenChrom.
- **All you have is a picture:** Peakly.
- **Hundreds of samples and statistics after:** R with chromatographR.
- **Merged peaks with different spectra:** MOCCA2.
- **You have the files, and want peaks, amounts and checks without a licence or a script:** that is what this one is for.

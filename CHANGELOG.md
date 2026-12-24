# What changed

## 0.2.0, December 2026

- **One verdict for every amount.** Review, Results, Checks and the report give the same answer and the same cause. A limit that many runs miss is one sentence with one picture, and a button to change the limit.
- **Easier to read:** units in every heading, words in place of BB and VV, the reason where a field is empty, and a warning sign only where a number in use is in doubt. The rest is said beside the peak.
- **Opens more:** DataApex Clarity `.prm`, Excel workbooks, OpenChrom tables, AIA files of mass spectrometers, a zip of several Agilent runs, runs that were stopped, two more kinds of Shimadzu `.lcd`, and text tables in more languages. A file is called damaged only when it is, and a refusal says what the file is and what to do instead. [Details](docs/readers.md)
- **Stacked runs** have a scale bar that holds. **Overlay** shows one run in black and the others in grey, and names the one you point at.
- **Amounts in names** are read as people write them: `5 mg per L`, `5mgL-1`, `10 mcg/mL`. Where the unit is not clear the amount stays empty.
- **Command line:** `isocratic run.cdf` is enough. `peaks` takes whole folders, thousands of runs, and writes one table with `--csv`. `watch` measures each new run as it lands in a folder. `table` prints, a dash reads from a pipe, every command has its own help, and the Tab key can finish names. [Details](docs/agents.md)
- **For agents:** a folder and a method are enough for a sequence. Answers name the peaks that no check looks at, and point to the tool that finds a wrongly labelled standard. A long call says how far it is and can be stopped. The tool list and the longest answers are shorter.
- **Names** in Polish, Czech, Turkish, Greek, Russian or Vietnamese are drawn in pictures. For Chinese, Japanese, Korean and Arabic a PNG says so in their place, and an SVG shows them.
- **Fixed:** on a narrow screen the name of a small peak could stand over its neighbour. A name now stays nearest to its own peak, or a thin line joins them. The list of runs in Overlay keeps off the peaks.
- **Fixed:** in text tables with a gap and rounded times, very narrow peaks after the gap came out up to 9% too low. Their areas were right. `spectra --nm` with a `--width` found no peaks. Runs side by side stand in the order of their numbers, 2 before 10, which the search for drift needs. Blanks and standards no longer count as what is usual.
- **Changed for scripts:** `amounts[].peak` counts from 1, like every other peak number. It counted from 0.

## 0.1.0, December 2026

The first version. In short:

- **Opens** Agilent ChemStation, MassHunter GC, OpenLab and EZChrom, Shimadzu LabSolutions, Waters MassLynx, Thermo Chromeleon 7, Cytiva UNICORN 6 and 7, Empower text, CSV and AIA/ANDI. [Details](docs/readers.md)
- **Finds and measures peaks** without settings, separates merged ones by fitting, and says when not to trust a number. [How accurate](docs/accuracy.md)
- **Amounts:** calibration curves, internal standards, preparations, bracketing, drift, impurities, content uniformity, and every sum shown. [Details](docs/sums.md)
- **How steady a result is,** and what would move it. [Details](docs/steady.md)
- **Spectra** of a diode array, from Agilent, Shimadzu and Waters files, as a map, any wavelength measured, and whether a peak keeps one spectrum. [Details](docs/spectra.md)
- **Many runs side by side,** with the ones that differ marked. [Details](docs/together.md)
- **The next gradient,** planned from two or three runs. [Details](docs/plan.md)
- **Exports** to Excel with live formulas, CSV, AIA, a printed report, and figures for a journal. [Details](docs/export.md)
- **For agents:** a command line and a server with 22 tools. [Details](docs/agents.md)

Known gaps: only the Mac app has been used by a person. The Windows and Linux ones are built from the same code but nobody has worked with them yet. The gradient planner has not been tried on a real mixture.

# What changed

## 0.1.0, not released yet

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

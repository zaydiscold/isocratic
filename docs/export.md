# Files for other programs

In the app: **Export** on the Results page, or **Figure** beside the chart for a single run. On the command line the ending decides:

```sh
isocratic export sequence.isocratic results.xlsx
isocratic export sequence.isocratic results.csv
isocratic export run.ch run.cdf
```

Agents have the tool `export_file`. An existing file is never replaced. A sequence of several runs makes one `.cdf` for each, numbered.

## Excel workbook (`.xlsx`)

The calibration, the amounts, the content of each sample, impurities and content uniformity are **live formulas** with their results stored beside them. Change an area or a standard and a spreadsheet works everything out again. A program that only reads sees the stored results.

Text from a file is always stored as text. A sample called `=1+1` stays a name.

The peak areas themselves are numbers, because the trace is not in the workbook. A standard that is left out, or a hand edit, has to be changed in Isocratic.

## Tidy table (`.csv`)

One row for each run and compound, with the same columns every time, for R, pandas or a database. UTF-8 with a mark that Excel understands. Text that starts like a formula gets a quote in front.

## AIA/ANDI (`.cdf`)

The exchange format of chromatography software (ASTM E1947), as classic netCDF. It holds the trace, the peak table with baselines, and the sample details.

- Times are in seconds and areas in signal unit × seconds, as the format wants them.
- The time of every point is written out too. OpenChrom otherwise rounds the step between points and shifts late peaks.
- The format stores 32-bit numbers, so a value keeps about 7 digits.
- A date that could mean two days is left out, and the export says so.

## How it was tested

- **AIA.** An Agilent run of 4,799 points was exported and read by SciPy and by `ncdump`, which share no code with this program. All points, times and the three areas agree. `isocratic compare` on the new file shows 0.00% difference for every area, height and baseline.
- **Workbook.** Fourteen projects (three curves with three weightings, internal standard, one point, brackets, impurities, uniformity) were exported, their stored results removed, and every formula worked out again by LibreOffice. All agree to 8 digits or better, apart from errors close to zero percent, where the largest relative difference was 2 in a million. openpyxl opens all of them. For the reference file the slope is 9.95306122449 and the intercept 0.36122448980.
- **In the app.** `apps/web/page/test/export.test.mjs` takes each file from its menu and reads it back.

## Not proven

We had no Empower, OpenLab, Chromeleon, OpenChrom or Excel to import into. The files follow the published formats and open in the independent readers above, and that is all that was shown.

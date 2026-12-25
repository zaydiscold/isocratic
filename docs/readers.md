# Opening instrument files

People get locked out of their own runs when a licence ends, a computer dies or they leave the lab. This page says which files Isocratic opens, how each reader was checked, and where it stops. How to get the files in the first place: [get-your-files.md](get-your-files.md).

Three rules hold for all of them. A file that cannot be read with certainty is refused, with a sentence that says how to export it. It is called damaged only when it is: cut short, or not adding up. And whatever a file holds that is not shown is named in a note beside the run.

## What is read

| File | What you get | What you do not get |
|---|---|---|
| UNICORN 6 and 7 result, `.zip` | Every curve, in ml from the injection. UV at 280 nm first. Fractions, injection, UNICORN's own peaks | Column data, evaluations |
| UNICORN text, `.csv` or `.txt` | The same curves, in ml, CV or minutes, as the file says | UNICORN's peaks |
| LabSolutions `.lcd`, `.gcd` | Every chromatogram, diode array spectra, sample, time, operator | Mass spectra, LabSolutions' own peaks |
| MassLynx `.raw` folder, or a zip of one or more | Every detector trace, diode array spectra, sample, time, operator | Mass spectra. Pressure, solvent, flow and temperature are named in a note |
| Chromeleon 7 `.cmbx` | Every signal of every injection | The unit of a signal, Chromeleon's own peaks, sequence details |
| OpenLab `.dx`, `.rslt`, `.sirslt` | Every detector trace of every run, and diode array spectra | Pressure and temperature, results |
| ChemStation `.D`, `.uv` | Every `.ch` trace, diode array spectra (`.uv`), and the peaks in its text or XML report. A run that was stopped or is still going opens as far as it got | Mass spectra |
| DataApex Clarity `.prm` | Every detector trace as recorded, with its unit and wavelength, diode array spectra, sample, date | Clarity's own peaks, and traces changed afterwards in Clarity. Pressure and the like are named in a note |
| AIA/ANDI `.cdf` | The trace and the peak table. From a mass spectrometer's file, the sum of all masses over time | Mass spectra |
| mzML | Every chromatogram: UV detector first, then total ion current, base peak, single ions and transitions. Where a file lists none, the total ion current is put together from its spectra | Spectra, mass or UV. Pressure and flow are named in a note. |
| Excel `.xlsx`, `.xlsm` | One run for each sheet with columns of time and signal | Hidden sheets, formulas that were never worked out, charts |
| OpenChrom text, `.csv` | The signal. Several masses or wavelengths are added up, and a note says so | Its column of retention indices |
| EZChrom text, `.asc` | Every channel | |
| LabSolutions, Chromeleon, Empower text, CSV | Traces, and the peak table where LabSolutions prints one | |

**Text and sheets.** Time in one column, signals after it. Each signal may have a time column of its own. Points or commas as decimal marks and clock times such as 1:05.2 are understood, and so are the text encodings of Windows and Excel. The heading of the time column may be in English, German, French, Spanish, Italian, Portuguese, Dutch, Chinese, Japanese or Korean. When a time could be minutes or seconds and nothing says which, a note tells you what was assumed.

When a printed page header or a comment stands in the middle of a trace and the time goes on in step after it, the run is read on to its end. A cell with a formula whose result was never saved is not guessed: the workbook is refused with the name of the cell. Open it in Excel or LibreOffice, save it, and it opens.

Drop files or whole folders on the page, or choose them. Settings, logs and reports that lie beside a run are passed over. So are workbooks in a folder that also holds runs: they are mostly somebody's report. An archive, a zip of several run folders or a workbook with several runs shows a list, and you tick the ones you want. On the command line, `isocratic read week.cmbx` prints the list and `--injection 8` takes one, by number or by name.

A project saved from an archive holds the archive once, however many of its runs are open.

## Runs in millilitres

Protein purification is recorded against volume, because the flow changes during a run. Such a run stays in millilitres from the file to the report: the axis, the peak table, the settings, the exported tables. Its areas are signal times ml, for instance mAU × ml, as UNICORN gives them. Nothing is multiplied by 60 or turned into minutes behind your back.

- **Zero is the injection.** The file counts from the start of the method. UNICORN shows volumes from the injection, and so do we. What the system pumped before that has negative volumes, and a note says how much it was.
- **The points are moved to even steps.** When the flow changes, so does the volume between two points. The new step is the one at which the first half of the volume was recorded, and each new point is the mean of the trace around it. Areas survive this. A note says that it happened and gives the step.
- **Fractions are ticks below the trace.** The panel of a peak lists the marks between its start and its end. The volume between the detector and the collector is not known to us and not taken into account.
- **Minutes and millilitres do not mix.** A method belongs to one of them: that of its first standard, or of the first run. A run on the other axis is shown with automatic settings. It gets no amounts and one failed check that says why, and it is not drawn over the others. A message says so when the files are opened.

## How each reader was checked

The numbers on the right come from the instrument's own software or from a separate Python script that shares no code with ours.

| File | Checked against | Largest difference |
|---|---|---|
| UNICORN 7 result, 20 curves | The file's own 20 peak areas, by the trapezoid over the original points | 0.026% |
| The same after moving to even steps | Area under the whole curve, 22,597 points | under 0.2% |
| `.lcd`, 3 detectors, 3,359 points each | LabSolutions' text export of the same file | 0.0005 mV, the rounding of the text |
| `.lcd` with a diode array, one analogue trace | LabSolutions' text export | 0.0005 mV |
| `.lcd`, 4,689 spectra of 328 wavelengths | LabSolutions' own table of them, 1,537,992 numbers | none |
| MassLynx, 3 traces of 24,001 points and the spectra they were taken from | Each other: the mean of our spectra over 4.8 nm against the trace MassLynx recorded there. This fixes both the wavelengths and the unit | 0.12% at the top of the tallest peak |
| MassLynx, 3,001 spectra of 190 wavelengths | The table another reader, [rainbow](https://github.com/evanyeyeye/rainbow), publishes for that file, 570,190 numbers | none |
| `.gcd`, 66,255 points | Count, first and highest value from the separate script | none |
| `.cmbx`, 9,241 points | Chromeleon's text export of the same injection | 0.000001 |
| `.cmbx` packed another way, 3,601 points | Chromeleon's AIA export of the same run | 0.0000005 |
| Clarity `.prm`, two runs, 6,888 and 2,046 points | Clarity's own AIA export of the same runs | none in the signal, 0.0000014 min in the times |
| Clarity spectra, one run | The two traces Clarity recorded at 220 and 254 nm in the same file, by how closely they follow each other | Correlation 0.9995 and 0.9994 |
| `.lcd` from an older LabSolutions and `.lcd` from a Greek computer, 424 and 7,502 spectra | The highest value of each spectrum, which LabSolutions stores in the same file | none |
| Excel, seven sheets of a published workbook | The same cells read with openpyxl | none in the signal, 0.0017 min in the times, from moving points to even steps |
| mzML from Agilent, SCIEX, Shimadzu, Thermo and Waters instruments, 9 published files, 81 traces | Count, ends, highest and lowest value of the same arrays, unpacked with Python's own library | none in the 55 with even times. The 26 with uneven ones are drawn again at even steps, and a note says so |

**Not checked yet.** The Empower text reader has not been checked against a real export yet. Of the mzML files, none had a UV trace: that part is tested on a file we wrote ourselves.

On its own baselines, UNICORN's largest peak in that result comes out the same to 0.01%. With ours it is 3.360 instead of 3.392 mAU × ml, because we start the baseline a little higher.

The `.cmbx` with 97 injections has one that never ran and one damaged pressure trace. All other signals open. The damaged one is left out and named.

**The tests.** `crates/core/tests/readers.rs` runs on small files that lie in the repository. `crates/core/tests/samples.rs` runs on the full ones, which are too large or not free to copy: put them in a folder and give it in `ISOCRATIC_SAMPLES`. Without it those tests do nothing. The browser tests are in `apps/web/test/readers.test.mjs`.

**Broken files.** Each reader is fed its own file cut short at 40 places and with bytes changed 200 times. It may refuse or read, but never crash. No member of an archive may unpack to more than 256 MB, nor all of one UNICORN result, one workbook or one Clarity file to more than 512 MB, so a zip bomb is refused.

## How the files are built

- **UNICORN result.** A zip with 64-bit sizes. `Chrom.1.Xml` lists the curves. Each curve is a zip of its own, followed by padding, with volumes and values as 32-bit floats. When a curve promises more points than it holds, that curve is left out and named.
- **`.lcd` and `.gcd`.** A compound file, the container old Office documents used. Each channel stores differences between neighbouring points in one to a few bytes, or plain numbers in a `.gcd`. The factor that turns counts into mV stands in two places. When they disagree the channel is refused. Diode array spectra are packed the same way, one record for each, with a table of wavelengths beside them. The diodes do not stand at even steps, so each keeps its own wavelength. The time zone in the file ignores summer time, so times are given in UTC.
- **MassLynx.** A folder. `_CHRO001.DAT` and so on hold pairs of time and value, and `_CHROMS.INF` names them. Absorbance counts in millionths and is shown in mAU. `_FUNC001.DAT` holds the scans of a detector, six bytes for each pair of wavelength and absorbance, `_FUNC001.IDX` says where each scan starts, and `_FUNCTNS.INF` whether it is a diode array or a mass spectrometer. The files that matter are packed into one, always in the same order, and that is what gets the fingerprint and goes into a project. Mass spectra are not even read.
- **`.cmbx`.** A zip with `header.xml` and one member per signal. Points are stored at even steps, as pairs, or packed with LZMA2, for which we wrote our own unpacker.
- **Clarity `.prm`.** A short head, then one tree of named branches and values. The points are 32-bit floats packed with gzip, at an even step. A file from Clarity versions that wrote another layout is recognised and refused.
- **Excel.** A zip of XML. Each sheet is turned into text, one line for each row, and read like a CSV, so a workbook and the CSV saved from it give the same run.
- **ChemStation tables.** `REPORT01.CSV` is a list of peaks and looks like a trace: time and a number. It is recognised by its columns and refused, with a hint to the `.ch` file beside it.
- **Diode-array text from LabSolutions.** Some versions write these wavelengths a thousand times too large for the unit they give. When a value is above 10,000 mAU, which no detector reaches, all of them are divided by 1,000 and a note says so. When the numbers are smaller but all whole, a note asks you to check.

## What it cannot do

- **Read masses, or the spectra inside a `.cmbx`.** They are named in a note. The spectra of Agilent, Shimadzu and Waters MassLynx open, see [spectra.md](spectra.md).
- **Read** UNICORN 5 and older and ÄKTA start (`.res`), older Clarity files, EZChrom `.dat`, Thermo Xcalibur `.raw`, SCIEX `.wiff`, PerkinElmer TotalChrom `.raw`, Varian Saturn `.SMS`, Hitachi D-7000, mass spectra of Agilent (`data.ms`), mzXML, GAML, Allotrope, and the spreadsheets `.xls`, `.xlsb` and `.ods`. Each of these is recognised and refused by name, with the way to export it. Older Shimadzu programs and Empower projects do not open either, and are not told apart from any other unknown file.
- **Take a trace out of a picture or a PDF.** Both are refused in words.
- **Say how high a light scattering peak from MassLynx is.** Beside such a trace the file gives a scale of 1,000, and we have nothing to check it against. The numbers are shown as they stand, with a note. Amounts from a calibration do not depend on it.
- **Tell the unit of a Chromeleon archive.** Heights are given in plain "units". The text and AIA exports do have it.
- **Vouch for every version.** The `.cmbx` reader was checked on files of two versions of Chromeleon 7, the `.lcd` and `.gcd` reader on six files, the MassLynx reader on six runs, the UNICORN archive on three results of versions 6 and 7, the Clarity reader on four files. If yours is refused or looks wrong, that is worth an issue.
- **Judge a volume trace as well as a time trace.** The peak finder was tuned on runs in minutes. A very smooth protein trace can bring many tiny peaks far below 0.1% of the area. When there are many of them, those under three times the noise are left out and a note says how many. For the rest, set a smallest height under Method when they are in the way.

# Getting your runs off the instrument computer

In most labs the data sit on one computer, in a program with one licence. You need them once on a stick or a shared folder. After that, any computer will do.

**Copy, never move.** Leave the originals where they are. Isocratic does not change a file it opens.

## Files you can copy as they are

| Program | What to copy |
|---|---|
| Agilent ChemStation, MassHunter GC | The whole `.D` folder of the run, not just the `.ch` inside. The folder also holds the spectra and ChemStation's own peak table |
| Agilent OpenLab CDS | The result set: a `.rslt` or `.sirslt` folder. Or a single `.dx` |
| Shimadzu LabSolutions | The `.lcd` (LC) or `.gcd` (GC) file |
| Waters MassLynx | The whole `.raw` folder of the run. Thermo's `.raw` is something else: a single file, which we do not read |
| DataApex Clarity | The `.prm` file of the run |
| Thermo Chromeleon 7 | A `.cmbx`, Chromeleon's own archive, if somebody has made one. If not, see below |

Then drop the files, or the whole folder, on Isocratic.

## Programs that keep the data in a database

These have no file to copy. Each writes one if you ask.

**Cytiva UNICORN 6 and 7.** In Evaluation, select one or more results in the Result Navigator, then *File, Export, To UNICORN, Entire Result*. You get one `.zip` for each result. ([UNICORN 7.0 Evaluation Manual](https://b3p.it.helsinki.fi/download/UNICORN7_Manuals/UNICORN7_Evaluation_Manual.pdf), section 6.3.) Open the `.zip` as it is, do not unpack it.

**Waters Empower.** It takes a method once, and a right click ever after.

1. In the project window, *File, New Method, Export Method*. On the Raw Data tab give a file name, tick the AIA file and choose a folder. Save.
2. From then on: on the Result tab select the data, right click, *Export*, and choose that method.

You get one `.cdf` for each channel. ([Waters, WKB65425](https://support.waters.com/KB_Inf/Empower_Breeze/WKB65425_How_Empower_exports_raw_data_in_AIA_format_to_import_into_similar_software).) The spectra of a diode array do not fit into AIA. Export a single wavelength. ([Waters, WKB6932](https://support.waters.com/KB_Inf/Empower_Breeze/WKB6932_I_cant_export_my_data_using_the_AIA_data_type).)

**Thermo Chromeleon 7.** In the Console, right click the sequence and choose *Export*. Take `.cmbx` if it is offered, or AIA. We found the Export command in [Thermo's release notes](https://knowledge1.thermofisher.com/@api/deki/files/100713/Release_Notes_-_Chromeleon_7.3.2_MUf_v2.pdf?revision=1) and AIA in [a user's answer](https://chromforum.org/viewtopic.php?p=147671), but no public page with the exact words for `.cmbx`. If you have it open, tell us.

**Thermo Xcalibur, SCIEX and other mass spectrometers.** Convert the run to `.mzML` with [msconvert](https://proteowizard.sourceforge.io/). Its settings can stay as they are. Isocratic opens its chromatograms, not the spectra.

## When the file itself does not open

Nearly every program writes AIA, also called ANDI or `.cdf`. It holds one trace and its times, and sometimes the peak table.

- **DataApex Clarity, when a `.prm` is refused.** Older versions wrote another kind. In the chromatogram window, *File, Export, Export Chromatogram*, and choose AIA. No peak table comes along. ([Clarity manual](https://www.dataapex.com/documentation/Content/Help/030-chromatogram/030.010-file/030.010-export-chromatogram.htm).)
- **OpenLab CDS, when you cannot reach the folder.** In the processing method, *Tools, Post Processing Plugins*, add the AIA export, tick *Run plugin* and choose a folder. One `.cdf` for each signal. ([OpenLab help, 2.8](https://openlab.help.agilent.com/2.8/en/mergedProjects/DataAnalysis/11015796363-1-54043206835275531-7.htm).)
- **LabSolutions, when an `.lcd` is refused.** *File, Export Data, Export Data as ASCII*, or save it as AIA.
- **Anything else.** Look for AIA, ANDI, netCDF or CDF in the export menu. If there is none, a text file or an Excel sheet (`.xlsx`) with one column of times and one of signal opens too.

**Several runs at once.** Pack their folders into one `.zip`. Isocratic lists the runs inside and you choose. That works for Agilent, OpenLab and MassLynx folders. A `.rar`, `.7z` or `.gz` has to be unpacked first, and so has a `.zip` around a single `.lcd`, `.prm`, `.cdf` or text file.

**Mass spectrometers.** Isocratic draws traces, not spectra of masses. Export the total ion chromatogram as AIA/ANDI, or as text with time and signal.

**Choose AIA over text when you have both.** Text is often rounded, and a coarse step shows in small peaks. Isocratic tells you when it does.

## If it refuses

It says why, and what to export instead. Then please [send us the file](https://github.com/zaydiscold/isocratic/issues/new?template=file.yml), if you are free to share it. Everything on that page is public, and instrument files often hold sample names, operators and folder paths.

Menus as described by the pages linked here, read on 23 December 2026. Your version may word them differently.

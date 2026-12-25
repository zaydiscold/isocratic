# What changed

## 2.0.0, December 2026

Isocratic is now written in [Blood](https://github.com/anomalyco/blood), all of it: the engine, the page, the command line and the desktop apps. Opening, measuring and saving work as before, and 15,726 recorded calculations of 1.0.0 come out the same. Around that there is a good deal more.

- **Calculate,** a new page with 50 calculations, each asked as a chemist would ask it and each starting from the runs that are open. Overlapped peaks told apart by their spectra, one compound followed from run to run, retention corrected by references, a method moved to another column, maps of gradient and temperature, which runs to make next, fractions to pool, size exclusion, simulated distillation, validation, two methods compared, control charts. [All of them](docs/inside/calculate.md)
- **The method holds more:** rules for every run, checks and result columns of your own, an internal standard for each compound, one amount for a group of peaks, a confirming signal or spectrum, cubic, power and point-to-point curves, means of replicates, standards from another sequence. Each is shown, changed and removed on the Method page. [Details](docs/inside/method-fields.md)
- **Reasons and a review.** A change by hand can carry its reason, on the Audit trail page and beside the peak. Somebody else can note that they looked at it all, and the page says when that no longer holds. It records a typed name and is not an electronic signature. [Details](docs/inside/reasons.md)
- **Blanks:** the method can take the blank before each run off its trace, and a run can name its own.
- **Moving in from other software:** compounds, levels and sequences out of a Chromeleon backup, results of another program laid beside ours, compound lists read and written. [Details](docs/inside/moving-in.md)
- **Faster.** 1,000 files on the command line took 4.7 seconds and take 1.8. New amounts after a peak was changed by hand took 162 ms and take 4, on a trace of 300,000 points. [Every number](BLOOD.md)
- **Smaller.** The Linux package is 2.1 MB, it was 4.0. The Windows installer is 2.2 MB, it was 3.3. The Mac app is 2.4 MB, it was 3.1. The first visit to the web page loads 775 KB, it was 826.
- **For agents:** three more tools, `calculate`, `export_figure` and `print_report`, 28 in all.
- **Python:** the engine as a package, a wheel for each system. [Details](docs/inside/python.md)
- **Opens mzML:** the chromatograms in it, from a UV detector, the total ion current, single ions and transitions, numpress included. Not the spectra. [What is read](docs/readers.md)
- **Runs that were cut in two:** a page header of four lines or more in the middle of a text file ended the run there, and only the longer part was read. The run now goes on after it. A colon in such a header made the times count as minutes, whatever the heading said. It no longer does.
- **Excel:** a formula whose result was never saved left a hole in the trace, and a straight line stood in for it. The file is now refused, with the name of the cell. A workbook that holds one sheet twice is refused too. Units and headings written in every way XML allows are read, such as `&#181;AU`.
- **Hand baselines** that measure several peaks as one say so on the peak.
- **Numbers no detector gives:** one reading near 1e308 hid every peak. It is now named and bridged like any other stray reading.
- **Times counted from long ago,** such as minutes since 1970, made the program run without end when two peaks overlapped.
- **For scripts:** `isocratic schema` describes every command, option, exit code and tool as JSON, and `isocratic call` runs any tool from a shell. `--summary` gives the short answer for `peaks`, `watch`, `compare`, `process`, `demo`, `explain`, `diff`, `together` and `plan`. `isocratic try` shows what a change would do before anything is saved, `isocratic report` writes a page to print, and `isocratic help skill` prints one page of instructions to hand to an agent. `trace`, `help` and `version` take `--json`, and a project or a plan can come through a pipe. [Command line and agents](docs/agents.md)
- **One rule for files in every tool:** a file you name is opened wherever it lies. A file that a project names is opened only inside the folder of that project, links followed first, unless the call says `allow_outside: true`. A link inside a run folder could lead out of it before, and `verify_project` did not ask. Both are closed.
- **Units and next steps:** short answers name the unit of every area, time and amount. `compare_two_runs` called the unit of the signal the unit of the area. An unknown command, a wrong argument and a standard without an amount in its name now say what to do next.
- **The website speaks to programs:** [robots.txt](https://isocratic.zayd.wtf/robots.txt), [llms.txt](https://isocratic.zayd.wtf/llms.txt) and every page of the documentation as plain text.
- **The page appears before the engine has arrived,** and the browser keeps the engine between visits. The single file for offline use has an address of its own, isocratic.zayd.wtf/isocratic.html.
- **Licence:** the GPL, version 3 or later, in place of the MIT licence. Use stays free for everybody, companies included. Whoever passes on a changed version passes on its source.

**Put right, so some numbers and words can differ from 1.0.0:**

- A later blank no longer clears an earlier failure, and each check is held to the samples it governs.
- Every request with a number means the same run. An explanation says whether the result may be used.
- Missing readings stay marked through every export.
- Two specimens with one name are not repeats.
- Height and area are named rightly in impurity results.
- Splitting a short peak on a curved baseline no longer gives an empty area.
- Renaming a compound to its own name no longer drops its amounts. A word typed for a number no longer empties the cell.
- A damaged project no longer replaces the one that is open.
- A project saved on the command line opened in the app with a warning that somebody had changed it, when nobody had. A file 1.0.0 saved opens without it now too.
- In a folder of 1,000 test files, 58 part from 1.0.0 in the last digits, by at most 8 parts in a million million.

## 1.0.0, December 2026

The first version meant for everybody.

- **Finding your way.** "What do you work on?" on the opening page starts you with an example from your kind of lab: drug assay, peptides, proteins, GC, food and water, or teaching. "Show me around" is a tour of seven stops. "Start from a usual method" fills in the limits of USP, ICH Q3A and Q3B or ICH M10 and names the source of each. [Start here](docs/start.md)
- **New logo, and an opening.** One dark band parts into colours, and each runs in a straight line to its peak. It takes under two seconds, and any click or key goes straight past it.
- **Faster.** A run of 1.5 million points took 4.4 seconds and takes 0.4, and its areas are closer to the truth. Large text tables open faster.
- **Compare:** runs in AU and mAU are converted. A peak that is cut off, stands at the edge or has a gap in it is called "not sure". The size of the injection is told even when many peaks changed.
- **Never mixed:** a standard of another channel or another unit no longer enters a curve, and a blank of another unit is no longer taken off. Both are named.
- **Verdicts that were too kind.** An impurity over its limit, a fault in the internal standard, an amount below the lowest standard and a negative amount now mark the sample. Content uniformity is not judged on amounts that cannot be used. Each bracket is judged by its own curve.
- **Impurities** are shown with as many decimals as their limits have. A sample stays in the list when it is no longer the reference.
- **Report:** says why content uniformity could not be judged, and gives the state of every sample that is not simply usable.
- **Calibration** says what a change of the curve did to the slope and to an amount. When it did nothing, it says that.
- **Reading:** times below zero are read right. A channel given by its number or its name opens the same one everywhere.
- **Peaks:** dips beside a peak keep their area, and a ladder of many even peaks is no longer taken for ripple.
- **Together:** a run that lost its largest peak is lined up with the others, so what it lost can be named.
- **Copy table** on Impurities, Uniformity, Repeats and Against the instrument copies the table you are looking at. It copied the amounts.

**Numbers can differ from 0.2.0** for very long runs, for dips, and for sequences that mixed channels or units. A saved project is measured again when it opens.

What we know is still wrong or weak: [known issues](docs/known-issues.md). It is not validated for regulated work, and it does not control instruments.

## 0.2.0, December 2026

- **Compare,** a new page that sets one run against another, peak by peak: what is new, what is gone, what is larger or smaller, and the purity in both. It lines the runs up first and takes out a larger injection. A peak that could be hidden is called "not sure", not "gone". Simulated peptide, antibody, oligonucleotide, methamphetamine and nicotine runs to try it on. `isocratic diff` in a terminal, `compare_two_runs` for agents. [Details](docs/two.md)
- **Broad peaks,** such as proteins that take a minute to come out, are found. Of 100 simulated runs with one broad peak in noise, 41 used to come back empty without a word. Now none do.
- **Checks that no longer pass by mistake.** A tablet without a result fails content uniformity, where it used to be left out. One injection loaded under two names is named, and no longer counts as a repeat or a second tablet. A dip is no longer given an amount where the standards give a peak. The internal standard is no longer counted as an impurity. Checks that scatter, a clipped peak and merged peaks that could not be told apart now mark the sample.
- **One verdict for every amount.** Review, Results, Checks and the report give the same answer and the same cause. A limit that many runs miss is one sentence with one picture, and a button to change the limit.
- **Easier to read:** units in every heading, words in place of BB and VV, the reason where a field is empty, and a warning sign only where a number in use is in doubt. The rest is said beside the peak.
- **Ask,** a panel where a language model of your choice answers questions about the open runs from the engine's own numbers. It runs on your computer, or at a company with your own key. It is off until you set it up, is never sent your files, and cannot change a result. It has been tried with one small model on a Mac, which made mistakes, and with stand-ins for the companies. [What it sees and sends](docs/assistant.md)
- **Peaks in hard places:** a small peak on the tail of a large one is measured from that tail. Peaks on moving ground are measured from that ground. Dips are named, and counted as peaks with `--dips`. Slow waves, spikes, dropouts, ripple and flat tops are told apart from peaks. [How accurate](docs/accuracy.md)
- **Opens more:** DataApex Clarity `.prm`, Excel workbooks, OpenChrom tables, AIA files of mass spectrometers, a zip of several Agilent runs, runs that were stopped, two more kinds of Shimadzu `.lcd`, and text tables in more languages. A file is called damaged only when it is, and a refusal says what the file is and what to do instead. [Details](docs/readers.md)
- **Stacked runs** have a scale bar that holds. **Overlay** shows one run in black and the others in grey, and names the one you point at.
- **Amounts in names** are read as people write them: `5 mg per L`, `5mgL-1`, `10 mcg/mL`. Where the unit is not clear the amount stays empty.
- **Command line:** `isocratic run.cdf` is enough. `peaks` takes whole folders, thousands of runs, and writes one table with `--csv`. `watch` measures each new run as it lands in a folder. `table` prints, a dash reads from a pipe, every command has its own help, and the Tab key can finish names. [Details](docs/agents.md)
- **For agents:** a folder and a method are enough for a sequence. Answers name the peaks that no check looks at, and point to the tool that finds a wrongly labelled standard. A long call says how far it is and can be stopped. The tool list and the longest answers are shorter.
- **Never mixed:** runs in AU and runs in mAU, or in any two units, no longer share a curve. They get no amount and a failed check. A copy of a standard no longer passes as an independent check.
- **Damaged and hostile files** are refused in a sentence. Small files built to fill the memory no longer do. If the engine stops, your open work stays.
- **New icon.**
- **Names** in Polish, Czech, Turkish, Greek, Russian or Vietnamese are drawn in pictures. For Chinese, Japanese, Korean and Arabic a PNG says so in their place, and an SVG shows them.
- **Fixed:** on a narrow screen the name of a small peak could stand over its neighbour. A name now stays nearest to its own peak, or a thin line joins them. The list of runs in Overlay keeps off the peaks.
- **Fixed:** in text tables with a gap and rounded times, very narrow peaks after the gap came out up to 9% too low. Their areas were right. `spectra --nm` with a `--width` found no peaks. Runs side by side stand in the order of their numbers, 2 before 10, which the search for drift needs. Blanks and standards no longer count as what is usual.
- **Fixed:** an Excel workbook with a one-point calibration counted a standard of 0. A failed check was easy to miss on a phone, and now stands above the list of runs.
- **Changed for scripts:**
  - The tables of amounts and peaks (`table`, `export_table`) have their units in the headings, `Area (mAU x s)` where it said `Area`, and two new columns, `Verdict` and `Why`. Read columns by name, not by place. `export` to `.csv` is as it was.
  - `related.peaks[].peak` counts from 1 as well.
  - `amounts[].peak` counts from 1, like every other peak number. It counted from 0.

**Numbers can differ from 0.1.0** for small peaks on a tail, on a solvent step or on a baseline that moves. On our 1,021 peaks on steep steps, 965 now come out within 5%, where it was 920. A few real files came out further from the instrument's own areas than before: [which ones](docs/accuracy.md). A saved project keeps its hand edits but is measured again when it opens, so compare before you mix results of the two versions.

Known gaps: a long baseline shared by many merged peaks is drawn straight and can make areas far too large. It gets a warning, no cure. Only the Mac app has been used by a person, not the ones for Windows and Linux. The gradient planner has not been tried on a real mixture.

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

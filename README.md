[![BloodPkg](https://bloodpkg.org/badge/zaydiscold/isocratic.svg)](https://bloodpkg.org/pkg/zaydiscold/isocratic/)

<div align="center">
  <img src="docs/images/icon.svg" alt="" width="88" height="88" />
  <h1>Isocratic</h1>
  <p><strong>Open your chromatograms without the vendor's software.</strong><br/>
  Isocratic reads chromatography files and measures peaks, calibration curves, amounts and system suitability checks.<br/>
  It runs as one web page, as a Mac, Windows or Linux app, and on the command line. Free, open source, and your files stay on your computer.</p>

  <p>
    <a href="https://isocratic.zayd.wtf/"><strong>Open in browser</strong></a> &nbsp;·&nbsp;
    <a href="https://github.com/zaydiscold/isocratic/releases/latest"><strong>Download</strong></a> &nbsp;·&nbsp;
    <a href="docs/start.md"><strong>Which page do I need?</strong></a> &nbsp;·&nbsp;
    <a href="docs/agents.md"><strong>Command line and agents</strong></a> &nbsp;·&nbsp;
    <a href="docs/accuracy.md"><strong>How accurate is it?</strong></a> &nbsp;·&nbsp;
    <a href="docs/compare.md"><strong>What else is there?</strong></a>
  </p>

  <p><strong>What it does.</strong> Isocratic reads a chromatogram saved by instrument software and turns the trace into peaks with areas, heights and system suitability measures. It builds calibration curves, reports amounts in the unit you ran in, checks standards and samples, and shows diode array spectra.</p>
  <p><strong>Agent friendly.</strong> Everything works from the command line, and Claude, Codex, Cursor or any other agent can drive it end to end: read a folder of runs, find the peaks, build the calibration, work out the amounts, check them, and write the Excel file or a project for you to open. <a href="docs/agents.md">28 tools, set up with one line</a>.</p>
  <p><strong>What it opens.</strong> Files from Agilent ChemStation and OpenLab, Shimadzu LabSolutions, Waters MassLynx, Thermo Chromeleon 7, Cytiva UNICORN, DataApex Clarity, Waters Empower text, OpenChrom, EZChrom, AIA/ANDI <code>.cdf</code>, CSV and Excel. <a href="#what-it-opens">The full list</a> is below.</p>
  <p><strong>Start in one minute.</strong> On the web, open <a href="https://isocratic.zayd.wtf/">the web version</a> and choose <em>Try the demo</em>. On Mac, Windows or Linux, download the app from <a href="https://github.com/zaydiscold/isocratic/releases/latest">Releases</a> and open it. On the command line, download <code>isocratic-cli</code> from Releases, then run <code>isocratic demo</code>.</p>
  <p><strong>What it does not do.</strong> It does not control instruments. It is not validated for GMP release work or other regulated use. It does not read native Empower files or Thermo Xcalibur <code>.raw</code> files.</p>

  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/review-light.png" />
    <img src="docs/images/promo.gif" alt="A coloured band parts into five and each becomes a peak. A coffee run with every peak named and measured. Two overlapping peaks, each with its own fitted curve. Fourteen runs stacked and overlaid. A fresh and a heated peptide, two batches of ecstasy tablets and two bags of methamphetamine compared. Thirty lots side by side, four of them odd. A map of spectra. A gradient dragged over a map while the predicted peaks move. Calibration, checks, sequence and method." width="100%" />
  </picture>
  <sub>Filmed from the app itself, with its built-in examples.</sub>
</div>

---

A chromatograph draws a line. Turning that line into "41 mg of caffeine per litre" usually takes software that is sold with the instrument, licensed per seat, and gone when you leave the lab. Isocratic does that part for free, shows its working, and never sends your files anywhere.

- **Nothing to set up.** Drop a folder in. Noise, peak width and baseline are measured from each run, and you only touch a setting to overrule it.
- **Reads what you already have.** Files from Agilent ChemStation, OpenLab and EZChrom; Shimadzu LabSolutions; Waters MassLynx and Empower text; Thermo Chromeleon 7; Cytiva UNICORN; DataApex Clarity; OpenChrom; plus CSV, Excel and AIA/ANDI `.cdf`, the exchange format nearly every other program can write. [The whole list](#what-it-opens) is below.
- **Counts in the unit you ran in.** A protein purification is measured in millilitres. Its axis, widths and areas stay in millilitres, and it is never quietly mixed with runs in minutes.
- **The raw trace is never touched.** Moving a baseline, splitting a peak or leaving out a standard is stored as an instruction and replayed on top, so everything can be undone and seen later.
- **Merged peaks keep their own area.** Where a cut at the valley would give one peak's tail to the next, Isocratic fits a curve to each. When the curves do not match your data, it says so and cuts instead.
- **It says when not to trust it.** A bent baseline, a saturated detector, a hidden shoulder, a run that came out late: each gets a sentence in plain words, beside the number it affects.
- **It says how steady a number is.** Every amount is worked out again in the other ways a careful person might have chosen. If they agree, it says so. If the number hangs on a choice, it says which one, and shows every step of the sum. [How](docs/steady.md).
- **It judges each compound on its own.** When the caffeine check fails, caffeine is marked as not usable and theobromine is not. [How](docs/sums.md).
- **Every result can be traced.** Each source file has a SHA-256 fingerprint, every action goes into a log, and each save seals the method, amounts and hand edits with it. Change one of them outside the app and Isocratic says so, on screen and in the report. That catches slips and casual edits, not a determined forger. [What it can and cannot do](docs/methods.md#records).
- **Ask, if you want to.** A panel where a language model of your choice answers questions about your results from the engine's own numbers. It runs on your computer, or at a company with your own key. It is off until you set it up, it is never sent your files, and it can suggest but not change anything. [What it sees and sends](docs/assistant.md).
- **More than fifty calculations on one page.** Resolve overlapped peaks by their spectra, move a gradient to another column, plan the next runs, pool fractions, validate a method, compare two methods, read a Chromeleon backup. Each starts from your open runs, shows its formula and says where it stops being valid. [All of them](docs/inside/calculate.md).
- **Why, beside what.** Every change by hand can carry its reason, and a second person can note that they looked. Both are sealed in the audit trail. [How](docs/inside/reasons.md).
- **Written in [Blood](https://github.com/anomalyco/blood),** page included. 1,000 files in 1.8 seconds, and new numbers 4 ms after you fix a peak by hand. [How much faster and smaller](BLOOD.md).
- **One engine everywhere.** Desktop, browser, command line and agents run the same engine and give the same number, down to the last digit. A test checks that.

<details><summary><strong>The full minute</strong>: real files opened, a baseline dragged, the sums behind a number</summary>

<img src="docs/images/film.webp" alt="A tour in 62 seconds: files from three makers open in one window. A baseline is dragged and the amount follows. The sums behind the amount. Thirty runs side by side with the odd ones named. Spectra as a map of time and wavelength. A gradient dragged over a map while the predicted peaks move." width="100%" />

</details>

<img src="docs/images/review-light.png" alt="A coffee extract open in Isocratic: fourteen runs on the left, all of them as rows of light and dark above the chart, the caffeine peak filled in, its amount and calibration curve on the right." width="100%" />

<table>
  <tr>
    <td width="50%"><img src="docs/images/merged-peaks.png" alt="Two merged peaks, each with its own fitted curve" /><br/><sub><strong>Merged peaks.</strong> Each gets its own curve and its own area.</sub></td>
    <td width="50%"><img src="docs/images/stacked-dark.png" alt="Fourteen runs stacked, in dark mode" /><br/><sub><strong>A whole sequence at a glance.</strong> One row per run, brighter where more was detected.</sub></td>
  </tr>
  <tr>
    <td colspan="2"><img src="docs/images/compare.png" alt="A fresh peptide above the line and a stressed one below it, with the new and larger impurities in orange" /><br/><sub><strong>One run against another, peak by peak.</strong> What is new, what is gone, what grew, and the purity in both. <a href="docs/two.md">How</a>.</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/spectra.png" alt="Wavelength against time in colour, with the trace above and one spectrum at the side" /><br/><sub><strong>Diode array spectra.</strong> Measure at any wavelength, and see whether a peak is one substance from front to tail.</sub></td>
    <td><img src="docs/images/together.png" alt="Fourteen runs as strips, lined up, with the ones that differ marked" /><br/><sub><strong>Many runs side by side.</strong> Lined up, with a word on which differ and where.</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/calibration.png" alt="Two calibration curves, with the error of every standard below" /><br/><sub><strong>Calibration.</strong> Click a standard to leave it out and see what changes.</sub></td>
    <td><img src="docs/images/checks.png" alt="System suitability table with one failed check" /><br/><sub><strong>System suitability.</strong> What failed comes first.</sub></td>
  </tr>
  <tr>
    <td colspan="2"><img src="docs/images/plan.png" alt="A map of gradients by length and start with the safe ones in green, beside the predicted chromatogram and its gradient" /><br/><sub><strong>The next gradient, before you inject it.</strong> Two or three runs say how every other gradient would do. <a href="docs/plan.md">How often that is right</a>.</sub></td>
  </tr>
</table>

## How accurate is it?

We made 1,000 runs with 16,322 peaks whose true area is known, added noise and drift, and let the engine have a go without telling it anything. They were not used to develop it.

| | Typical area error |
|---|---:|
| Separate peaks, over 1,000 times the noise | 0.01% or less |
| Separate peaks, 100 to 1,000 times the noise | 0.06% to 0.08% |
| Separate peaks, 10 to 100 times the noise | 0.32% to 1.32% |
| Merged peaks, 100 to 1,000 times the noise | 0.13% |
| The same with a peak shape the engine was not built for | 0.59% |
| If every pair were cut at the valley instead | 1.06%, or 0.75% with the other shape |
| Peaks reported that are not there | **0** |

Where it is weak: on 1,021 peaks sitting on steep solvent steps, one in twenty is off by more than 5%, mostly with a warning, and it reported 18 false peaks, each with a warning. Two peaks closer than a resolution of 0.6 mostly look like one to it, without a word.

On a real Agilent run that anyone can download, the two largest peaks come out within 0.04% of the instrument's own numbers. The small ones differ by up to 12%, because the two programs lay the baseline differently. With the baseline drawn where the instrument drew it, all eight agree to better than one part in a million.

Against other free software on 360 runs with known areas, Isocratic without any settings is level with a SciPy script tuned for the job and ahead of pyOpenMS. The full tables, the weak spots and the scripts are in [docs/accuracy.md](docs/accuracy.md).

## Start

**Browser.** Open [the web version](https://isocratic.zayd.wtf/) and choose *Try the demo*. To work offline, keep [this single file](https://isocratic.zayd.wtf/isocratic.html) and double-click it. The site counts how often the page is opened, from which site and which country. It stores no address and no cookie, and a saved copy counts nothing.

**Desktop.** Get it from [Releases](https://github.com/zaydiscold/isocratic/releases/latest). The apps are not signed with a paid certificate yet. The Mac app is for Apple chips: on an Intel Mac, use the browser version or [1.0.0](https://github.com/zaydiscold/isocratic/releases/tag/v1.0.0). The first time, go to *System Settings, Privacy & Security* and choose *Open Anyway*. On Windows, choose *More info*, then *Run anyway*. The engine and the command line are tested on Mac, Windows and Linux with every change. The Windows and Linux apps are installed, opened and used by a script on real machines before a release, but so far only the Mac app has been used by a person. If yours misbehaves, the browser version does the same work.

**Command line.** Ready to run from [Releases](https://github.com/zaydiscold/isocratic/releases/latest) (`isocratic-cli-…`), or built from the source with [Blood](https://github.com/anomalyco/blood).

```sh
git clone https://github.com/zaydiscold/isocratic && cd isocratic && blood build --release iso.cli.main -o isocratic

# These work as they stand, on an example sequence that is built in
isocratic demo                              # peaks, calibration, amounts, checks
isocratic explain demo --run "Filter coffee" --compound Caffeine   # how one number came about
isocratic look demo --run 9 coffee.png      # a picture with every baseline
isocratic diff --demo "Peptide, heat stress" # two runs, peak by peak: new, gone, more, less
isocratic together --demo                   # which run differs from the rest, and where
isocratic plan demo                         # what another gradient would do, from three runs
isocratic save demo new.isocratic           # a sealed file for the app
isocratic export new.isocratic results.xlsx # Excel with live formulas. Also .csv and AIA .cdf
isocratic verify new.isocratic              # was it changed outside the app?

# These take your own files
isocratic run.cdf                           # find and measure peaks
isocratic peaks data/ --csv > peaks.csv     # the same for thousands of runs, as one table
isocratic watch data/                       # measure each new run as it lands
isocratic peaks week.cmbx --injection 8     # one run out of an archive
isocratic spectra run.D                     # does each peak keep one spectrum?
isocratic compare run.D                     # our areas beside ChemStation's
isocratic help project > project.json       # a template: replace the file names with your own
# put the named files in the same folder, then:
isocratic process project.json              # and work it through, like the demo
```

Not sure which screen to open? [Which page do I need?](docs/start.md) has a short path for each kind of work.

Add `--json` to any of them. For Claude, Codex, Cursor and other agents, `isocratic mcp` serves the same tools. An agent can prepare a sequence, and you open it in the app to see and correct every baseline. In the Mac app you can also let it look at the open window and suggest changes, which only you can accept: see [docs/agents.md](docs/agents.md).

## What it opens

| From | Files |
|---|---|
| Agilent ChemStation, MassHunter GC | `.D` folders, `.ch` |
| Agilent OpenLab | `.dx`, `.rslt` and `.sirslt`, as a folder or as one file |
| Agilent EZChrom | text (`.asc`) |
| Shimadzu LabSolutions | `.lcd`, `.gcd`, text |
| Thermo Chromeleon 7 | `.cmbx`, text |
| Cytiva UNICORN 6 and 7 | exported result (`.zip`), text |
| Waters MassLynx | `.raw` folders, also zipped |
| Waters Empower | text |
| DataApex Clarity | `.prm` |
| OpenChrom | text |
| Any other | AIA/ANDI `.cdf`, mzML (the chromatograms in it), CSV, Excel (`.xlsx`) |

How each one is read, checked against what, and what is left out: [docs/readers.md](docs/readers.md).

**Data stuck on the instrument computer?** [Which file to copy, or how to export it](docs/get-your-files.md), program by program.

## What it does not do

- It does not control instruments.
- It is **not validated for regulated work** (GMP, GLP, 21 CFR Part 11). The audit trail shows casual changes. It is not an electronic signature.
- It does not read the native files of Empower, Thermo Xcalibur `.raw`, UNICORN 5 and older `.res`, or old Shimadzu programs. Export AIA/ANDI `.cdf` or text from those. A file it cannot read gets a clear refusal, never a guess.
- It does not follow a baseline that several merged peaks share over a long stretch. It draws one straight line under them, with a warning, and the areas can be far too large. Draw the baseline by hand there.
- It does not turn a picture of a chromatogram into data, and its gradient planner has not been tried on a real mixture yet.
- It reads the diode array spectra of Agilent, Shimadzu, Waters MassLynx and Clarity ([how](docs/spectra.md)), but no mass spectra, and it has no library to search.

Other programs do some of these. [Which, and when to use them instead](docs/compare.md).

Have a file it refuses? [Open an issue](https://github.com/zaydiscold/isocratic/issues/new?template=file.yml) and attach it if you are free to share it. Real files are the most useful thing you can give this project.

## Under the hood

| | |
|---|---|
| `engine` | The engine: readers, peaks, curve fitting, calibration, planning, audit trail |
| `apps/cli` | Command line and agent server |
| `apps/page`, `apps/web` | The page and its browser build, no framework, packed into one file |
| `apps/python` | The engine as a Python package |
| `apps/desktop` | Mac, Windows and Linux shell around the same page |
| `docs/start.md` | Which page to open for each kind of work, from assay to proteins in mL to scripting |
| `docs/steady.md` | How far to trust one number, and how often that word is wrong |
| `docs/methods.md` | Every step and formula, with its source, and what we tried and dropped |
| `docs/sums.md`, `docs/export.md` | Preparations, drift, impurities and content uniformity, and files for other programs |
| `docs/plan.md` | Planning the next gradient from two or three runs, and how often that is right |
| `docs/assistant.md` | Ask: what the model can do, what is sent and to whom |
| `docs/spectra.md` | Diode array spectra: what is shown, how a peak is judged, and what that cannot see |
| `scripts/truth.py`, `scripts/hard.py`, `scripts/broad.py`, `scripts/plan.py` | The accuracy tests |
| `apps/web/page/test/monkey.mjs` | Clicks at random and looks for errors |
| `docs/inside` | Every calculation in detail: what it takes, its formula, its source and how it was checked |
| `BLOOD.md` | From Rust to Blood: the race, the sizes, and what went back to other projects |

```sh
blood test                                     # the engine, the command line and the page's own rules
blood build --release iso.cli.main -o isocratic # the command line
sh scripts/build-web.sh                        # the page, in dist/
sh tools/pagegate.sh                           # the page in a real browser
sh apps/desktop/pack/mac.sh PAGE OUT           # the desktop app. linux.sh and windows.sh beside it
```

How to help: [CONTRIBUTING.md](CONTRIBUTING.md). To report a weakness in private: [SECURITY.md](SECURITY.md). To cite it: [CITATION.cff](CITATION.cff). What changed: [CHANGELOG.md](CHANGELOG.md). What is still wrong or weak: [known issues](docs/known-issues.md).

Free under the [GPL, version 3 or later](LICENSE). Use it for any work, paid work included. If you pass on Isocratic, changed or built into something else, pass on the source under the same licence. Version 1.0.0 came out under the MIT licence. [What it is built with](THIRD_PARTY.md) is free too. Product names belong to their owners, who have not made, checked or endorsed this. The name comes from isocratic elution, where the solvent stays the same from start to finish.

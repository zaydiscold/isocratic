<div align="center">
  <img src="docs/images/icon.svg" alt="" width="88" height="88" />
  <h1>Isocratic</h1>
  <p><strong>Open your chromatograms without the vendor's software.</strong><br/>
  Peaks, calibration curves, amounts and system suitability, on your desktop, in a browser, on the command line or through an agent.</p>

  <p>
    <a href="https://zaydiscold.github.io/isocratic/"><strong>Open in browser</strong></a> &nbsp;·&nbsp;
    <a href="https://github.com/zaydiscold/isocratic/releases/latest"><strong>Download</strong></a> &nbsp;·&nbsp;
    <a href="docs/agents.md"><strong>Command line and agents</strong></a> &nbsp;·&nbsp;
    <a href="docs/accuracy.md"><strong>How accurate is it?</strong></a>
  </p>

  <img src="docs/images/review-light.png" alt="A coffee extract open in Isocratic: fourteen runs on the left, all of them as rows of light and dark above the chart, the caffeine peak filled in, its amount and calibration curve on the right." width="100%" />
  <sub>The built-in demo: caffeine and friends in coffee, tea and cocoa.</sub>
</div>

---

A chromatograph draws a line. Turning that line into "41 mg of caffeine per litre" usually takes software that is sold with the instrument, licensed per seat, and gone when you leave the lab. Isocratic does that part for free, shows its working, and never sends your files anywhere.

- **Nothing to set up.** Drop a folder in. Noise, peak width and baseline are measured from each run, and you only touch a setting to overrule it.
- **Reads what you already have.** The files of seven instrument programs, their text exports, CSV, and AIA/ANDI `.cdf`, the exchange format nearly every other program can write. [The whole list](#what-it-opens) is below.
- **Counts in the unit you ran in.** A protein purification is measured in millilitres. Its axis, widths and areas stay in millilitres, and it is never quietly mixed with runs in minutes.
- **The raw trace is never touched.** Moving a baseline, splitting a peak or leaving out a standard is stored as an instruction and replayed on top, so everything can be undone and seen later.
- **Merged peaks keep their own area.** Where a cut at the valley would give one peak's tail to the next, Isocratic fits a curve to each. When the curves do not match your data, it says so and cuts instead.
- **It says when not to trust it.** A bent baseline, a saturated detector, a hidden shoulder, a run that came out late: each gets a sentence in plain words, beside the number it affects.
- **It says how steady a number is.** Every amount is worked out again in the other ways a careful person might have chosen. If they agree, it says so. If the number hangs on a choice, it says which one, and shows every step of the sum. [How](docs/steady.md).
- **It judges each compound on its own.** When the caffeine check fails, caffeine is marked as not usable and theobromine is not. [How](docs/sums.md).
- **Every result can be traced.** Each source file has a SHA-256 fingerprint, every action goes into a log, and each save seals the method, amounts and hand edits with it. Change any of them outside the app and Isocratic says so, on screen and in the report, for good.
- **One engine everywhere.** Desktop, browser, command line and agents run the same Rust code and give the same number, down to the last digit. A test checks that.

<table>
  <tr>
    <td width="50%"><img src="docs/images/merged-peaks.png" alt="Two merged peaks, each with its own fitted curve" /><br/><sub><strong>Merged peaks.</strong> Each gets its own curve and its own area.</sub></td>
    <td width="50%"><img src="docs/images/stacked-dark.png" alt="Fourteen runs stacked, in dark mode" /><br/><sub><strong>A whole sequence at a glance.</strong> One row per run, brighter where more was detected.</sub></td>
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
| Separate peaks, 100 to 1,000 times the noise | 0.06% to 0.09% |
| Merged peaks, 100 to 1,000 times the noise | 0.14% |
| The same with a peak shape the engine was not built for | 0.58% |
| The same if every pair were cut at the valley | 1.15% |
| Peaks reported that are not there | **0** |

On a real Agilent run that anyone can download, the two largest peaks come out within 0.04% of the instrument's own numbers. With the baseline drawn where the instrument drew it, all eight agree to better than one part in a million.

Against other free software on 360 runs with known areas, Isocratic without any settings is level with a SciPy script tuned for the job and ahead of pyOpenMS. The full tables, the weak spots and the scripts are in [docs/accuracy.md](docs/accuracy.md).

## Start

**Browser.** Open [the web version](https://zaydiscold.github.io/isocratic/) and choose *Try the demo*. It is a single file that also works offline: save it and double-click it.

**Desktop.** Get it from [Releases](https://github.com/zaydiscold/isocratic/releases/latest). The apps are not signed with a paid certificate yet. On a Mac, the first time, go to *System Settings, Privacy & Security* and choose *Open Anyway*. On Windows, choose *More info*, then *Run anyway*.

**Command line.** Needs [Rust](https://rustup.rs).

```sh
cargo install --git https://github.com/zaydiscold/isocratic isocratic

isocratic demo                              # process the built-in sequence
isocratic peaks run.cdf                     # find and measure peaks
isocratic spectra run.D                     # does each peak keep one spectrum?
isocratic compare run.D                     # our areas beside ChemStation's
isocratic peaks week.cmbx --injection 8     # one run out of an archive
isocratic together runs/                    # which run differs from the rest, and where
isocratic plan demo                         # what another gradient would do, from three runs
isocratic explain new.isocratic --run "Filter coffee" --compound Caffeine   # how one number came about
isocratic help project                      # how to describe a whole sequence
isocratic process project.json              # peaks, calibration, amounts, checks
isocratic save project.json new.isocratic   # the same as a sealed file for the app
isocratic export new.isocratic results.xlsx # Excel with live formulas. Also .csv and AIA .cdf
isocratic verify new.isocratic              # was it changed outside the app?
```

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
| Waters Empower | text |
| Any other | AIA/ANDI `.cdf`, CSV |

How each one is read, checked against what, and what is left out: [docs/readers.md](docs/readers.md).

## What it does not do

- It does not control instruments.
- It is **not validated for regulated work** (GMP, GLP, 21 CFR Part 11). The audit trail shows tampering, but it is not an electronic signature.
- It does not read the native files of Empower, Waters `.raw`, Clarity `.prm`, UNICORN 5 and older `.res`, or old Shimadzu programs. Export AIA/ANDI `.cdf` or text from those. A file it cannot read gets a clear refusal, never a guess.
- It reads diode array spectra ([how](docs/spectra.md)), but no mass spectra, and it has no library to search.

Have a file it refuses? [Open an issue](https://github.com/zaydiscold/isocratic/issues) and attach it if you are free to share it. Real files are the most useful thing you can give this project.

## Under the hood

| | |
|---|---|
| `crates/core` | The engine: readers, integration, curve fitting, calibration, audit trail |
| `crates/cli` | Command line and agent server |
| `crates/wasm`, `apps/web` | Browser version, no framework, packed into one file |
| `apps/desktop` | Mac, Windows and Linux shell around the same page |
| `docs/steady.md` | How far to trust one number, and how often that word is wrong |
| `docs/methods.md` | Every step and formula, with its source, and what we tried and dropped |
| `docs/sums.md`, `docs/export.md` | Preparations, drift, impurities and content uniformity, and files for other programs |
| `docs/plan.md` | Planning the next gradient from two or three runs, and how often that is right |
| `docs/spectra.md` | Diode array spectra: what is shown, how a peak is judged, and what that cannot see |
| `scripts/truth.py`, `scripts/hard.py`, `scripts/plan.py` | The accuracy tests |
| `apps/web/test/monkey.mjs` | Clicks at random and looks for errors |

```sh
npm install && npx playwright install chromium-headless-shell
npm test            # engine, command line, then the app in a real browser
npm run build       # dist/isocratic.html
npm run desktop     # the desktop app for this computer
```

MIT licence. The name comes from isocratic elution, where the solvent stays the same from start to finish.

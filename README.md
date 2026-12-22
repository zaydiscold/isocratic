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

  <img src="docs/images/review-light.png" alt="A coffee extract open in Isocratic: fourteen runs on the left, the caffeine peak filled in on the chart, its calibration curve and amount on the right." width="100%" />
  <sub>The built-in demo: caffeine and friends in coffee, tea and cocoa.</sub>
</div>

---

A chromatograph draws a line. Turning that line into "41 mg of caffeine per litre" usually takes software that is sold with the instrument, licensed per seat, and gone when you leave the lab. Isocratic does that part for free, shows its working, and never sends your files anywhere.

- **Reads what you already have.** AIA/ANDI `.cdf`, the exchange format Chromeleon, Empower, OpenLab and most others can export. Agilent ChemStation `.D` folders and `.ch` files. CSV and text.
- **The raw trace is never touched.** Moving a baseline, splitting a peak or leaving out a standard is stored as an instruction and replayed on top, so everything can be undone and seen later.
- **Merged peaks, done two ways.** Cut at the valley like everyone else, or fit a curve to each peak so it keeps its own tail. When the curves do not match your data, Isocratic says so and cuts instead.
- **Every result can be traced.** Each source file has a SHA-256 fingerprint, every action goes into a log, and each save seals the method, amounts and hand edits with it. Change any of them outside the app and Isocratic says so, on screen and in the report, for good.
- **One engine everywhere.** Desktop, browser, command line and agents run the same Rust code and give the same number, down to the last digit. A test checks that.

<table>
  <tr>
    <td width="50%"><img src="docs/images/merged-peaks.png" alt="Two merged peaks, each with its own fitted curve" /><br/><sub><strong>Merged peaks.</strong> Each gets its own curve and its own area.</sub></td>
    <td width="50%"><img src="docs/images/stacked-dark.png" alt="Fourteen runs stacked, in dark mode" /><br/><sub><strong>A whole sequence at a glance.</strong> One row per run, brighter where more was detected.</sub></td>
  </tr>
  <tr>
    <td><img src="docs/images/calibration.png" alt="Four calibration curves with error bars per standard" /><br/><sub><strong>Calibration.</strong> Click a standard to leave it out and see what changes.</sub></td>
    <td><img src="docs/images/checks.png" alt="System suitability table with one failed check" /><br/><sub><strong>System suitability.</strong> What failed comes first.</sub></td>
  </tr>
</table>

## How accurate is it?

We made 1,000 runs with 16,322 peaks whose true area is known, added noise and drift, and let the engine have a go. It had never seen them.

| | Typical area error |
|---|---:|
| Separate peaks, over 1,000 times the noise | 0.02% |
| Separate peaks, 100 to 1,000 times the noise | 0.19% |
| Merged peaks, 100 to 1,000 times the noise, cut at the valley | 1.48% |
| The same peaks with curves fitted | 0.11% |
| The same test with a peak shape the fit was not built for | 0.91% |
| Peaks reported that are not there | **0** |

On a real Agilent run that anyone can download, the two largest peaks come out within 0.5% of the instrument's own numbers, and all eight within 7%. The full tables, the weak spots and the script are in [docs/accuracy.md](docs/accuracy.md).

## Start

**Browser.** Open [the web version](https://zaydiscold.github.io/isocratic/) and choose *Try the demo*. It is a single file that also works offline: save it and double-click it.

**Desktop.** Get it from [Releases](https://github.com/zaydiscold/isocratic/releases/latest). The apps are not signed with a paid certificate yet. On a Mac, the first time, go to *System Settings, Privacy & Security* and choose *Open Anyway*. On Windows, choose *More info*, then *Run anyway*.

**Command line.** Needs [Rust](https://rustup.rs).

```sh
cargo install --git https://github.com/zaydiscold/isocratic isocratic

isocratic demo                              # process the built-in sequence
isocratic peaks run.cdf                     # find and measure peaks
isocratic peaks run.cdf --overlap fit       # fit curves to merged peaks
isocratic compare run.D                     # our areas beside ChemStation's
isocratic verify project.isocratic          # was it changed outside the app?
```

Add `--json` to any of them. For Claude, Codex, Cursor and other agents, `isocratic mcp` serves the same tools: see [docs/agents.md](docs/agents.md).

## What it does not do

- It does not control instruments.
- It is **not validated for regulated work** (GMP, GLP, 21 CFR Part 11). The audit trail shows tampering, but it is not an electronic signature.
- It does not read Chromeleon, Empower or OpenLab CDS native files. Export AIA/ANDI `.cdf` from those. Agilent `.ch` files are read in format 130, which ChemStation writes for UV signals. Others get a clear refusal, never a guess.
- It has no mass spectra or library search.

Have a file it refuses? [Open an issue](https://github.com/zaydiscold/isocratic/issues) and attach it if you are free to share it. Real files are the most useful thing you can give this project.

## Under the hood

| | |
|---|---|
| `crates/core` | The engine: readers, integration, curve fitting, calibration, audit trail |
| `crates/cli` | Command line and agent server |
| `crates/wasm`, `apps/web` | Browser version, no framework, packed into one file |
| `apps/desktop` | Mac, Windows and Linux shell around the same page |
| `docs/methods.md` | Every formula, with its source |

```sh
npm install && npx playwright install chromium-headless-shell
npm test            # engine, command line, then the app in a real browser
npm run build       # dist/isocratic.html
npm run desktop     # the desktop app for this computer
```

MIT licence. The name comes from isocratic elution, where the solvent stays the same from start to finish.

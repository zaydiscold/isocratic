# Isocratic for Python

Open a chromatography file and get peaks and areas as a table, on the same engine as the program.
The package is a small library (about 2 to 3 MB) built from the engine, called through `ctypes`.
It needs no compiler to install, opens no network connection and requires no other package. With
NumPy the arrays are NumPy arrays, with pandas the tables are DataFrames.

Python 3.10 or later. Coming from MOCCA, rainbow, Allotropy or hplc-py:
[apps/python/docs/coming-from-other-tools.md](https://github.com/zaydiscold/isocratic/blob/main/apps/python/docs/coming-from-other-tools.md).

The examples on this page are run as a test (`apps/python/tests/test_docs.py`), so they are what
the package does.

## Install

Download the wheel for your system from [Releases](https://github.com/zaydiscold/isocratic/releases/latest), then:

```
pip install isocratic-2.0.0-py3-none-macosx_11_0_arm64.whl
pip install "isocratic-2.0.0-py3-none-macosx_11_0_arm64.whl[pandas]"
```

The second line also brings pandas and NumPy. See [Systems](#systems) for Linux, Windows and Intel.

## Five lines

```python
import isocratic

run = isocratic.open("sample.ch")
peaks = run.peaks()
print(peaks[["retention_min", "area", "area_percent"]])
```

On a real ChemStation trace (`DAD1A.ch`, the engine's test file) with pandas installed this prints:

```
   retention_min        area  area_percent
0       0.456133    1.807951      0.120519
1       0.488825   56.989163      3.798928
2       0.580084   40.730759      2.715134
3       2.121950    7.535858      0.502344
4       2.282153  613.925955     40.924632
5       2.552555    7.544412      0.502915
6       2.760637    3.323539      0.221549
7       2.985220    4.873761      0.324888
8       3.016287    7.645965      0.509684
9       3.798480  755.760620     50.379407
```

## Open a file

`isocratic.open` takes a path, the bytes of a file, or a file object opened for bytes. A folder of
one run is opened as the program opens it: an Agilent `.D` with its traces, spectra and report, or
a Waters `.raw`. The formats are the engine's: see [formats](#formats).

This example writes a small file and opens it:

```pycon
>>> import math, isocratic
>>> from pathlib import Path
>>> def peak(t, at, height, width):
...     return height * math.exp(-0.5 * ((t - at) / width) ** 2)
>>> rows = [(i / 200, 1 + peak(i / 200, 2.15, 40, 0.06) + peak(i / 200, 3.4, 25, 0.07)) for i in range(1200)]
>>> _ = Path("sample.csv").write_text("time,signal\n" + "".join(f"{t},{v}\n" for t, v in rows))
>>> run = isocratic.open("sample.csv")
>>> run.file, run.format
('sample.csv', 'Text table')
>>> signal = run.signals[0]
>>> len(signal), signal.axis, signal.time[:3].tolist()
(1200, 'min', [0.0, 0.005, 0.01])
>>> [round(v, 3) for v in signal.values[430:433].tolist()]
[41.0, 40.861, 40.448]
>>> peaks = run.peaks()
>>> [round(x, 3) for x in peaks["retention_min"].tolist()]
[2.15, 3.4]
>>> [round(x, 2) for x in peaks["area"].tolist()]
[360.95, 263.2]

```

An area is in signal units times seconds. By hand, the first peak is
`40 * 0.06 * sqrt(2 * pi) * 60 = 360.95`.

What a run holds:

| | |
|---|---|
| `run.signals` | the traces. Each has `name`, `units`, `values`, `time`, `start`, `step`, `axis` |
| `signal.measured` | the detector's own readings, where they lay at uneven times and `values` was drawn again at even steps |
| `signal.instrument_peaks` | what the instrument software reported, if its report came with the run |
| `run.spectra` | a diode array run's `time`, `wavelengths` and `values[time, wavelength]`, else None |
| `run.sample`, `acquired`, `operator`, `method`, `sha256`, `notes` | what the file says, and what you should know about how it was read |

Arrays are read-only copies and stay yours after the run is closed. A notebook shows a run as its
traces with the peaks marked.

A file with several injections opens one at a time (`injection=`); `isocratic.inside` lists them
and `isocratic.open_all` opens all. `join=run` adds a second file's signals to a run, for detectors
that save one file for each wavelength.

```pycon
>>> isocratic.inside("sample.csv") is None
True
>>> len(isocratic.open_all("sample.csv"))
1

```

## Peaks

`run.peaks()` takes the engine's integration settings by name: `peak_width_min`, `slope`,
`min_height`, `from_min`, `to_min`, `widening`, `overlap`, `dips`. Left out, the engine chooses.

```pycon
>>> len(run.peaks(min_height=30)["area"])
1
>>> len(run.peaks(from_min=3.0)["area"])
1

```

## Sequences: standards, amounts, checks

`isocratic.process` takes runs, or pairs of a run and what is known of it (`role`: "standard",
"check", "blank" or "unknown"; `amount`; `signal`; `dilution`; `edits`), and a method. The engine's
demo is fourteen runs with their method:

```pycon
>>> demo = isocratic.demo()
>>> demo
<Demo: 14 runs, 4 compounds>
>>> results = demo.process()
>>> results.passed, results.failed
(163, 1)
>>> amounts = results.amounts
>>> [round(x, 3) for x in amounts["amount"].tolist()[4:8]]
[0.978, 1.01, 0.994, 1.013]
>>> results.curves["compound"].tolist()
['Theobromine', 'Theophylline', 'Catechin', 'Caffeine']
>>> [round(x, 5) for x in results.curves["r2"].tolist()]
[0.99993, 0.99982, 0.99998, 0.99995]

```

Your own sequence looks like this:

```python
runs = [(isocratic.open("blank.ch"), {"role": "blank"}),
        (isocratic.open("std1.ch"), {"role": "standard", "amount": 1.0}),
        (isocratic.open("std5.ch"), {"role": "standard", "amount": 5.0}),
        (isocratic.open("std25.ch"), {"role": "standard", "amount": 25.0}),
        (isocratic.open("tea.ch"), {"role": "unknown"})]
results = isocratic.process(runs, compounds={"caffeine": 4.02}, calibration={"unit": "mg/L"})
```

`method=` takes a whole method, as the program saves it (`isocratic.defaults()` shows every
setting). Related substances, system suitability and the other checks are parts of the method; their
results are in `results.raw` and in the repr when something fails.

The newer settings are parts of the method too and pass straight through: the cubic, power law,
point to point and average factor curves and standard addition ([curves.md](curves.md)), blank
subtraction and arithmetic on traces ([traces.md](traces.md)) and integration rules
([rules.md](rules.md)).

`results.peaks`, `results.amounts` and `results.curves` are tables. A row the engine has a doubt
about says so: `flagged`, `note`, `flags`, `warnings`, and a `problems` column when the sequence as
a whole has one.

## Exports, figures, reports

```pycon
>>> files = isocratic.export(demo.runs, "xlsx", demo.method)
>>> files
<Files: results.xlsx>
>>> [p.name for p in files.save("out")]
['results.xlsx']
>>> figure = run.figure(title="Sample")
>>> figure.svg[:4]
'<svg'
>>> report = isocratic.print_report(demo.runs, demo.method, title="Demo")
>>> report.save("report.html").name
'report.html'

```

`kind` is "csv", "xlsx" or "aia". Nothing is written over unless `replace=True`.

## Audit trail

```pycon
>>> project = isocratic.project(demo.runs, demo.method)
>>> project["trail"] = [isocratic.record({"action": "Save", "contents": isocratic.seal(project)})]
>>> isocratic.verify(project)
<intact>
>>> project["method"]["void_min"] = 0.5
>>> isocratic.verify(project).intact
False

```

## Comparing runs, and how far to trust a number

`isocratic.studies`: `compare_two`, `line_up` (many runs over each other), `steady` (does a number
hold when measured in other reasonable ways), `explain` (how one number was worked out).
`isocratic.stats`: `interval`, `intervals`, `recovery`, `chiral`, `balance`.

Each answers with an `Answer`: a dict under the engine's names, with `table("...")` for its lists
and a repr that shows every warning and verdict.

```pycon
>>> from isocratic import studies, stats
>>> answer = studies.compare_two(demo.runs[1], demo.runs[2], demo.method)
>>> answer["verdict"]
'No difference found in 4 peaks.'
>>> steady = studies.steady(demo, demo.method)
>>> steady.table("runs.peaks")["steady"].tolist()[:4]
['steady', 'moves', 'moves', 'steady']
>>> one = stats.interval([[1, 10], [2, 20.5], [3, 29.9]], response=15)
>>> round(one["amount"], 3), round(one["low"], 3), round(one["high"], 3)
(1.489, 0.93, 2.186)

```

## Diode array runs and splitting

On a run with spectra: `highest`, `spectrum_at`, `picture`, `evenness` (does the spectrum stay the
same across a peak), `band` (a trace of some wavelengths) and `add_bands` (keep it as a signal).

`isocratic.split.split` fits a window of spectra into compounds; `assay` and `measured_pair` do so
with known spectra or measured shapes. [splitting.md](splitting.md) says when not to. A result that
may not be used says so in its repr, and on every row of its table.

```python
run = isocratic.open("run.D")
times, nm, data = isocratic.split.window(run, 1.4, 1.8)
result = isocratic.split.split(times, nm, data)
print(result)          # <Split: 2 compounds>, or <Split: NOT USABLE. why>
```

## Time windows, method planning, other separations

`isocratic.windows`: `measure`, `preview_rules`, `apply_rules`, `correct_times`
([windows.md](windows.md)). `isocratic.plan`: the gradient planner and the method development
questions ([methods.md](methods.md)). `isocratic.sep`: size exclusion, simulated distillation,
retention indices, fractions ([separations.md](separations.md)).

```pycon
>>> from isocratic import plan, sep, windows
>>> w = windows.measure([0, 1, 2, 3, 4], [0, 2, 2, 2, 0],
...                     [{"name": "total", "start_min": 0, "end_min": 4, "baseline": "straight"}])
>>> w["windows"][0]["whole_area"]
360.0
>>> moved = plan.transfer(
...     method={"flow_ml_min": 1.0, "program": [[0, 5], [20, 95]], "injection_ul": 10, "dead_min": 1.55},
...     from_={"length_mm": 150, "id_mm": 4.6, "particle_um": 5, "dwell_ml": 1.1},
...     to={"length_mm": 100, "id_mm": 2.1, "particle_um": 5, "dwell_ml": 0.35})
>>> round(moved["method"]["flow_ml_min"], 3)
0.208
>>> ladder = [{"carbon": 8, "at_min": 2.1}, {"carbon": 9, "at_min": 3.0}, {"carbon": 10, "at_min": 3.9}]
>>> found = sep.index(kind="programmed", alkanes=ladder, peaks=[{"name": "limonene", "at_min": 3.6}])
>>> round(found["peaks"][0]["index"], 1)
966.7

```

## Every operation has a name

| Engine operation | Python |
|---|---|
| `open` | `isocratic.open`, `Engine.open` |
| `inside` | `isocratic.inside` (`open_all` uses it) |
| `demo`, `version`, `defaults` | `isocratic.demo`, `version`, `defaults` |
| `close` | `run.close`, or `with isocratic.open(...) as run` |
| `raw_files`, `raw_pack` | `isocratic.pack_folder` (and `open` on a `.raw` folder) |
| `report` | `run.instrument_report` (and `open` on a `.D` folder) |
| `compare` | `run.compare` |
| `process` | `isocratic.process`, `run.peaks`, `demo.process` |
| `export`, `figure`, `print_report` | `isocratic.export`, `figure`, `print_report`; `run.figure` |
| `record`, `seal`, `verify` | `isocratic.record`, `seal`, `verify` (`project` gathers the parts) |
| `highest`, `spectrum`, `picture`, `evenness` | `run.highest`, `spectrum_at`, `picture`, `evenness` |
| `band`, `bands` | `run.band`, `add_bands` |
| `together`, `thirty` | `studies.line_up`, `line_up_examples` |
| `two`, `two_demos`, `two_demo` | `studies.compare_two`, `two_run_examples`, `two_run_example` |
| `steady`, `explain` | `studies.steady`, `explain` |
| `interval`, `intervals`, `recovery`, `chiral`, `balance` | the same names in `stats` |
| `windows`, `window_rules`, `apply_rules`, `correct_times` | `windows.measure`, `preview_rules`, `apply_rules`, `correct_times` |
| `plan`, `plan_match`, `plan_demo`, `plan_budget` | `plan.plan`, `match`, `demo`, `budget` |
| `plan_transfer`, `plan_at`, `plan_map`, `plan_robust`, `plan_columns`, `plan_next` | `plan.transfer`, `at`, `map`, `robust`, `columns`, `next` |
| `sep_calibration`, `sep_sec`, `sep_distillation` | `sep.calibration`, `sec`, `distillation` |
| `sep_index`, `sep_fractions`, `sep_pool` | `sep.index`, `fractions`, `pool` |
| split, assay, measured pair (not in the list above) | `split.split`, `assay`, `measured_pair` |

Anything can also be called by its engine name, with the engine's own JSON:

```pycon
>>> isocratic.call("version")
{'version': '2.0.0'}

```

## Errors

Every error is an `IsocraticError`. `words` is what the engine said, unchanged; `next_step` says
what to do.

| Error | Meaning |
|---|---|
| `Refused` (also a `ValueError`) | the file, the settings or the question do not allow it |
| `NotPorted` (also `NotImplementedError`) | a part the engine does not have yet. None of the operations above raises it today |
| `EngineCrashed` | a fault inside the engine. The process carries on, that engine does not |
| `EngineBusy` | the engine was entered from outside the package's own lock |

```pycon
>>> try:
...     isocratic.open(b"not a chromatogram", name="x.bin")
... except isocratic.Refused as error:
...     print(error.words)
...     print(error.next_step[:24])
this file holds headings and no numbers. The export was empty
Do what the message says

```

## Threads, memory, crashes

An engine does one thing at a time and is safe to share between threads; for work in parallel give
each thread its own `Engine()`. Engines and runs cannot be pickled: send arrays between processes,
or open the file in each.

A trap in the engine (a bad index, no memory) raises `EngineCrashed`; other engines keep working
and `isocratic.open` makes a new shared one. The memory of the engine that crashed is not given
back. What could still end the process is a stack overflow inside the engine, which no input tried
here has caused (two million levels of nesting in JSON, XML, mzML and CDF were all refused), and
running out of memory in a way the system kills for.

## Without NumPy and pandas

The arrays are then `memoryview`s and `array.array`s with the same numbers (`values.tolist()`
works on both), and tables are `isocratic.Table`: `table["area"]`, `table.rows`,
`table.to_dict()`, and the same print.

## Formats

Whatever the engine reads ([readers](../readers.md)): AIA/ANDI, Agilent ChemStation and OpenLab,
Shimadzu LabSolutions, Waters MassLynx and Empower text, UNICORN, Chromeleon, Clarity, EZChrom,
OpenChrom, mzML, Excel and text tables.

## Systems

| Wheel | State |
|---|---|
| macOS arm64, 11.0 or later | built and run: installed into bare environments with no compiler and nothing else, on Python 3.10 and 3.15 |
| Linux x86_64, glibc 2.17 or later | cross built on the Mac, run in a container (under emulation, Python 3.13, glibc 2.41). Needs an x86-64-v2 processor (2009 or later) |
| Linux aarch64, glibc 2.17 or later | cross built, run in a container (Python 3.12, glibc 2.36) |
| Windows x64 | cross built, **never run**. Needs Windows 10 or later and x86-64-v2 |
| Intel Mac | **no wheel**. Blood 0.0.22 cannot build the engine for Intel Macs the usual way: see below |

Not built: musl Linux (Alpine), Windows on Arm.

What is left for Linux: a run on real x86 hardware and on the oldest system claimed (glibc 2.17).
What is left for Windows: one run on a real Windows machine (`pip install` the wheel, then
`python apps/python/tests/bare.py --with-numpy`).

Intel Macs: the usual build fails at the link step with a relocation the linker does not accept
([blood#179](https://github.com/anomalyco/blood/issues/179)). It gets through only with
`--lto full`, which is not how anything else is built or tested, so no Intel wheel is shipped until
a newer compiler builds it the usual way. `wheels.py macos-x64` refuses and says why.

## Building

```
cd apps/python
python wheels.py                   # the wheel for this Mac (needs Blood 0.0.22)
python wheels.py linux-x64 linux-arm64 windows-x64
python wheels.py --lib             # only the library, into src/, to work on the package
```

The other systems are built from a Mac: Blood's own C compiler step goes to Homebrew's LLVM 22 and
the link to Zig (`python3 -m venv .venv-zig && .venv-zig/bin/pip install ziglang`), which carries
the Linux and Windows C libraries. Linux is built without link time optimisation, because Zig cannot
finish the bitcode Blood writes; what that costs in speed was not measured.

## Tests

```
cd apps/python
python -m pytest                                  # tests, docstring examples and this page
```



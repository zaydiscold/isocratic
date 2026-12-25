# Coming from MOCCA, rainbow, Allotropy or hplc-py

The same jobs, side by side, on the same files. Measured on 24 December 2026 with MOCCA2 0.1.18,
rainbow-api 1.0.10, allotropy 0.1.152, hplc-py 0.2.8 and isocratic 2.0.0.dev0, Python 3.12,
NumPy 2.5.5, on an M4 Pro MacBook.

MOCCA2 is the successor of MOCCA, by its own
[README](https://pypi.org/project/mocca2/) (read 24 December 2026), so it is the one compared here.

## Which to use

| You want | Use |
|---|---|
| Arrays out of Agilent or Waters files, including mass spectra | rainbow |
| Instrument exports turned into Allotrope (ASM) JSON, from many kinds of instrument | allotropy |
| Overlapping peaks of one trace fitted with skewed peak shapes | hplc-py |
| Diode array runs deconvolved without being told anything, and compounds followed across a reaction screen | MOCCA2 |
| Peaks and areas as a chromatography program gives them, then standards, amounts, checks, reports and an audit trail, from many vendors' files | isocratic |

They work together too: rainbow and MOCCA2 arrays are ordinary NumPy arrays, and
`isocratic.split.split` takes any.

## The same jobs

### Read a ChemStation run

```python
# rainbow
import rainbow
run = rainbow.read("run.D")
trace = run.get_file("DAD1A.ch")
times, values = trace.xlabels, trace.data[:, 0]
spectra = run.get_file("DAD1.UV")        # .xlabels, .ylabels, .data[time, wavelength]

# isocratic
import isocratic
run = isocratic.open("run.D")
trace = run.signals[0]
times, values = trace.time, trace.values
spectra = run.spectra                    # .time, .wavelengths, .values[time, wavelength]
```

### Read a Waters run

```python
# rainbow (rainbow.read also wants _FUNCTNS.INF in the folder)
from rainbow.waters import masslynx
data = masslynx.parse_function("run.raw/_FUNC001.DAT")   # .data is in microabsorbance units

# MOCCA2
from mocca2.parsers.wrapper import load_data2d
data = load_data2d("run.raw", "masslynx")                # mAU, data[wavelength, time]

# isocratic
run = isocratic.open("run.raw")
run.spectra.values                                       # mAU, [time, wavelength]
```

### Read a UNICORN result

```python
# allotropy: an ASM dictionary
from allotropy.parser_factory import Vendor
from allotropy.to_allotrope import allotrope_from_file
asm = allotrope_from_file("result.zip", Vendor.CYTIVA_UNICORN)

# isocratic
run = isocratic.open("result.zip")
uv = run.signal("UV 1_280")              # run.signals lists them all
```

### Peaks and areas of a trace

```python
# hplc-py
from hplc.io import load_chromatogram
from hplc.quant import Chromatogram
peaks = Chromatogram(load_chromatogram("trace.csv", cols=["time", "signal"])).fit_peaks()

# isocratic
peaks = isocratic.open("trace.csv").peaks()
```

### Peaks from a diode array run

```python
# MOCCA2
from mocca2 import Chromatogram
run = Chromatogram("run.D")              # reads DAD1.CSV, not the binary .UV
run.correct_baseline()
run.find_peaks(min_height=10)
run.deconvolve_peaks(model="FraserSuzuki", min_r2=0.999, relaxe_concs=False, max_comps=5)

# isocratic
run = isocratic.open("run.D")
band = run.add_bands({"nm": 210, "width": 1})[0]
peaks = run.peaks(band.index)
# and for a window where compounds lie over each other:
times, nm, data = isocratic.split.window(run, 1.4, 1.8)
result = isocratic.split.split(times, nm, data)
```

## Do they read the same numbers?

Yes. A time means nothing otherwise, so this was checked first
(`python tests/others.py DATA agree`):

| File | Against | Numbers | Largest difference |
|---|---|---|---|
| ChemStation `.D`, three traces | rainbow | 14,397 | 0 |
| ChemStation `.D`, spectra | rainbow | 601,054 | 0 |
| Waters MassLynx spectra | rainbow, MOCCA2 | 916,991 | 0 |
| Spectra as text | MOCCA2 | 601,054 | 0 |
| Two column CSV | hplc-py | 4,799 | 6e-14 |
| UNICORN | allotropy | not point for point | see below |

UNICORN is the one difference. Its readings came at uneven volumes. Allotropy keeps every one
(22,581 for the first UV curve). isocratic draws the curve again at even steps (1,193 points), each
the mean of the readings in its step, and **does not keep the originals** for this format. Against
the mean of allotropy's readings in each step, the middle difference is 0.0001 mAU and the largest
0.036, on a peak of 2.1 mAU. If you need every reading of a UNICORN curve, use allotropy.

## Time

Measured on 25 December 2026 with the Mac quiet (load average 12 to 13 on 14 cores). Each tool ran
in its own process. "First" is the import and the first run, as a script pays it (middle of 5
processes, 1 for MOCCA2's deconvolution). "Again" is the same work repeated in one process: the
best run, then the middle one. All times in milliseconds.

| Job | Tool | First | Again, best | Again, middle |
|---|---|---:|---:|---:|
| ChemStation `.D`: 3 traces, 2,494 spectra | isocratic | 44 | 2.5 | 2.8 |
| | rainbow | 324 | 65 | 74 |
| Waters `.raw`: 4,801 spectra | isocratic | 69 | 26.9 | 28.9 |
| | rainbow | 282 | 27.0 | 29.5 |
| | MOCCA2 | 1,260 | 27.8 | 29.4 |
| Spectra as text, 5 MB | isocratic | 109 | 73 | 77 |
| | MOCCA2 | 1,310 | 81 | 83 |
| UNICORN zip, 19 curves | isocratic | 43 | 8.6 | 8.7 |
| | allotropy (also builds the ASM) | 1,430 | 152 | 172 |
| Two column CSV, 4,799 points | isocratic | 48 | 5.2 | 5.6 |
| | hplc-py (pandas) | 1,140 | **3.9** | **4.7** |
| Peaks of that real trace | isocratic | 301 | 57 | 58 |
| | hplc-py | 4,390 | 3,140 | 3,230 |
| Peaks of a clean made-up trace | isocratic | 263 | 10 | 11 |
| | hplc-py | 1,000 | 79 | 79 |
| Peaks from the spectra | isocratic (one wavelength) | 361 | 109 | 110 |
| | MOCCA2 (all wavelengths) | 12,500 | 9,570 | 10,300 |

Where isocratic is not faster: once everything is imported, pandas reads a two column CSV faster
(in bold), and the three readers of Waters spectra are level. isocratic also fingerprints the file
and checks it while it reads.

The last pair is **not equal work**. MOCCA2 deconvolves every peak across all wavelengths, which is
far more than measuring one trace. It is there because it is the job a MOCCA user runs.

The large difference in "first" is mostly imports: the others bring pandas, SciPy, scikit-learn or
matplotlib, and isocratic needs none of them.

## Do the areas agree?

No two tools agree on every area, because each draws its own baseline. On a real run, against the
table ChemStation saved beside it (the six largest peaks it lists at 210 nm, mAU s):

| Minutes | ChemStation | isocratic | hplc-py | MOCCA2 |
|---|---|---|---|---|
| 0.445 | 106.2 | 1.8 | none | none |
| 0.489 | 159.9 | 57.0 | 143.9 | 0 to 52 |
| 0.580 | 166.7 | 40.7 | 6159.5 | 39 to 48 |
| 1.575 | 108.6 | none | none | none |
| 2.282 | 893.1 | 613.9 | 599.3 | 519.5 |
| 3.801 | 841.6 | 755.8 | none | none |
| Peaks listed | 20 | 10 | 10 | 6 |

Read this with care:

- The one peak that stands alone is at 2.282 minutes. The trace itself, less a straight line under
  that peak, integrates to about 618 mAU s. isocratic, hplc-py and MOCCA2 are near that.
  ChemStation's 893 comes from a different baseline. Its table marks this peak as the parent of four
  skimmed ones (2.03 to 2.55 min). Together the five are 1,021, and one straight line under our trace from
  1.95 to 2.95 min gives 1,014, so the detector scale agrees.
- The first minute is a heap of unresolved peaks, where the choice of baseline is nearly the whole
  answer. ChemStation drops one line under the heap; isocratic follows the valleys. `run.peaks()`
  takes `overlap`, `slope` and `min_height` to change how.
- ChemStation and isocratic give the broad hump at 1.575 and the other small ones differently: with
  default settings isocratic lists half as many peaks.
- hplc-py stopped on this trace with its default settings (`Initial guess for 'scale' ... lies
  outside its bounds`) and was run with `param_bounds={"scale": [0, 1]}`. It then returns pairs of
  large positive and negative peaks in the crowded part (from -6411 to 6159 mAU s).
- MOCCA2 ran with `min_height=10`, its default. Its figures in the crowded part changed from run to
  run on the same file (over six runs the peak at 0.489 got between 0 and 52); the lone peak was
  519.5 every time. isocratic gives the same numbers every run.

On a clean trace with four compounds (the engine's demo), hplc-py, again only after a hint
(`prominence=0.05, approx_peak_width=0.5`), is within 2 to 10% of isocratic on the four later
peaks. The first peak it fits with a wide curve and gives 204 where isocratic gives 27.

## What they do that we do not

- **Mass spectra.** rainbow reads Agilent `.ms`, MassHunter and Waters mass data. isocratic shows
  the total ion current of a run where the file has it and says that the spectra are not shown.
- **Allotrope.** allotropy writes ASM and reads plate readers, qPCR, cell counters and many other
  instruments that are not chromatographs. isocratic writes CSV, Excel and AIA/ANDI.
- **Every reading of a UNICORN curve**, as above (allotropy).
- **Fitting overlapped peaks on a single trace** (hplc-py). isocratic cuts overlapped peaks at the
  valley or skims them; it separates them by shape only with spectra (`isocratic.split`).
- **Deconvolution of a whole diode array run unasked, peak purity, and compounds followed across
  runs by their spectra** (MOCCA2). isocratic names compounds by retention time from your method,
  and splits the windows you choose.
- **Baseline correction of the data itself** (MOCCA2: asls, arPLS, flatfit; hplc-py: SNIP).
  isocratic draws a baseline under peaks and leaves the data as measured.
- **Licence.** rainbow is LGPL 3, MOCCA2 and allotropy are MIT, which let you build them into
  closed software. isocratic, like hplc-py, is GPL 3 (or later).
- **Source you can read in Python.** All four are Python all the way (rainbow has an optional
  compiled part). The engine here is compiled: you read it in Blood, not in your debugger.
- **Age and users.** All four are published and used. isocratic is not published yet, and nobody
  outside this project has run it.

## What this package does that they do not

One install with no dependencies; readers for Shimadzu, Chromeleon, OpenLab, UNICORN, Clarity,
EZChrom, mzML, AIA and more in one call; integration that gives the program's numbers; standards,
amounts, related substances, checks and sequences; reports, figures and an audit trail that shows
tampering; method development and size exclusion, distillation and retention index calculations.

## Doing it again

The data is public and is not in this repository. Put it in one folder:

| Path in the folder | From |
|---|---|
| `ba_1.D/` (`DAD1.UV`, `DAD1.CSV`, `DAD1A.ch`, `DAD1B.ch`, `DAD1C.ch`, `REPORT01.CSV`) | [HaasCP/mocca_tutorial](https://github.com/HaasCP/mocca_tutorial/tree/main/notebooks/tutorial_data/2022-01-26_19-48-52_ba_1.D), MIT |
| `masslynx.raw/` (`_FUNC001.DAT`, `_FUNC001.IDX`) | [Bayer-Group/MOCCA](https://github.com/Bayer-Group/MOCCA/tree/7e036e949644feb56a81ae86ab5c8625d65960a9/tests/test_data/masslynx_test.Raw), MIT. SHA-256 of the `.DAT` `5fb2930399cc6a55bfde4043731b09072a9078bef5c151b6a043b1768018eef8` |
| `akta/sample.zip` | [iandonaldson/fictional-spoon-fplc-2-ids](https://github.com/iandonaldson/fictional-spoon-fplc-2-ids/blob/b05b7d6d2e28ee9a8829c6d08b8e9f2c766a6a3c/data/akta/sample.zip), MIT. SHA-256 `aa40452e8b3bf8e4b6bd3baedf421e21de21bc69ab41c45296ffd8cc19c1b554` |

The script writes two small text traces beside them. Then, in an environment with the four other
tools:

```
PYTHONPATH=src python tests/others.py FOLDER agree
PYTHONPATH=src python tests/others.py FOLDER
```

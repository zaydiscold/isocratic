# Blank subtraction and arithmetic on traces

Package `iso.traces` (`engine/traces`), with the subtraction itself in the engine's `measure` step (`engine/engine/blank.blood`). New in 2.0. A request without the new fields is answered exactly as before.

## Taking the blank run off before the search

| Field | Where | Means |
|---|---|---|
| `"blank": "latest"` | method | each run that is not a blank has taken off the blank listed last before it |
| `"blank": 3` | a run | this run has run 3 taken off, whatever the method says. Run 3 must be open, and need not be in the batch |
| `"blank": 0` | a run | nothing is taken off this run |

The open run is never changed. The engine makes a copy of the trace with the blank taken off and searches that. Peaks, noise, widths, amounts, checks, `together`, `two`, `steady`, `explain`, `intervals` and `export` all see the copy.

A method with `blank` is one that 1.0 refuses to work (`unknown field`), so a saved project cannot be reopened there with other numbers.

### What is said

* Each run that had a blank taken off carries a note: which file, which signal, and how it was read.
* A run listed before the first blank carries the note that none stood before it.
* The reply gets `blank`: `in_words`, and for each run `run`, `file`, `blank`, `blank_file`, `blank_sha256` and `said`. A shell puts this into the audit trail with the operation `record`, as `apply_rules` does with its record.
* The printed report says that its chromatograms are the traces as measured and its numbers come from the subtracted ones. An exported AIA file holds the subtracted trace, and the export says so.

### When the two were not sampled alike

The blank is read at the times of the run, along straight lines between its own readings, from the points of the file where the reader kept them. Nothing is resampled in silence: the note names both sampling intervals.

Outside the blank's stretch of time its first and last readings are held. A held level changes no area, but the drift there is not corrected, and the note says on how many points. No overlap at all is refused. A blank in another unit of the same kind (AU and mAU) is turned into the run's unit and the note says so. Another kind of unit, or time against volume, is refused.

The signal is matched by name. A blank with a single signal of another name is used and named as such.

### What changes in the checks

A blank that was taken off a run is not set against it again as background in related substances. The limit on what a blank may hold still applies, and its sentence says that it is measured against what is left after the subtraction.

## Steps on a trace

The operation `trace` takes a signal of an open run (`run`, `signal`) or a trace of its own (`trace`: `start_min`, `step_min`, `values`, `units`, `name`), and a list of `steps` carried out in order. It answers with `start_min`, `step_min`, `units`, `values` and `said`, one sentence for each step. With `keep` and a name, the result is added to the run as a new signal, searched by naming it (`"signal": "name"`). The signals that were there stay. A kept signal is not part of the file, so a project has to make it again after reopening.

| `do` | Settings | What it does |
|---|---|---|
| `add`, `subtract` | `run`, `signal` or `trace`; `scale`, `shift_min` | the other trace times `scale`, read at this one's times as above, moved `shift_min` later |
| `scale` | `by`, `offset` | each reading times `by`, plus `offset` |
| `moving_average` | `points` (odd) | the mean of the window around each reading |
| `median` | `points` (odd) | the middle value of the window, which removes spikes |
| `savitzky_golay` | `points`, `order` (0 to 6), `derivative` (0, 1, 2) | a polynomial fitted to each window; its value or derivative |
| `derivative` | | the slope from the two neighbours, one sided at the ends |

Derivatives are per minute (or per unit of the axis). Near the ends the moving average and median shrink their window to what stands on both sides. Savitzky-Golay reads the polynomial of the first and last whole window there, as SciPy does with `mode="interp"`.

Example, the last one of the test `traces: steps on a run`:

```json
{"trace": {"step_min": 0.5, "values": [1, 4, 9, 16, 25], "units": "mAU"}, "steps": [{"do": "derivative"}]}
```

answers with `values` `[6, 8, 12, 16, 18]` and `units` `mAU/min`.

## How it was checked

* `python3 tools/prove_traces.py`: 883 random steps against `scipy.signal.savgol_filter`, `numpy.median`, `numpy.gradient` and `numpy.interp`. The largest difference is 2.9e-11 of the size of the trace (Savitzky-Golay), everything else under 1e-13.
* The same script: 75 Gaussian peaks of known area (height times width times the root of 2 pi) on drifting baselines, each with a hump under one peak that no straight baseline follows, and a blank sampled three times more coarsely. With the blank taken off, every area is within 0.023 % of the known one, and within 1e-11 of processing the same subtraction made in NumPy.
* `engine/traces/tests.blood`: the moving average of the NIST/SEMATECH e-Handbook 6.4.2.1, the five point smoothing and derivative numbers of Savitzky and Golay (Analytical Chemistry 36, 1964, 1627), and the edge cases: no reading, one reading, two at one time, not a number, very large and very small values.
* `engine/all/traces_tests.blood`: the fields through the whole engine, on made files and on the demo sequence.

## Not done

* Only one blank is taken off a run. There is no averaging of two blanks around a run.
* No multiplying or dividing of one trace by another, and no power function.

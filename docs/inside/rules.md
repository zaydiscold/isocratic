# Rules in the method

Rules that hold for every run of a method: stretches left out, the smallest area and the smallest share that count, and a baseline held flat. New in 2.0. A method without `rules` is answered exactly as before, and 1.0 refuses a saved project that has them (``unknown field `rules` ``), so it cannot be reopened there with other numbers.

```json
{"method": {"rules": [
  {"kind": "leave_out", "stretches": [[0, 1.5]]},
  {"kind": "smallest_share", "percent": 10.1}
]}}
```

On a run with peaks of 0.5, 0.7, 600 and 60 mAU s at minutes 1 to 4, this leaves the peak of 600: the first is in the stretch left out, and the others hold less than 10.1% of 600. From the test `rules: the smallest area and the smallest share`.

## The four rules

| `kind` | Settings | What it does |
|---|---|---|
| `leave_out` | `stretches`, 1 to 256 `[start, end]` pairs in minutes | A peak whose retention time lies in a stretch, ends included, is left out |
| `flat` | `start_min`, `end_min` (both optional), `level` `"start"` (default) or `"end"` | Under every peak whose retention time lies in the stretch, the baseline is a level line |
| `smallest_area` | `area`, in signal units times seconds | A peak smaller than this is left out |
| `smallest_share` | `percent`, 0 to 100 | A peak smaller than this share of the largest peak is left out |

A method takes up to 128 rules.

## The order they act in

After the changes made by hand, and before anything that depends on neighbours (area percent, resolution, noise):

1. Stretches left out.
2. Flat baselines. Areas are measured again from the trace.
3. Smallest areas, then smallest shares. The largest peak is the largest of those left by the stretches, with its area as the flat baselines left it. A dip counts by its size.

The order in which the rules are written does not matter between kinds. Where two rules of one kind would take the same peak, the first one written is named.

**A peak made by hand is never touched.** Neither is it moved by a flat rule.

## Flat baselines

The level is that of the baseline the finder drew, read at the start (or end) of the group of peaks that touch: all of them then share one line. The retention time of a peak does not move, since a line under a peak does not change when it came out.

No flat baseline is drawn under a fitted curve, or under a peak that rides on the tail of another or carries such riders. Their shared line is not the floor, and drawing one would count area twice or move a hidden peak onto its neighbour. Such a peak is left as found and says so. Set `integration.overlap` to `drop` to have those peaks cut by drop lines, which a flat baseline then takes.

A flat baseline can leave part of the trace under the line, as on a drifting trace held at the level of its end. Area below the line counts against the peak, as with any hand baseline.

## What is written down

The answer of `process` carries `rules`, which belongs in the audit trail (docs/inside/rules-record.md):

* `in_words`: one line, such as "1 rule of the method left out 1 peak and held the baseline of 0 flat, in 1 of 1 run".
* `runs`: for each run, `run`, `file` and every rule with `removed` (retention time and area), `flattened` (retention time, area before and after, level) and `kept_by_hand` (retention times).

The notes of each run count what was left out and held flat, and each flattened peak carries a warning with its level.

## Trying them out first

`apply_rules` and `window_rules` (docs/inside/windows.md) take these four kinds beside `set`, `split`, `remove` and `only`. The three that take peaks out answer with plain `remove` edits, which leave the same peaks as the rules in the method. A flat baseline has no edit in 1.0: the preview says which peaks it would take and estimates the new area from the signal, and it acts only once the rule stands in the method.

## The numbers behind a smallest area

Thermo's [technical note 70698](https://assets.thermofisher.com/TFS-Assets/CMD/Technical-Notes/TN-70698-CDS-SmartPeaks-Cobra-TN70698-EN.pdf) (read 24 December 2026) takes as automatic minimum area the signal to noise ratio times the baseline noise times the smallest width, with a ratio of 2. With a noise of 0.05 mAU and a width of 0.1 min that is 0.01 mAU min, which is `"area": 0.6` here. Nothing works this out by itself: give the number.

## How it was checked

* `blood test engine/all engine/model`: the figures above, each refusal, hand edits, drifting and touching peaks, fitted curves, empty runs, and areas that are equal, zero, negative, huge, tiny or not a number.
* `python3 tools/prove_rules.py`: 300 random chromatograms with 4309 peaks. From the peaks found without rules and the raw trace alone, Python works out what each rule takes, and the level and area of each flat baseline with its own trapezoid sum. The same 1841 peaks are left, 297 areas on flat baselines included, the largest gap 1.2e-15. The previewed `remove` edits leave the same peaks in every case, and 133 previewed flat areas match what processing records.

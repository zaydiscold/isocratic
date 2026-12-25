# Windows, rules and time correction

## Pass marks set before implementation

Areas are in signal units times seconds. Times are in minutes. Check arithmetic within
1e-9 absolute or relative, and counts, choices, edit order and refusals exactly.
These are hand calculations and synthetic checks. No claim of a validated fuel or soil method.

| Check | Basis and pass mark |
|---|---|
| Hump and peaks | Hand. At minutes 0 through 4, heights 0,2,2,2,0 make 360 above the chord. With one reported peak from 1 to 3 of area 60, the apex sum is 60, the trace under its span is 240, coverage 2/3. With no peaks the hump remains 360. |
| Exclusion and blank | Hand. Mask that peak span and the remainder is 120. Subtract a whole-window blank of 30 to leave 90. A peak blank applies only to the apex sum. Overlapping spans count once. |
| Crossings and edges | Hand. A straight rise from -1 to 1 in one minute has 15 above zero. An apex exactly at an edge counts, a tail across it is flagged even if the apex is outside. On a triangle 0,2,0 the central minute above level zero is 90. |
| Sensitivity | Hand. With quiet readings -1,0,1 the mean is zero and sample deviation is 1. A two minute plateau at 2 measures 240 on that level, 120 and 360 after shifting it up and down. Its own chord gives zero. A linear slope on its chord gives zero. |
| Tracking and time | Hand. Markers at 2 and 6 with offsets -0.5 and +0.5 give 1.5 to 6.5. Map 1,3,7 to 2,5,7. Then 2 maps to 3.5 and 5 to 6. Refuse extrapolation, duplicate or reversed anchors and any lost ordering. |
| Rules | Hand. On a grid of 0.25, cutting a 1 to 3 peak at 2 yields two peaks. A cut at 1.25 is refused. One rule follows the same marker as it moves. Keep an apex on either edge of an allowed window. Warn on no hit, multiple hits, conflicts and hand overrides. Never clip a rule to a short run. |
| Replay | Synthetic. Give the generated edits to a copy of 1.0 on at least 100 distinct runs. Check the resulting counts and boundaries, every change and the predicted area changes against its edit record on clean traces with known widths. |
| Damage | Synthetic. At least 100,000 damaged requests, including unknown fields, wrong types, repeated times, short runs and extreme numbers. No trap or nonfinite result. Refuse known invalid cases. |

## Calling the package

Use `iso.windows.call(op, params)`. It returns `.Some(object)` for the three names below,
`.None` for anything else, or `iso.windows.Refused { why }` for a bad request. Unknown
fields are errors. Names, peak lists and times come from the caller. The caller owns
the trace and the list of hand edits. No operation changes either.

### windows

A full example for the two measurements of one range follows.

```json
{
  "times": [0,1,2,3,4],
  "values": [0,2,2,2,0],
  "peaks": [
    {"start_min":1,"retention_min":2,"end_min":3,"area":60,"area_percent":100,
     "height":1,"baseline":[1,1],"kind":"BB","manual":false,"warnings":[]}
  ],
  "markers": {"standard":0},
  "windows": [
    {"name":"total","start_min":0,"end_min":4,"baseline":"straight"},
    {"name":"without standard","start_min":0,"end_min":4,"baseline":"straight",
     "exclude":["standard"],"blank":{"peak_sum":0,"whole_area":30}},
    {"name":"standard","peak":0,"baseline":"straight"}
  ]
}
```

The answer has `windows` in the same order. The first row gives `peak_sum` 60,
`whole_area` 360 and `fraction_under_peaks` 2/3. The second gives 0 and 90.
For the third, the trace between 1 and 3 is flat. The chord gives 0, the recorded
baseline 120, and the finder reported 60. These are three different questions.

* Give full peak objects as returned by the finder. All peak numbers start at zero in
  the supplied list, which need not be sorted. Markers associate compound names with
  those numbers on this run. Either edge can be a time or an object such as
  `{"marker":"C10","offset_min":-0.05}`. Offsets default to zero. The output
  `span_min` shows the actual limits. A missing marker or a window outside the trace
  refuses the measurement. Overlapping windows are measured independently.
* `peaks` lists the included apexes. Both edges are inclusive. `gross_peak_sum`
  adds their reported areas, including the whole area of a straddling peak. This
  preserves the sign and the finder's treatment of dips. `negative_areas` and
  `dips` list the corresponding indices. `crossings` gives the peak number and
  left and right flags for every span cut by an edge, including unselected tails.
* `gross_whole_area` integrates the positive part of the trace above one baseline.
  It interpolates the signal at both edges, splits at zero crossings, and integrates
  each linear piece on the actual time axis. Minutes are multiplied by 60. There
  is no implicit bridge over missing data. Supply continuous readings only. A long
  interval in this input is treated as one straight segment.
* `exclude` takes indices or marker names. Each excluded peak leaves the apex sum
  and its entire intersecting span is masked from the trace, including any hump
  underneath. Overlapping masks count once. `under_peaks` is the positive area
  in the union of the remaining spans after masking. Its share of the gross whole
  is null when the denominator is zero. This is spatial coverage. A fitted curve's
  contribution cannot be inferred from its span.
* Measure the blank separately under the same settings and supply both gross
  numbers in `blank` as shown. `peak_sum` and `whole_area` subtract their respective
  blanks and keep negative results. Sensitivity holds the supplied whole-area
  blank fixed. This does not align or subtract blank traces point by point.
* Choose `straight` for the chord between the two raw readings. Choose `level`
  with `"quiet":[0,2]` for the arithmetic mean of the sample readings in that
  closed stretch. At least three readings are needed. Quiet edges accept markers.
  `levels` gives the baseline heights at the two edges.
* `by_baseline` gives the net area for the chord, either endpoint held level,
  and the quiet mean when provided. Select a single `peak` in place of the two
  edges to include `recorded`, the trace above its stored line or piecewise curve.
  `range` gives the minimum and maximum over these choices. Endpoints on a peak
  can make these deliberately severe alternatives. It is a sensitivity check.
* `noise.raised` and `noise.lowered` are the net areas after moving the selected
  line by one estimated standard deviation. A quiet stretch uses the sample
  deviation with divisor n minus one. Without one, linearly predict each interior
  reading from its two neighbours with weights 1-w and w. Divide the absolute
  residual by sqrt(1 + (1-w)^2 + w^2). Take the median and divide by the median
  absolute standard normal deviate, 0.6744897501960817. This assumes independent
  noise and a locally straight trace. A warning flags the approximation. With
  fewer than three samples in the window it returns a warning and no estimate.

### window_rules

```json
{
  "rules":[{"kind":"set","start_min":1,"end_min":4}],
  "runs":[
    {"name":"first","times":[0,1,2,3,4],"values":[0,0,2,1,0],"peaks":[]},
    {"name":"short","times":[0,1,2,3],"values":[0,0,2,1],"peaks":[]}
  ]
}
```

The first run proposes a new peak with a warning that none was found. The second
warns that the time is outside the run and produces no edit. Supply a run's
pre-edit peaks, optional `markers`, and any existing `hand` list of 1.0 edits.
For example `{"kind":"split","at_min":{"marker":"reference","offset_min":0.02}}`
tracks a reference peak separately in every run.

| Rule | What happens |
|---|---|
| set | One peak over start_min through end_min replaces the included apexes. At least four samples after rounding to the grid. |
| split | A drop at at_min in exactly one peak, with at least two intervals left on each side. |
| remove | Remove apexes from start_min through end_min inclusive. |
| only | Keep apexes from start_min through end_min inclusive. Emit up to two Remove edits, ending between the last rejected apex and the protected edge. This filters existing detections. It cannot rerun the finder. |
| leave_out, smallest_area, smallest_share | The rules of the method (docs/inside/rules.md), with the settings they have there. One Remove edit for each peak taken. They act on what the four rules above leave. |
| flat | No edit, since 1.0 has none for it. Names the peaks and estimates their area from the signal. It acts when it stands under `rules` in the method. |

Each output run contains `changes` in rule order. Each entry lists resolved bounds,
hits, warnings and edit count. Applied rules also give the first edit index,
count change and before, after and change in area for the affected peaks.
`rule_count_change` and `rule_area_change` describe the rule list alone.
`rule_edits` holds its generated edits. Pass `edits`, which already appends the
original hand list once, to 1.0 or the port's normal processing path. Record the
rules, resolved bounds and preview beside the normal edit record for provenance.

Edits require an even grid. Set uses the smoothed endpoint heights and signed
trapezoids of 1.0. Split uses signed trapezoids on the original drawn baseline.
Give the finder's `peak_width_min` and `widening` to reproduce its smoothing.
Defaults are 0.08 min and 0, reported back. Values are optional for preview.
Without them, new areas for Set and Split are null with a warning. With them,
bridged spikes, folded dips, sampling roundoff or different widths can still
change the answer. The final edit record after processing is authoritative.

The conflict policy is conservative. An ambiguous cut, missing marker, clipped
rule or empty removal produces no edit. Set can deliberately draw a missing peak.
A matching manual peak or conflicting hand edit suppresses the whole rule.
Two rules touching the same apex or intersecting edit spans are both withheld.
The four rules of the method do not take part in these clashes. A cut reserves its entire original peak. Use one only rule per list. Edits wholly
inside its keep range can coexist. Warnings count rules from one. Malformed input
refuses the request, while run-specific misses are visible beside that run.

### correct_times

```json
{"references":[[1,2],[3,5],[7,7]],"times":[1,2,3,5,7]}
```

Supply measured and target minutes for each reference peak, already paired and in
order. The reply repeats `references` and gives `old_new_min` pairs
`[[1,2],[2,3.5],[3,5],[5,6],[7,7]]`. Each interval has its own straight line.
Both axes and the query times must increase strictly. Outside the references,
on reversed anchors or if rounding merges distinct times, the operation refuses.
It does not alter raw samples or areas.

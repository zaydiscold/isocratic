# The fast finder

`iso.fast` (in `engine/fast`) is a second way to find and measure peaks. It is not 1.0's finder made
quicker: it is another method, with its own steps. The faithful port of 1.0's finder is `iso.peaks` and stays the default.

There are three choices: `faithful` (1.0's finder, the default), `fast` (the fast finder for every
trace) and `auto` (the fast finder where a rule lets it, 1.0's finder everywhere else).

This page says how to turn them on, what `auto` takes, and where the fast finder is worse. How to call it directly is in `engine/fast/README.md`.

The measurements on 24 and 25 December 2026 used a shared M4 Pro. Load varied by test. Instructions do not move with load, cycles move by a few percent, times by a
third or more. Read the times as an order of size and the instructions as the measurement.

## Turning it on

It is off unless a program asks. `iso.all.engine()` hands the engine 1.0's finder exactly as
before, and all 15,726 recorded answers stay the same with `iso.fast` linked in.

```blood
let e = iso.all.fast_engine()      // like engine(), with the fast finder
iso.all.fast(mut e)                // or turn a live engine over
iso.all.auto(mut e)                // the fast finder where the rule lets it (auto_engine() makes one)
iso.all.faithful(mut e)            // and back to 1.0's finder
```

`engine/all/fast.blood` holds the fast finder's side of it and `engine/all/auto.blood` the choice. What changes hands is the three parts that look for peaks,
`widths_for`, `find` and `complete`. Reading files, joining traces, spectra,
identifying compounds and every number worked out after the peaks stay as they are. 1.0's own
carryover case from `tests/decisions.rs` gives the same verdicts with the fast finder underneath
(a test in `fast.blood`).

Things to know before using it:

- **Every result says who found it.** The first note of each fast run is "Peaks found by the fast
  finder, not by the finder of Isocratic 1.0".
- **Changing finder forgets kept peaks.** The engine keeps what was found per run and settings.
  `fast`, `auto` and `faithful` empty that, because peaks from one finder mean nothing to the other.
- **A shell that builds its engine anew for every call** and carries `Held` across (the browser
  does) must build it the same way each time, or empty `found`, `aside` and `readings` when it changes. That is
  why the choice is a function a program calls and not an operation: an operation would be lost
  with the engine it was said to.
- **Hand integration.** With `fast`, a list containing `integrate` uses standard completion on the fast
  peaks and adds a note. With `auto`, edits go to 1.0. The width from the first search can still
  change unedited peaks. On a 40,000 point test, all three gave the hand cut from 5.8 to 6.2 min
  an area of 19.9862. The two other areas under `auto` differed from 1.0 by +0.0033 and -0.0004.
  A tangent skim without a valley returned `changed: false` for both choices. Like `fast`, `auto`
  declines method cuts that require 1.0 throughout.
- **Other hand edits and the dead time search again.** The fast finder works both into the search, and a
  part is a plain function that can keep nothing, so with an edit or a `void_min` it searches the
  run again (0.4 to 60 ms below). Without them, what `find` kept is the answer.
- **The `slope` setting is read, but not as 1.0 reads it.** A peak counts when its side climbs
  faster than the setting, and its feet are drawn in to where it climbs or falls a third as fast.
  That is 1.0's meaning, on another trace: the fast finder asks it of its smoothed, thinned working
  trace over a third of a peak width, 1.0 of three points in a row at the full rate. On made-up
  runs with a slope set the fast finder missed 445 true peaks where 1.0 missed 265. `auto` gives
  every run with a slope setting to 1.0's finder.
- **Gaps:** a peak that stands over missing points carries 1.0's warning, in 1.0's words. Nothing
  else is done about a gap by either finder: the reader has bridged it before the finder sees it.
- `unquiet`, `sway`, `clear`, `bare`, `dips` and `folded` of `iso.model.Found` stay empty. Nothing
  outside `iso.peaks` reads them today.

## `auto`: the fast finder only where it has earned it

Short everyday runs take 1.0's finder a few milliseconds, nobody waits for them, and there the
fast finder is the weaker one. Long runs take 1.0's finder 0.4 to 1.2 s, and there the fast finder
was the more accurate on made-up traces. `auto` is the choice between them, made for every trace.

### The rule

A trace is searched by the fast finder when all of this holds. Anything else goes to 1.0's finder.

1. **It has 20,000 points or more** in the window that is searched. Below that 1.0's finder is done
   in milliseconds and nothing is gained. This is asked before anything is searched.
2. **No `slope` is set and no points are missing.** Also asked first.
3. **The fast finder could read it,** and found a peak width to work with.
4. **The run is at least 80 peak widths long.** A shorter run shows the fast finder too little
   baseline.
5. **There are at least 12 points across a peak.** No long run sampled more coarsely than that was
   ever judged, so none is taken.
6. **The baseline is smooth:** it does not wander by more than fast noise explains, no step or
   change of level had to be taken out of it, and no regular ripple runs through the trace. (A run
   so full of peaks that no stretch is quiet looks like a wandering baseline to the fast finder,
   and goes the same way.)
7. **The run does not start or end on a peak.**
8. **Under no peak does the baseline move by more than 30% of that peak's height.** A step in the
   baseline that the fast finder did not see as one comes out as a wide, low peak with one foot
   high above the other. Every false peak of this kind in the first development set had this sign.
9. **At most 5 peaks in 100 are cut at a valley.** The fast finder fits curves to peaks that run
   into each other and cuts at the valley where no fit holds. Where that happens to many peaks its
   areas are worse than 1.0's.
10. **Nobody has edited its peaks by hand.** An edit on a run the fast finder found sends the run to
    1.0's finder, which searches and applies the edit.

Rules 3 to 9 are read off one search by the fast finder, made with the peak width it sees itself,
whatever width the method or the sequence sets. So a trace gets the same choice every time, alone
or in a sequence. When the engine then hands the sequence's width back, the fast finder searches
with it and the rule is asked again of that result: if it now shows a sign, 1.0's finder searches.
That is the falling back afterwards. It costs one fast search that is thrown away, 2 to 20 ms on
the long runs it applies to.

The numbers in the rule are `FEW`, `SHORT`, `COARSE`, `MOVED` and `JOINED` at the top of
`engine/all/auto.blood`, and `rule` there is the rule.

### What the answer says

A run the fast finder searched begins its notes with "Peaks found by the fast finder, not by the
finder of Isocratic 1.0". A run that `auto` gave to 1.0's finder uses 1.0 at the chosen width with
a note beginning "Peaks found by the finder of Isocratic 1.0, because ". Reasons include
"the trace has 2001 points, and the fast finder is taken from 20000", "the baseline changes its
level", "3 of 41 peaks run into a neighbour and no fitted curves held", and so on.

## Accuracy beside speed

### Made-up traces with known areas

The traces of the race, scored against the areas they were made from. 1.0 and the port are one
column because they write the same bytes.

| Trace | Finder | True peaks found | Peaks that are not there | Area error, median | 95% within | Worst |
|---|---|---|---|---|---|---|
| everyday, one run | 1.0 | 8 of 8 | 0 | 0.402% | 4.89% | 7.08% |
| | fast | 8 of 8 | 0 | 0.484% | 2.71% | 3.66% |
| 10,000 points | 1.0 | 60 of 60 | 0 | 0.118% | 1.03% | 1.97% |
| | fast | 60 of 60 | 0 | 0.088% | 1.10% | 2.08% |
| 300,000 points | 1.0 | 60 of 60 | 0 | 0.053% | 0.53% | 1.02% |
| | fast | 60 of 60 | 0 | 0.018% | 0.22% | 0.53% |
| 1,500,000 points | 1.0 | 60 of 60 | 0 | 0.041% | 0.62% | 3.08% |
| | fast | 60 of 60 | 0 | 0.011% | 0.24% | 0.32% |
| crowded | 1.0 | 462 of 500 | 0 | 0.076% | 1.95% | 45.0% |
| | fast | 477 of 500 | 0 | 0.050% | 1.94% | 39.6% |

Larger sets (the fast finder was frozen before the fresh ones were
drawn, and they were scored once):

| Set | Finder | Found | Median | 95% within | Worst | Over 5% with no warning |
|---|---|---|---|---|---|---|
| 1,000 everyday runs, 8,000 peaks | 1.0 | 7,997 | 0.422% | 7.86% | 394% | 449 |
| | fast | 8,000 | 0.155% | 2.32% | 18.6% | 25 |
| the same from a fresh seed | 1.0 | 7,996 | 0.383% | 7.06% | 399% | 416 |
| | fast | 8,000 | 0.146% | 2.22% | 19.9% | 39 |
| crowded, fresh seed, 500 peaks | 1.0 | 473 | 0.074% | 2.53% | 23.6% | 3 |
| | fast | 492 | 0.050% | 1.36% | 3.7% | 0 |

### Where the fast finder is worse, in one list

- **A step in the baseline of a long run that it does not see as one** becomes a wide, low peak
  that is not there: 11 such peaks in 1,162 runs of the first development set, none from 1.0.
  `auto` sends such a run to 1.0's finder by the sign it leaves (rule 8).
- **A run so full of peaks that nothing is quiet** is taken for a wandering baseline. The least
  height goes up to five times the wander, small peaks are lost, and heights are measured from a
  baseline drawn through the valleys. It now says so in a note. `auto` sends it to 1.0's finder.
- **A `slope` setting** is not read as 1.0 reads it (see "Turning it on").
- **Very close pairs it sees as one** (resolution 0.30 above): held by a warning now, not resolved.
- **Real runs of a few thousand points with about 5 points across a peak**, which is every real
  public run on this Mac: of 1,865 peaks that both finders find, 1,287 have areas more than 5%
  apart, 45 of those with no warning from either, and there is no truth to say which is right.
  The large peaks agree within a few percent, the small ones and the merged ones do not (see
  `auto` above). `auto` gives all of these runs to 1.0.
- One made-up run at 100,000 points (`rate100k`): median 0.089% against 0.034%.
- Lone peaks on a level baseline, at every height (`scripts/truth.py`): for peaks 10 to 30 times the
  noise, a median error of 1.03% with 95% within 3.77%, against 0.86% and 3.12%.
- Steep baselines (`scripts/hard.py`): 31 peaks over 5% off with no warning against 11, and 943
  within 5% against 966. It invents 4 peaks there where 1.0 invents 18.
- A run cut half a width before the top of its last peak: the fast finder gives none of 30 such
  peaks, 1.0 gives 12.
- One peak that is not there in 2,000 fresh runs (at 2.45 times the noise, with three warnings),
  against none for 1.0.
- Coarse traces: at 1,200 points the worst area is 5.76% off against 3.02%.
- On the everyday run and the 10,000 point trace of the race, the median or the tail is a little
  behind (a median of 0.484% against 0.402%; 95% within 1.10% against 1.03%).
- Widths of tall peaks about 1% off, and the notes 1.0 gives that it does not (listed above).

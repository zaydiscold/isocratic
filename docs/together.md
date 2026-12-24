# Many runs side by side

The page **Together** shows every run as a strip in one picture. Signal is grey. Colour appears only
where a run departs from the rest: orange for more than usual, blue for less. A sentence on top says how
many runs agree and which do not. It opens as soon as three runs are open.

- Click a strip, or walk with the up and down keys. That run opens over the usual band, with the
  difference below it. The left and right keys jump from one odd run to the next.
- Click a coloured difference, or press Enter, to open that place in Review.
- Drag across the picture to look closer. **Show all** goes back.
- **Reference runs** are the ones that show what is usual. Until you choose, all samples and checks count,
  and the page says so. Your choice is kept in the project, can be undone and stands in the audit trail.
- **Peak table** lists every peak by run, without names, and saves it as CSV.
- **See thirty runs together** on the start screen opens example injections with four planted faults.

The same from a terminal is `isocratic together <files or folder>`, and for agents the tool `compare_runs`.
`--reference <text>` can be repeated, `--no-stretch` only moves runs and never stretches them evenly, `--table` prints every peak in every run as CSV, and `--demo` uses the built-in thirty example injections. `--from`, `--to`, `--signal` and `--time-unit` limit what is compared. In a project file, a run marked `"reference": true` is a reference run when it opens in the app.
For two runs there is [Compare](two.md).

## How it is worked out

**Lining up.** Every run is slid over every other one, up to 3% of the time compared, and the best cosine
is kept. The most alike pairs form a tree, and each run takes its place through its closest neighbour. Then
it is moved to fit the peaks that most runs share. If five or more peaks clearly ask for it, it is also
stretched evenly, by 5% at most. Nothing is ever bent. Free warping makes any two traces look alike: in our
study it raised the likeness of unrelated samples from 0.215 to 0.801, and a run turned back to front reached 0.900.

**When a run does not line up.** Its best match has to reach 0.70. It also has to beat the mirror image of
that match, which cannot really match, unless it is above 0.95. And a chain of such matches has to connect it
with the reference runs. Otherwise the page says so and shows the run as recorded. Above 300 runs, each is
compared with its 150 neighbours on either side.

**The same peak in every run.** Peaks crowd around the same lined-up times. Each crowd is one row. A run gives
at most one peak to a row, and the order of peaks is kept. A star marks a cell where a second peak lies as near.

**What is usual.** At every moment the middle value of the reference runs, and around it a band: three
standard deviations (from the median distance), four times the noise, and 4% of the signal. If the typical
reference run leaves that band, the band is widened until it fits with half as much again to spare. A departure
counts only if it is there both at the run's own size and as it stands, so a weak injection is one remark and
not twenty. With fewer than five reference runs the band is twice as wide, and no run is judged.

**Signal no reference run has.** The part of a run's area that lies outside everything the reference runs show.
The limit comes from holding each reference run against the others: the upper quarter plus three times the
distance between the quarters, and never below 1%.

**Likeness.** Cosine and correlation beside the middle of the reference runs. They are shown because people are
asked for them. They do not decide anything: see the five mixed oils below.

**Drift.** The middle slope between all pairs of runs (Theil and Sen) of time, peak size and noise. It is
mentioned from eight runs on, if chance alone would order the runs that way less than about 3 times in 1000
(Mann and Kendall), and if it is large enough to matter. Runs count in the order they were acquired when every
file says when, else in the order of the list.

Standards and blanks are shown and not judged, because they differ on purpose. Standards you choose as
reference are.

## How it was tested

| Data | Result |
|---|---|
| 30 simulated lots from the design study, faults planted by someone else's script, not used for tuning | 4 of 4 faults found, 0 of 26 good runs flagged |
| 30 example injections in the app, used while building | 4 of 4, 0 of 26 |
| 117 wasp wax runs by GC ([Zenodo 7378368](https://zenodo.org/records/7378368), CC0), hydrocarbon C27 as witness | Error of the lined-up time 0.018 min (root mean square), worst 0.067. Without lining up: 0.145 and 0.380 |
| The 2 failed injections among them | Both refused, all 117 others kept |
| 29 wasp runs turned back to front, each put among 44 real ones | 0 of 29 lined up. In the same trials up to 4 of the 44 real runs were refused as well |
| Oils by HPLC, the half not used for tuning: 37 olive oils as reference | 23 of 23 other oils and 5 of 5 mixed oils flagged. 4 of 34 good olive oils flagged too |
| Cosine below 0.90, the common rule, on the same oils | 22 of 23 other oils, 2 of 5 mixed oils, 0 of 34 good ones |
| 200 simulated runs of 5,000 points in the browser | Compared in 1.2 s, the next run in under 20 ms, on a busy M4 Pro |

Two ways of judging the oils were compared on the half used for tuning, with the limits the app now uses. The band
alone caught 20 of 21 other oils and flagged 2 of 20 good ones. The share of signal no reference run has caught
21 of 21 and flagged 1 of 20. The band says where, the share says that a whole sample is something else, so both
are used.

The oils have no named licence and are not in this repository. The wasp runs and the simulated lots are, cut
down, in `crates/core/tests/fixtures`. Even stretching made no difference on the wasps (0.0176 against 0.0177).
It is there for sequences whose flow or temperature drifts.

## What it cannot do

- A run that agrees shows no difference that this method can see. That does not prove it is the same sample.
- It compares one detector signal. Two compounds that come at the same time and swap places go unseen.
- About one good natural sample in eight was flagged on the oils. Samples from nature need many reference runs
  from several harvests.
- In a mixed set more than a third of the runs can be flagged: with all four wasp species as reference, 49 of 119
  were. Compare like with like, or choose the reference.
- Runs that share few peaks do not line up, even when their times are right. The four drinks in the coffee demo do not.
- A size of 55% was read as 54%, and one of 58% as 60%. Treat it as a hint about the injection, not an amount.
- The limits were set on few kinds of data. No validated or regulated method stands behind them.

# Planning the next gradient

Use **Plan** to see which peaks might change places or run together if you change the gradient.
Start with two or more runs of the same mixture at different gradients. Keep the column and the two
solvents the same. The stronger solvent must make the compounds come out sooner.

So far we have tested the predictions only on simulated mixtures. Confirm the gradient on the instrument.

1. **Choose the runs** and fill in the gradient of each, as set at the pump. Best are two of which one is
   about three times as long as the other (5 and 15 minutes), and a third that starts higher.
2. Fill in the **dead time** and the **dwell time**, which is the dwell volume of the instrument divided by the flow.
3. Check **which peak is which**. It is proposed from the share of the area and the order. Peaks can change
   places when the gradient changes, which is the whole point, so look at it.
4. Read the map. Each spot is one ramp with a different start or duration. Green meets the checks below,
   sand is unsure, grey has a pair that is not parted and white is too far from the runs. Click a spot to see the peaks.
5. **Run it, then add that run.** The table then says how far off the prediction was.

*Plan a gradient* on the start screen opens three example runs in which two peaks change places.

## Try a hold and two ramps

In **Gradient**, enter `0 5, 2 5, 8 40, 12 95`. Each pair gives the minute and the percentage of strong solvent.
Hold at 5% for two minutes, reach 40% at minute 8, then 95% at minute 12. Drag a point on the chart
and watch the predicted peaks move. Check which pair has the lowest resolution and when the last peak leaves.

If a run you already made has several steps, choose **Steps** beside that run and enter its pump settings the same way.

## From a file

From a terminal: `isocratic plan plan.json` (`isocratic help plan` shows one, `isocratic plan demo` works at once).
For agents: `plan_gradient`. Without compounds in it, both propose the matches from the files and hand them back.

A plan file has `dead_min`, `dwell_min` (dwell volume divided by flow), `goal` (wanted resolution, default 1.5), `runs` and optional `try`. Each run has `name`, `file` and `program`, a list of `[minute, percent strong solvent]` pairs, and may also give `signal` and `injection`. To name the peaks yourself, add `compounds`: each has `name`, `at_min` (one entry per run, `null` where not seen) and optional `width_half_min`. For the map, `map` takes `minutes` (`[shortest, longest]`), `start` (`[lowest, highest]`) and `end`. Leave `goal`, `compounds`, `try` and `map` out to let the planner propose matches and use its defaults.

## How it is worked out

**Retention.** ln k = ln kw + 2 ln(1 + Bφ) − Sφ/(1 + Bφ), where φ is the part of strong solvent [1]. Two of these
are fitted to every compound: one with B = 0, which is the usual straight line [2], and one with B = 1.3, the
middle of what small molecules show. Each has two free numbers, so two runs are enough. With three or more the
remaining misfit is shown, and the times on the page come from the model that fits better.

**When a compound leaves.** The time it spends in each mixture, divided by k, adds up to the dead time. For the
equation above that sum has an exact solution on every straight stretch of a gradient, so holds and several
ramps work as well as one. The dwell time comes before the first stretch.

**Width.** The plate number comes from the measured widths. A compound with no usable width borrows the middle plate number from the others. If none have widths, the planner warns you that it has assumed a plate number. A rising solvent pushes the tail of a band
forward and makes it narrower [3].

**Safe** means all of this: every pair reaches the wanted resolution in both models, the gradients right beside
it on the map do too, and it is not more than half as steep again as the steepest run, or that much gentler than the gentlest.
**Fastest** also keeps a tenth in hand. When the times of any compound are more than 2% from both models,
nothing is called safe, because a peak is probably matched wrongly.

## How often it is right

Tested on simulated mixtures of eight compounds, whose bend B lay anywhere from 0.6 to 2 and was not told to the
planner. Their times were worked out by another program, step by step, and were 0.002 minutes uncertain. 240
mixtures per line, none of them used while the rules were chosen. "Right" is a true resolution of 1.5 or more.

| Runs | Called safe | Fastest | Most room | Times of the proposal, 95 of 100 within |
|---|---|---|---|---|
| Three | 98.9% right | 98.4% right | 99.2% right | 0.6% |
| Two | 98.1% right | 95.5% right | 95.5% right | 1.0% |
| Three, compounds that hardly bend (B up to 0.3) | 99.9% right | 99.3% right | 99.3% right | 0.4% |

About half of the mixtures had no safe gradient at all, and the page says so.

**A wrong dwell time does harm.** Told 0.2 minutes too much, its fastest proposal is right in 94% of mixtures in place of 98%, one time in twenty is
more than 11% off, and a few places on the map that it calls safe are far from it (lowest true resolution 0.5). That is why the page asks and does not guess.

Do it yourself: `python3 scripts/plan.py 240 5000`, with `--two`, `--straight` or `--slip 0.2`.

## What it cannot do

- **It was not yet tested on real mixtures under many gradients.** The numbers above say that the arithmetic and the
  rules hold when compounds follow the equation. Real ones can also change with pH, load and temperature.
- With two runs, most wrong matches cannot be noticed.
- It changes the gradient only. Another solvent, pH, temperature or column often changes more.
- A substance that was hidden under another peak in every run is not in the plan.

The solver agrees within 0.000002 minutes with a step by step solution for seven compounds and gradients, and the width
within 1% with a chain of 300 mixing cells (`crates/core/tests/plan.rs`).

## Sources

1. U. D. Neue, H.-J. Kuss, *J. Chromatogr. A* 1217 (2010) 3794.
2. L. R. Snyder, J. W. Dolan, J. R. Gant, *J. Chromatogr.* 165 (1979) 3.
3. H. Poppe, J. Paanakker, M. Bronckhorst, *J. Chromatogr.* 204 (1981) 77.

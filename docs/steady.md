# How far to trust one number

Every result gets a word, a list of what would move it, and its sums. All three sit beside the chart in Review, under the selected peak. None of them changes a result.

## The word

Isocratic looks for the peak again with 0.6 times and with 1.7 times the peak width. Hand edits stay. The three answers are compared, the area or the amount, whichever moves more.

| Word | When |
|---|---|
| Steady | The three lie less than 1% apart, and the peak carries no warning except "Not fully separated" |
| Moves a little | Less than 5% apart, or under 1% with a warning |
| Hangs on choices | 5% or more, or the peak is not found with one of the widths |

**It is not an error bar.** It says whether the number depends on how you look. It does not say how far the truth is.

### How often the word is wrong

`scripts/steady.py` makes runs with exactly known areas and looks up the truth. "Wrong" means more than 2% off. The rule was chosen on other runs than these.

| Runs, from number | Peak shape | Peaks found | Called Steady | Of those, wrong | Wrong peaks called Steady | Good peaks not called Steady |
|---|---|---:|---:|---:|---:|---:|
| 300, from 9,000,000 | textbook | 4,785 | 82.0% | 1.38% | 16.8% | 13.3% |
| 300, from 9,500,000 | another | 4,882 | 76.4% | 1.66% | 12.6% | 16.4% |
| **Both** | | **9,667** | **79.2%** | **1.52%** | **14.2%** | **14.8%** |

So about 1 in 66 peaks called Steady is off by more than 2%, and about 1 in 7 bad peaks slips through. Of the 299 peaks that hang on choices, 66% were wrong.

The true area lies between the three answers for only a third of all peaks. That is why the app never prints them as "plus or minus".

Eight real lactose injections of known strength (published with [hplc-py](https://github.com/cremerlab/hplc-py)), four of them used as standards: five were called Steady. Those five were off by up to 3.9%, though the three answers lay within 0.7%. Making up the solutions and injecting them is not in the trace, so no word about the trace can cover it.

### What it cannot see

- **A hidden peak.** Give a peak a partner of a fifth its size at a resolution of 0.5 and the area is 20% too large. The word is still Steady. A test keeps this on record.
- A bad injection, a lost sample, a wrong dilution.
- Humps, solvent fronts and overloaded detectors were not in the test runs, so the rates above say nothing about them.

## What moves this number

Each choice is made in a copy of the sequence and the whole calculation runs again. So the number shown is the number you would get. The largest change comes first.

| Choice | What is tried |
|---|---|
| Peak width | 0.6 and 1.7 times |
| Baseline | Drawn straight, where it follows a bend. Up to the valley, where peaks touch |
| Merged peaks | Cut or fitted, the other way round |
| Start, end and cut | A quarter of the width at half height earlier and later |
| Hand edits | Without the ones that touch this peak |
| Standards | Each one left out |
| Curve | Straight, through zero, quadratic |
| Weighting | None, 1/x, 1/x² |
| Response | Height in place of area, or the other way round. Without the internal standard |

A baseline drawn up to the valley cuts real area away. It is in the list, because some software does it, but it does not count in the range. Point at a choice that changes the baseline and the chart draws it.

In the large amount above, the lighter digits are those that change within this range.

## The sums

"Show the sums" goes from the trace to the amount: points, baseline, area, response, curve, amount, dilution. Each sum is written with nine digits, and the next step starts from the printed number. If the chain ever missed the engine's own result by more than a part in 100,000, the page would say so. "Copy the points" gives time, signal and baseline of every point, to add up in a spreadsheet. Two things cannot be redone by hand: the area under a fitted curve, and the exact course of a bent baseline between the points kept of it. The page says so there.

## A standard with the wrong label

Isocratic leaves out each standard, then each amount, then swaps each pair of labels, and looks at how well the others agree. It speaks up only when all of this holds:

- Exactly one explanation fits.
- There are enough others: five amounts for a line, four through zero, six for a quadratic curve.
- The others come within a third of the error limit in Method (15% if none is set).
- The odd one is off by more than that limit, by more than five times what is left among the others, and by more than their scatter allows (Student's t at 1%). The ends of a curve are foretold less well, so there it takes more.

It then says what the others read the standard as, and whether the other compounds tell the same. It changes nothing and leaves nothing out.

Tested on 1,200 made sequences of six standards with 2% error from preparing them (`scripts/steady.py 1200 500001 --labels`):

| One standard off by | Sequences | Named the right one | Named another |
|---|---:|---:|---:|
| Nothing | 600 | | 0 |
| 10 to 15% | 76 | 10 | 0 |
| 15 to 20% | 75 | 36 | 0 |
| 20 to 30% | 142 | 113 | 0 |
| 30 to 50% | 307 | 259 | 0 |

It stays silent about many wrong standards, mostly at the ends of the curve. **Silence does not mean the labels are right.** An earlier rule without the scatter found more, but accused a good standard in 10 of 300 clean sequences, so we dropped it.

## Where else the word appears

A ring beside a result in Results means it hangs on choices. The report counts the words and spells out each result that hangs. Both saved tables have a column. At the terminal: `isocratic explain project.json`. For agents: `explain_result`.

## Speed

The answer is worked out 0.14 seconds after the selection stops moving, once, and then kept. With the demo's 14 runs it took 5 to 75 ms. Very large sequences were not timed.

## Figures for a journal

Figure, then "Figure for a journal". The SVG has its true size in millimetres, is drawn in points, and keeps letters as text. It has no clipping masks. The PNG has 300 or 600 dots per inch written into it. A run moved up or down has no true height any more, so a bar replaces the axis. "Absorbance" appears only when the unit is AU or mAU.

Checked: size, letters and greys in the file itself, and the page size after conversion with librsvg. Not checked: Illustrator.

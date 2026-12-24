# One run against another

The page **Compare** sets a run against a reference, peak by peak: what is new, what is gone, what is larger
or smaller, and by how much. Fresh against stressed, batch against batch, before against after, what the label
says against what is in the bottle. It is there as soon as two runs are open.

- The reference stands above the line and the run below it. **Overlaid** lays one on the other.
- Colour appears only where they differ: orange for new or more, blue for gone or less. The strip below shows
  the difference itself.
- **Small peaks** lets the main peak run out of the picture, so that the small ones can be seen.
- Click a peak or a row, or walk with the arrow keys. Drag to look closer. Escape shows everything again.
- **Compare two runs** on the start screen opens example pairs: a stressed peptide, an antibody after freezing
  and thawing, two seized samples of methamphetamine, two batches of ecstasy tablets, two syntheses of an oligonucleotide, a nicotine liquid.

From a terminal it is `isocratic diff fresh.cdf stressed.cdf`, and for agents the tool `compare_two_runs`.
For five or more runs of one method, [Together](together.md) says which of them differ from the rest.

## How it is worked out

**The areas** are the ones every other page shows, from the same engine and the same settings.

**Lining up.** The second run is moved, by up to a tenth of the time compared, and where the peaks ask for it
stretched evenly, by 8% at most. It is never bent. The move has to be held by at least three peaks, or a third
of them, unless the two patterns are very alike. Where nothing fits, the runs are compared at the times they
were recorded, and the page says so.

**The size of the injection.** When at least three peaks can be measured well and two thirds of them changed by
one factor, that factor is taken out first and named. Where many peaks changed, the largest group that shares a
factor decides, if it holds at least four peaks and no other group comes near it. Peaks that are cut off at the
limit of the detector have no say. When nothing settles it, the page says so and takes nothing out. A weaker sample looks exactly like a smaller injection,
so where the amount matters, untick **Take out injection size** or give `--keep-size`.

**What counts as a difference.** A change above 5%, or the limit you set, that is also four times what noise
can do to that area. A smaller peak that changed by more than the limit, but not by more than noise can do, is
called the same, with the reason beside it.

**Gone, or only out of sight.** A peak is new or gone only where the other run leaves no room for it. If noise
could hide it, if a larger peak stands at that time, if the other trace rises there without a clear peak, if
readings are missing, or if the other run was not recorded there, it is called **Not sure**. So is a peak that is
cut off at the limit of the detector, unless even what is left of it is the larger one.

**A window.** `--from` and `--to` are times of the reference. In a run that comes out later, the window moves along.

**Purity.** When the largest peak makes up at least half of all peak area, its share in both runs is given. It
is a share of the area of all peaks found, not of the weight, and a peak hidden under it counts as part of it.

**Units.** A run in AU beside one in mAU is counted in the unit of the reference, and so are mV and V, or µS/cm and
mS/cm. Units that do not count the same thing cannot be set against each other. Then the factor that most peaks
share is taken out, or where there is none each peak is compared as a part of its own run.

## What it cannot see

- Two substances under one peak. A resolution below about 0.6 looks like one peak in both runs.
- Whether two samples are the same. No difference found is not a proof, and two seized samples with one pattern
  of impurities need a validated method and an expert before anybody says they share a source.
- One pair says nothing about how much two injections of the same sample differ. Inject each at least twice.

All of this was tried on simulated runs with known differences. It has not been checked against real stressed
samples by a laboratory.

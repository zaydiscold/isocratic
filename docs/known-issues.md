# Known issues

What is known to be wrong or weak in this version, found by our own tests and by reviewers. Fixed ones move to the [changelog](../CHANGELOG.md). Found another? [Report it](https://github.com/zaydiscold/isocratic/issues/new), with the file if you can share it.

## Finding peaks

- Two peaks so close that they show one top are measured as one. A shoulder or a fit that does not match is pointed out, but not every hidden peak can be.
- How a fused group is divided depends on the model. Below a resolution of about 0.8 the parts can be off by tens of percent, while their sum is right.
- Empty baseline added to the end of a run can move the areas of small peaks near the noise by a few percent, because the baseline is drawn from the whole trace.
- An empty cell in the first or the last row of a table drops that row without a word. No peak changes by it.

## Comparing two runs

- When more than about half of the peaks changed, each by its own factor, the size of the injection cannot be told from the data. The page says so and takes nothing out. When most peaks change by one and the same factor, that looks exactly like another injection size, and is taken out as such.
- Two runs in which nearly everything changed and that also moved by several percent may not line up. The page says so, and then a peak that only moved counts as gone and new.
- In crowded runs, parts of a fused group can be called larger or smaller when only the dividing line moved. Such rows say that the peak is merged with a neighbour.

- The saved table of a comparison does not name the two runs.

## Many runs together

- A run that could not be lined up has an empty row in the peak table, like a run without peaks. The page says above the table which it is, the saved file does not.
- When a run lacks a peak, the share of "signal no reference run has" counts what is missing as well.

## Tables, reports and figures

- "One table of the named compounds" leaves out the peaks without a name. "Every peak as CSV" has them all. A run without any peak is in neither.
- The printed report holds the results, not the comparison that is open.
- A journal figure that is too narrow drops some numbers, and its suggested caption still lists all of them. In a figure of a part of the run the numbers start again at 1.
- Runs in AU and mAU in one overlay share one scale, so one of them looks flat.
- Calibration shows the internal standard against the mean of all runs, and Review against the standards alone. Near a limit the two can stand on different sides. Review is the one that decides.

## Reading files

- The reader for Empower text exports follows Waters' description of the format. It has not been checked against an export from a real system yet.
- Native Empower projects and Xcalibur `.raw` files cannot be read. Export AIA (`.cdf`) or text.
- Tables whose columns are parted by a bar without spaces are refused.

## Programs

- Only the Mac app has been used by a person. The Windows and Linux apps are installed, opened and used by a script on real machines.
- The Mac app is not signed with an Apple certificate, so the first start takes a right click and Open.

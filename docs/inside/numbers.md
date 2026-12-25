# Intervals, recovery, chiral pairs and ion balance

`engine/numbers` (package `iso.numbers`).

## Pass marks, written before the code

New abilities, in Blood only. No reply of 1.0 changes: each is its own operation in its own file, reached through `iso.numbers.added.call`. Every recorded reply must stay the same after they are added.

A quantity in any of these operations is a number, or `{"run": id, "compound": name}` to take it from a processed batch (then `method` and `runs` are given as for `process`), or `{"below": limit}` for a result under its reporting limit, or null for one that is missing.

### D1. An interval on every amount (`interval.blood`, operations `interval` and `intervals`)

The rule is NIST's: the ends of the interval are the amounts at which the 95 % prediction band of a new reading passes through the reading. The band is the curve plus and minus t times s times the root of (v(x)/m + g(x)' (X'WX)^-1 g(x)), where s is the residual standard deviation, m the number of readings averaged, v(x) what the weighting says about the scatter at x (1, x or x squared for none, 1/x and 1/x2) and g(x) the terms of the curve at x. A one-point curve is a line through the origin with 1/x2 weights, which is the same sum. The amount itself stays the one `process` reports.

| # | Pass mark | Source |
|---|---|---|
| 1 | Student's t: all 600 values of the table (1 to 100 degrees of freedom, six columns) to its three decimals | NIST/SEMATECH e-Handbook 1.3.6.7.2, https://www.itl.nist.gov/div898/handbook/eda/section3/eda3672.htm |
| 2 | Residual standard deviation and the standard deviation of every coefficient to 9 digits on four certified sets: Norris (line), Pontius (quadratic), NoInt1 and NoInt2 (through the origin) | NIST StRD, https://www.itl.nist.gov/div898/strd/lls/lls.shtml |
| 3 | Load cell: a reading of 1.239722 on the quadratic through the Pontius data is a load of 1705106, the lower end is 1704513, and the half width is 593 to the pound | NIST/SEMATECH e-Handbook 4.6.1.10, https://www.itl.nist.gov/div898/handbook/pmd/section6/pmd61a.htm |
| 4 | Wider and flagged outside the standards: on Norris, the interval at an amount above the highest standard is wider than at the middle, `outside` is true there and false within | the same data |
| 5 | Review case 14 (standards 0.5, 1, 2, 5, 10 with responses 52, 98, 203, 495, 1005, weights 1/x2): s 2.15737 on 3 degrees of freedom, t 3.18245, mean response at 0.75 between 73.234 and 79.206 | `beat/fresh/edges-deepseek/cases/14_calibration_interval`, a reviewer's own sum, not published |
| 6 | No standards to spare (two levels on a line, one standard on a one-point curve): no interval, and a sentence that says why | |
| 7 | `intervals` on a batch gives each amount the interval of `interval` on that curve's points, times the dilution of the run | |

Dry run of mark 3 with exact fractions, before any Blood: 1705105.57, 1704513.37, half width 592.20. NIST prints 593, the difference of its two rounded numbers.

### D2. Matrix spike and duplicate recovery together (`recovery.blood`, operation `recovery`)

Recovery is 100 (found - parent) / added, all on the same basis. With volumes given it is 100 (found (Vs + Vp) - parent Vs) / (stock Vp). The difference between two spikes is 200 |a - b| / (a + b), on the recoveries or on the found amounts, and the reply names which. A duplicate of the parent is compared on the amounts.

| # | Pass mark | Source |
|---|---|---|
| 1 | Fluoride in sea water: 1.22 mg/L before, 1 mg/L added, 2.24 mg/L found, recovery 102.0 % | Thermo Fisher Applications Tip 112, https://static.fishersci.com/cmsassets/downloads/segment/Scientific/pdf/WaterAnalysis/Log112tipMatrixSpikeWhySpikeHowtoDoIt.pdf |
| 2 | Recoveries of 28 % and 32 % differ by 13.3 %; a duplicate of 4.5 and 4.7 mg/L differs by 4 % | Connecticut guidance on data usability, Example 11, https://cslib.contentdm.oclc.org/digital/api/collection/p128501coll2/id/143156/download |
| 3 | Parent 10, found 28 and 30, 20 added to each: 90 % and 100 %, and 6.89655 % between the found amounts | LabDataReview MS/MSD calculator, https://labdatareview.com/tools/ms-msd-calculator/ |
| 4 | Parent 2, found 6 and 7, 5 added: 80 %, 100 %, 22.22 % on the recoveries, 15.38 % on the amounts, and a failed check at a limit of 15 % | review job 2 (`beat/fresh/missing-astra/REPORT.md`, finding 10); formulas from the EPA board memo of 11 May 2000, https://19january2021snapshot.epa.gov/sites/static/files/2017-12/documents/elabqc_1.pdf |
| 5 | Nothing added, a parent under its limit, spikes with different additions compared on the amounts, a parent that is missing: no number, and a sentence for each | finding 10 |

### D4. Minor fraction and excess of a named chiral pair (`chiral.blood`, operation `chiral`)

With r = area of the first over its response factor and s the same for the second: minor = 100 min(r, s) / (r + s), signed = 100 (r - s) / (r + s), excess its size, and the major is named. Only the pair is in the sum.

| # | Pass mark | Source |
|---|---|---|
| 1 | 75 % R and 25 % S: excess 50 %. 95 % and 5 %: excess 90 % | LibreTexts, Enantiomeric Excess, https://chem.libretexts.org/Courses/Stanford_Online_High_School/TEN2C-Carbon/04%3A_Chirality/4.04%3A_Enantiomeric_Excess |
| 2 | R with area 99 and factor 1, S with area 2 and factor 2, another peak of 20: minor 1.0000 %, signed +98.000 %, and -98.000 % with the two swapped. A change to the other peak changes nothing | review job 4 (finding 14) |
| 3 | S absent with a stated bound: r = 100 and s below 0.2 give an excess above 99.600798 % and at most 100 %, a minor fraction below 0.199601 %, and never a plain 100 %. Absent with no bound: no number, and a sentence | finding 14 |

### D5. Ion balance over a cation and an anion run (`balance.blood`, operation `balance`)

Each ion counts as amount times the size of its charge over its molar mass (mg/L), or amount times charge (mmol/L), or as given (meq/L). The balance is 100 (cations - anions) / (cations + anions). The molar mass is that of the form the amount is stated in, and the caller gives it: there is no built-in table to pick the wrong form from.

| # | Pass mark | Source |
|---|---|---|
| 1 | Boyd's second example with his equivalent weights: bicarbonate 248 mg/L is 4.07, sulfate 690 is 14.38, chloride 985 is 27.79, sum 46.24 meq/L; calcium 250 is 12.48, magnesium 22 is 1.81, potassium 14 is 0.36, sodium 820 is 35.65, sum 50.30 meq/L. Balance +4.21 % (our division of his sums) | C. E. Boyd, Global Aquaculture Advocate, April 2002, Table 3, https://www.globalseafood.org/advocate/anion-cation-balance-in-water/ |
| 2 | 1 mmol/L calcium and 2 mmol/L chloride: 0 %. Half the chloride: +33.33 % | review finding 18 |
| 3 | Nitrate stated as nitrogen counts with the mass of nitrogen: 14.007 mg/L as N is 1 meq/L | finding 18 |
| 4 | An ion that is missing, one under its limit, a name given twice, no anions at all: no plain balance, and a sentence for each. Under a limit, the reply gives the range the balance lies in | finding 18 |

Sources opened on 24 December 2026.

## Results

All marks are met. `blood test engine/numbers`: 34 tests, 34 pass (15 from before, 7 for D1, 5 for D2, 3 for D4, 4 for D5).

| Mark | Result |
|---|---|
| D1.1 | 600 of 600 values of the t table to three decimals |
| D1.2 | scatter and standard deviations to 13.4 digits or more on Pontius and 14.0 or more on Norris; NoInt1 and NoInt2 pass at nine digits |
| D1.3 | load 1705105.57, lower end 1704513.37, half width 592.20 to both sides (NIST prints 1705106, 1704513, 593) |
| D1.4 | widths rise from the middle to the edge to beyond the standards; `outside` only beyond; four readings narrow the interval but not below what the curve allows |
| D1.5 | s 2.15737, t 3.18245, mean response from 73.234 to 79.206. Our interval for the amount at 0.75 is 0.6934 to 0.8140 |
| D1.6 | a one-point curve with one standard says "This curve has no standards to spare, so nothing says how far its amounts may be off". Two levels on a line are refused by the fit of 1.0 itself, in its words |
| D1.7 | on a recorded batch with a tenfold dilution: amount 20, interval ten times that of 2 on the curve |
| D2.1 to D2.5 | 102.0 %; 13.3 % and 4 %; 90 %, 100 % and 6.89655 %; 80 %, 100 %, 22.22 % and 15.38 % with a failed check; four sentences for what cannot be worked out |
| D4.1 to D4.3 | 50 % and 90 %; 1.0000 %, +98 and -98 with the other peak at 20 or at 500; above 99.600798 % and never a plain 100 % |
| D5.1 to D5.4 | Boyd's seven parts to his two decimals, sums 46.23 and 50.29 (he adds rounded parts: 46.24 and 50.30), balance +4.21 %; 0 % and +33.33 %; nitrogen as 1 meq/L; four sentences, and a range under a limit |

On D1.5 the review's own interval for the amount was 0.6746 to 0.8253. It gave the new reading a weight of one. Under 1/x2 weights a reading at 0.75 scatters as 0.75 squared, which is what the method declares, so the band here is narrower (70.27 to 82.17 in response against its 68.73 to 83.71). The test holds both numbers.

### How to call them

Through `iso.numbers.added.call(e, op, params, data)`, which `iso.numbers.parts.call` tries last.

| Operation | Takes | Gives |
|---|---|---|
| `interval` | `points` (pairs, or the points `process` shows), `curve`, `weight`, `response` or `amount`, `repeats`, `level`, `scale` | `amount`, `low`, `high`, `outside`, `level`, `t`, `spare`, `scatter`, `note` |
| `intervals` | what `process` takes, and `level` | for each run, each amount with the same fields, or `why` there is none |
| `standard_addition` | `points`, or what `process` takes and `compound`; `level`, `scale` | `amount`, `low`, `high`, `standard_error`, the line and its points; see `docs/inside/curves.md` |
| `recovery` | `parent`, `spikes` (each `found` and `added`, or `volumes` with `sample`, `spike`, `stock`), `duplicate`, `on`, `limits` | each `recovery_percent` or `between` and `why`, `difference` with the name of what it is on, `duplicate`, and counts of checks |
| `chiral` | `first` and `second`, each `name`, `area` or `run`, `factor` | `major`, `minor`, `minor_percent`, `signed_percent`, `excess_percent`, or `minor_below` and `excess_above`, and `why` |
| `balance` | `ions` (each `name`, `amount`, `charge`, `mass` or `unit`), `cations` and `anions` as two runs, `limit` | each ion in meq, both sums, `balance_percent` or `between`, `why`, `within` |

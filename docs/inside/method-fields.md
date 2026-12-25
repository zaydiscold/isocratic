# Calculations saved in a method

Pass marks set on 25 December 2026. Keep every complete fixed reply identical
and all thousand files within 1e-11. Compare method results with the separate
calculations and independent triangle areas and arithmetic within 1e-8.
Reordering rows, repeating calls and inserting another call must not change
which peaks pass. No failed reference may silently supply a number.

## Qualifiers

Each compound may add a qualifiers array of 1 to 32 objects, absent by
default. Use the compound's retention_min and window_min (half width in
minutes, default 0.15), including both ends, after window alignment.

| Field | Type and limits | Meaning and default |
|---|---|---|
| signal | unique nonblank string, at most 128 bytes | Required other channel in this injection |
| ratio | positive number | Expected area divided by main area. Omit to average the unskipped standard ratios |
| absolute | nonnegative number | Half width in ratio units, exactly one tolerance required |
| relative_percent | nonnegative number | Alternative half width in percent of expected ratio |

Numbers must be finite, zero or magnitude 1e-30 to 1e30. Each channel must
keep its units. A missing, ambiguous or gapped peak cannot confirm an amount.
Hand edits belong to the main channel. The same blank and method rules apply
to the other channels. A blank row does not teach or require a ratio.

As with rules and blanks, append process.method_record to the trail with
record before saving, using its in_words for detail. The record carries
the settings, the one-based row, run id, check, evidence and any refusal.
The project seal already covers the complete method. Report and workbook
show the same decisions. The shell owns the actual save and trail append.

## Internal standards and borrowed curves

All three fields are optional on a compound. Names are exact, nonblank
strings of 1 to 128 bytes. Declare each marker as a compound too.

| Field | Type | Meaning and default |
|---|---|---|
| internal | compound name | Divide by this marker's area and multiply by its positive amount in runs[].amounts. Omit for an external curve |
| curve | compound name | Borrow a direct curve with the same marker. Omit for the compound's own curve |
| factor | positive number from 1e-30 to 1e30 | Response relative to the owner at equal amount. Required only with curve. Divide by it before inversion |

No chains, self references or borrowing a marker. Use area, no related
substances, no per-bracket fits and no calibration.internal with these
fields. The existing single calibration.internal still works alone.
A failed marker blocks its dependants. Give marker amounts even for a
constant spike. Use 1 for an arbitrary constant amount. The existing
internal_range_percent can flag an unusual response for each marker.

For the same fit as internal_standards or calibrate_group, use linear,
weight none and bracketing none. These fits need three different amounts.
A shifted line keeps its base and offset in fit.origin, measured at fit.low.
The workbook keeps the calculated amounts. No interval is returned for a
shifted line or for the calibration options below.

## Calibration options

Use calibration with a linear curve, area, no internal standard and
bracketing none. All new fields are optional. Selecting any option here
defaults weight to none. Existing methods keep their old default of 1/x.

| Field in calibration | Type and limits | Meaning and default |
|---|---|---|
| weight | string, adds inverse_variance and inverse_rsd | Use sample variance or relative spread per level as in calibration_options. At least two replicates and positive spread per level. No mixing with 1/x or 1/x2 |
| replicates | injections or means | Fit each injection by default, or one mean per distinct amount |
| basis | area or relative_area | Area by default, or 100 times area over the sum of positive peak areas after edits and rules |
| source | object below | Use a supplied table instead of local standards. Never mix the two |
| source.sequence | name | Required source label beside every amount. No automatic lookup or verification |
| source.unit | name | Required, same as calibration.unit |
| source.signal, source.units | names | Required detector name and units, matching the measured rows exactly |
| source.standards | array of 1 to 10000 objects | Required measurements, at least three distinct amounts per owner |
| standards[].compound | name | Required curve owner |
| standards[].amount, standards[].area | nonnegative numbers | Required amount and measured area in detector units times seconds |
| standards[].total_area | positive number at least area | Required only with relative_area |

Names take 1 to 128 bytes and numbers follow the limits for qualifiers.
The table goes into the sealed method. Degrees of freedom are reported for
both injections and means. Workbook amounts from these fits are values.

## Groups

A compound may have a group object instead of retention_min and window_min.
By default a compound still names a single peak. A group needs at least
one member or window. Use area, no related substances, and no qualifiers
on the group. Use curve and factor as above to borrow another curve.

| Field in group | Type and limits | Meaning and default |
|---|---|---|
| members | array of up to 256 distinct compound names | Single peaks to include. Default empty |
| windows | array of up to 256 objects | Include all apexes in these closed intervals. Default empty |
| windows[].start_min, windows[].end_min | numbers in minutes | Both required, end later than start |

A result lists the zero-based peak indices as text, overlap count and area.
Group members must have no leading or trailing spaces. A group cannot serve
as an internal standard. Each peak counts once per group even at a shared edge. Groups are independent
reports and may overlap. They never add peaks to the chromatogram.

## User checks and columns

method.tests and method.columns each accept an optional array of 1 to 128
objects. At most 256 compounds. Names are distinct across both lists.
Blanks are excluded. Numbers use the same range as qualifiers.

| Field | Type and limits | Meaning and default |
|---|---|---|
| name | name, required | Check or column title |
| min, max | optional numbers, min <= max | Inclusive in the result's units. At least one for tests. Neither for a display-only column |
| tests[].peak | compound name | Required peak or group |
| tests[].metric | required string | area, height, amount, area_percent, retention_min, width_half_min, width_tangent_min, tailing, asymmetry, signal_to_noise, retention_factor, peak_to_valley, plates_half, plates_tangent, resolution_half or resolution_tangent |
| tests[].other | another compound name | Required only for resolution |
| tests[].statistic | required string | value (one), mean, maximum, rsd (at least two, percent), difference (second minus first) |
| tests[].runs | 1 to 256 unique sample names | In evaluation order. Omit for value on each nonblank row. A name must pick one row |
| columns[].formula | required text, 1 to 512 bytes | formula_column grammar, nesting at most 24. Use peak.X.area, peak.X.amount or any single-peak metric. Run inputs are run.dilution (default 1), run.amount and run.weight (prep weight) |
| columns[].unit | optional name | Display unit of calculated value. No unit conversion or dimensional analysis |

A named sequence test is recorded once on its first selected row and
blocks the sequence if failed or unmeasurable. A per-row check belongs
to that row. Unavailable tangent widths stay unavailable. No integration
width stands in for a tangent. An unmeasurable check is listed as untested.

## Reference spectrum

Optional compound.reference_spectrum is the object from reference_spectrum.
It requires a single compound, with no group.

| Field | Type and limits | Meaning and default |
|---|---|---|
| name | name | Required, same as the compound |
| nm | array of 3 to 1024 increasing positive numbers below 1e30 | Required wavelengths in nanometres |
| values | array same length as nm | Required nonnegative intensities below 1e30, norm above 1e-25 |
| noise | number, 0 inclusive to 0.05 exclusive | Required relative spectral noise |
| from_nm, to_nm | numbers | Optional first and last wavelengths, must agree with nm |
| apex_min | number | Optional reference apex in minutes, kept as provenance |

Compare at the assigned apex between its measured feet, with the same
blank and four wing scans per end. Use the spectrum_match decision and
record its distance, cosine and noise allowance. A distance still above
0.10 after subtracting the allowance means a different spectrum. Hold an
unclear match too. No scans means no spectral check, recorded explicitly.

## Checking a saved method

From this tree, use Blood 0.0.22 and a Python environment with no packages.

```sh
mkdir -p bin target
blood test engine/all/method_tests.blood engine/calibration/tests.blood
blood build ask.main -o bin/ask
python3 -m venv --without-pip target/env
target/env/bin/python -I tools/prove_method.py
```

The script makes triangular peaks and a 21-band pair. It calls the built
program as a separate process. It computes the ratios, areas, weighted
normal equations, R squared and spectral dot products independently.
It also replays the saved settings, reads the HTML and worksheet XML and
checks a changed method and a changed trail against the original seal.

A sloping baseline gave 750.38056 for a triangle expected to measure 750.
The regression check therefore uses flat baselines. The qualifier check
keeps the slopes and blank subtraction. Both spectral examples use the
same strongest band so that the main detector stays the same. The default
R squared limit can withhold an amount in the uneven replicates example.
For the arithmetic comparison only, min_r2 is null. A separate test
holds R squared at 1 for three collinear means even when their first mean
differs from the first injection.

On 25 December 2026, blood check passed and blood test passed 570 tests
(569 executed, one cached). The recorded answers of 1.0 matched all 15,726 complete
calls in 9,134 files. One recorded call ended early. Of a separate set,
58 of 1,000 files differed from 1.0 in the last digits, by at most 8.3e-12.
All 42 files measured separately matched their batch answers exactly.

All eight groups in tools/prove_method.py passed, including six combinations
of weighting and replication with both local and supplied standards. The
two markers gave amounts 2 and 3 and the borrower gave 1. The group gave
area 180 with two overlaps. Eighteen malformed settings were refused by
name. These checks use synthetic inputs for the new settings. They do not
establish the origin of a supplied table or validate a laboratory method.

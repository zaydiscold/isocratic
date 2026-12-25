# Moving an analysis into Isocratic

Operations take the usual params object. File operations take bytes separately. Null means the reader has no established value. A missing result is never calculated and labelled as the vendor's.

## Chromeleon

`{"op":"read_cmbx","file":"milks_sugars.cmbx"}` returns `sequence`, `methods`, `peaks` and `notes`. Row 8 of the answer is

```json
{"order":8,"name":"200uL of each std sugar standard mix  L1","type":"Unknown","level":null,"signals":3,"vial":"GA8","volume_ul":10.0,"method":"2024-07-09Quantitative_tina","fields_9_10_11":[1.0,1.0,1.0],"dilution":null,"weight":null}
```

97 injections in header order, including one without a signal. The .cmd records are in a different order. Header URL numbers match field 8 of record 18. The identifiers in 18.5 and 19.25 must agree. Injection data are at 19.19, type at 3.3, vial at 5 and volume at 6. Link 40 with selector 0 names the processing method. 96 rows point to 2024-07-09Quantitative_tina, one has no such link. No component table was identified for that method. Never infer a calibration level from text such as L1. All three unlabelled numbers are 1 throughout, so the printout cannot distinguish their assignments.

The separate Quantitative method has six components at 19.43.2. Component field 12 is the name. Under 5.2, 6 is the unit, 9 the time and 14 the window, with modes at 10 and 15. These last two numeric assignments are interpretations from the absolute modes and values. No report establishes whether the window means a full width or a tolerance on either side. Curve, response, weighting and origin are in 5.12, 5.8, 5.15 and 5.16. Level IDs in 22 join to method field 41. The first compound is 6'-galactosyllactose at 36.6, window 0.1, linear by height, levels 1 and 2 at 5 and 10 ppm. The other five have empty units.

The header lists signals, audit trails, methods, a layout and a report definition. No stored peak results identified in either copy (`"peaks":null`). This does not establish what happens on reopening. Opaque payloads and other versions are unresolved. Single sequence only, at most 128 MiB input, 16 MiB expanded header plus command, 5000 injections and 4096 components. The trimmed fixture lacks the command data. An unsupported command leaves the header rows with an explicit warning.

Sources checked 2026-12-25, Tina Kayeye, [milk study](https://doi.org/10.25949/28560326.v1), [archive](https://ndownloader.figshare.com/files/52882523), [independent text export](https://ndownloader.figshare.com/files/52882460), CC BY 4.0. The export verifies the eighth row. The standalone reader checks all rows and reads the decimal copies of the twelve binary amounts. These checks establish agreement with the bytes, not full vendor semantics.

## Other vendors

`{"op":"read_vendor","params":{"format":"lcd"},"file":"multichannel_chrom.lcd"}` gives `sequence`, `compounds`, `tables` and `notes`. Each table has a signal and peaks. The fourth detector B peak includes `{"name":"Glucose","time":11.39505,"area":904582.8121453524,"height":49624.40061267524,"flags":50,"id":1}`. LCD and ChemStation coordinates are in minutes. Unlabelled response units are unknown.

Files checked 2026-12-25. None are redistributed.

* `lcd` reads current LSS Data Processing VER1 tables in LC detector 1 channels 1 and 2, detector 2 channel 1, PDA channels 0 and 1. Count at byte 4, rows from byte 20 at strides 792 and 1056. Flags, apex, area, height, start and end at offsets 0, 4, 8, 24, 56 and 60. Integer milliseconds. Detector 2 compound ID at 184 joins to the CT table. 16 peaks match all five printed quantities and names to the precision of [Andrew Tolonen's export](https://raw.githubusercontent.com/ethanbass/chromConverterExtraTests/main/inst/multichannel_chrom.txt) from [the LC file](https://raw.githubusercontent.com/ethanbass/chromConverterExtraTests/main/inst/multichannel_chrom.lcd), MIT. Five compounds and all 64 amount slots each, including unused slots. @FtoX@1 is interpreted as literal one as in dilution, longer values as single precision hex. No active level count, curve semantics, baseline flag mapping or mass result. Sample fields and labels support ASCII. 112 more peaks from [Alexander Wilson's file](https://massive.ucsd.edu/ProteoSAFe/dataset.jsp?accession=MSV000095616), CC0, checked against bytes only.
* `chemstation` reads the seven column [REPORT01.CSV](https://github.com/HaasCP/mocca_tutorial/tree/main/notebooks/tutorial_data/2022-01-26_19-48-52_ba_1.D), MIT. 20 peaks with type codes, no start, end or name. The same format option accepts the checked UTF-16 Result.xml layouts. [Single detector](https://raw.githubusercontent.com/ethanbass/chromConverterExtraTests/main/inst/chemstation_181.D/Result.xml) and [three detectors](https://raw.githubusercontent.com/ethanbass/chromConverterExtraTests/main/inst/chemstation_three_channels.D/Result.xml), IFPEN GC2ASM, CeCILL 2.1. 131 integrations, 24 compounds with explicit window bounds and levels. Only exact matches on signal, time, area and height supply result names and codes. 22 result height units conflict with the chromatogram. The comparison withholds those height differences. Negative injection volume codes are unresolved. No entity expansion, mixed markup, alternate namespaces or multiple signal definitions per compound.
* `asm` reads injection metadata in first measurement order and 57 processed peaks with original source objects and units in [Empower, OpenLab and UNICORN](https://github.com/ethanbass/chromConverterExtraTests/tree/main/inst), Benchling allotropy, MIT. Keeps mL separate from seconds. Measurements with the same injection identifier within one document must agree on the sample fields returned. No calibration method. Only recognized peak lists are read. See source for vendor-specific fields.
* `arw` reads the two quoted CR-separated header records of [Waters results1985 and results2002](https://github.com/PlethoraChutney/Appia/tree/main/test-files), MIT. No peak tables found there or in the [MassLynx trace pair](https://github.com/Bayer-Group/MOCCA/tree/7e036e949644feb56a81ae86ab5c8625d65960a9/tests/test_data/masslynx_test.Raw), MIT. No openly licensed Clarity text result example located. The [reference pairs](https://github.com/evanyeyeye/rainbow/tree/main/tests/inputs/clarity) are binary PRM and AIA, listed as LGPL-3.0 repository references. The existing AIA reader already attaches the main peak values. No new Clarity text results claimed.

## Vendor beside ours

`{"op":"vendor_beside","params":{"run":1,"signal":0}}` processes that open signal with its attached vendor peaks. Alternatively pass `peaks` from one read_vendor table, as in the independent check. Choose the corresponding run and channel explicitly. A run with several signals requires a selection. LCD and ChemStation peak rows now carry minute labels. REPORT01 times are interpreted as minutes. Optional `integration` uses the ordinary engine settings. The legacy report reader can replace missing XML heights with zero. Once attached, those cannot be distinguished from measured zero.

The answer contains `axis`, `units` and `rows`. Each row includes `theirs`, `ours`, `difference` (ours minus theirs) and `evidence`. For a 30 mAU triangle at 1.5 min with vendor time 90 s, height 0.03 AU and area 15 mAU.min the differences are approximately `{"time":0,"height":0,"area":0}`. The row names the unit conversions. An incompatible response unit gives a null difference. Unknown units give labelled raw differences. Unlabelled coordinates use the selected axis. No time to volume conversion.

Only mutual unique nearest apices pair, within our peak span or within the requested absolute `tolerance` in axis units. Ties and unmatched peaks stay visible on both sides. The tie check and positive tolerance boundary allow four machine epsilons at the scale of the coordinate or distance. Zero tolerance requires equality. Different spans and multiple apices inside a span are observations. A span alone cannot establish which integration is correct or why a peak was cut. The [ChemStation pair](https://github.com/HaasCP/mocca_tutorial/tree/main/notebooks/tutorial_data/2022-01-26_19-48-52_ba_1.D) gave 9 pairs, 11 vendor-only and one Isocratic-only row on 2026-12-25. All differences checked independently.

## Propose, review, confirm

```json
{"op":"propose_import","params":{"source":{"sequence":[{"name":"A","type":"Standard","level":"L2"}],"compounds":[{"name":"glucose","time":1.5,"window":0.2,"unit":"ppm","levels":[{"level":"L2","amount":10}]}]},"calibration":{"unit":"ppm","curve":"one_point"},"links":[{"run":1}]}}
```

With a single-signal run 1 open, the answer includes `proposal.method.compounds` with `{"name":"glucose","retention_min":1.5,"window_min":0.2}`, a proposed standard run with `"amounts":{"glucose":10.0}`, engine defaults, file digests, source digest, `unmapped` and `confirm_with`. The test confirms and processes this batch. Repeat the request with `confirm` equal to that exact string to obtain `batch` for process. A change in the review invalidates confirmation. This operation never edits an open run.

Use the reader reply as source. Select a Chromeleon method by exact `method` name. A differently linked injection is refused. For an unspecified or ambiguous window, supply `windows` keyed by compound name with the verified tolerance in minutes. Distinct compound units must be separated. Standards and checks require an explicit calibration curve for the batch. Review all other defaults, including weighting and whether retention windows may move. A level must provide every amount for standards and checks. A link can specify `signal`, `role` and `level`. Use text for roles and levels. A run and signal pair can be assigned only once. Window overrides must match compound names exactly and give positive numbers in minutes. Choose links in source order, one per row. Null intentionally omits a row and leaves a note. No automatic file matching. A missing link list previews omissions. A table without a sequence can propose a method alone. A null confirmation key means required decisions are missing.

Only the mapped fields are transferred. Review original results, unknown codes and method settings in the source. A confirmed proposal is a candidate for processing, not a statement of equivalence to the original method.

## Compound CSV

`{"op":"read_compounds","file":"levels.csv"}` on this UTF-8 file

```csv
unit;time;name;amount;window;level
ppm;1,75;"A; B";0,5;0,25;1
```

answers `{"compounds":[{"name":"A; B","time":1.75,"window":0.25,"unit":"ppm","levels":[{"level":"1","amount":0.5}]}]}`. Times and tolerances are minutes. One row per level, together by compound. Leave both level and amount empty when there are none. Use a comma or semicolon delimiter. Quote a decimal comma in comma-separated input. Headings can move. BOM, CR, LF, CRLF, doubled quotes and quoted newlines are accepted. Errors name logical record and field from one, header included.

`{"op":"write_compounds","params":{"compounds":[{"name":"A; B","time":1.75,"window":0.25,"unit":"ppm","levels":[{"level":"1","amount":0.5}]}]}}` answers with `csv` containing

```csv
name,time,window,level,amount,unit,protected
"A; B",1.75,0.25,"1",0.5,"ppm",1
```

The seventh column marks the reversible apostrophe prefix on formula-like text and literal leading apostrophes. Leading tabs and line breaks are marked too. Resolve vendor window conventions and convert to absolute minutes before writing. A nonzero decimal that rounds to zero is refused. Without that column, every apostrophe is literal. This exchanges the six columns above only. Keep the original method separately for curve and vendor-specific options. Limit 8 MiB, 2048 compounds, 256 levels each, 20000 data rows and 4096 bytes per protected field.

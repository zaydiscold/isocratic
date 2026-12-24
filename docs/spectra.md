# Spectra

A diode array detector takes a whole spectrum several times a second. Isocratic reads those spectra, shows the run as a map of time and wavelength, measures at any wavelength in it, and says whether each peak keeps one spectrum from front to tail.

## What it does

- **The map.** Time runs to the right, wavelength upwards. The colour says which wavelength, and how dark it is says how much light was taken up. The trace at one wavelength stands above it and the spectrum at one moment beside it. Point at the map and both follow.
- **Any wavelength.** Drag the line, type a number or use the arrow keys. *Measure at* turns that trace into an ordinary signal in every run that has spectra. It is integrated, calibrated and reported like any other, can be undone, is written into the audit trail, and is saved with the project.
- **Evenness.** Each peak gets one of four words, with the reason: Even, Uneven, Mixed, or Too small to say.
- **Figures** as PNG and SVG, and the same answers from `isocratic spectra` and the agent tool `read_spectra`. On the command line, `--at <min>` prints the spectrum at one time with the background taken away, `--nm <nm>` measures the peaks at that wavelength, `--width <nm>` sets how many nm around it to average (4 if left out), `--blank <file>` takes away a solvent run first, and `--from`, `--to` and `--injection` limit the run. In a project file, `bands: [{ nm, width }]` on a run adds traces out of its spectra as extra signals (up to 20, default width 4 nm).

Keys on the map: arrows move the crosshair (with Shift, further), Enter selects the peak under it, Z zooms to the selected peak, F or Escape shows the whole run.

## Files

| File | Notes |
|---|---|
| Agilent ChemStation `.uv`, layouts 31 and 131 | Alone, or as part of a `.D` folder. Then the traces beside it stay the ones that are measured |
| Agilent OpenLab `.dx` | The spectra inside. Their numbers need two scale factors, one in the file and one in the archive. Without the second the file is refused, not guessed at |
| Shimadzu LabSolutions `.lcd` | The spectra inside. Its diodes stand 1.2 to 1.3 nm apart, never quite evenly, and each keeps its own wavelength |
| Waters MassLynx `.raw` folder | The first diode array of the run |
| DataApex Clarity `.prm` | The spectra inside, beside the traces |
| Text with a column per wavelength | At least 20 evenly spaced wavelengths as column names, as ChemStation exports `DAD1.CSV` |

A ChemStation run that was stopped or is still going opens as far as it got, and a note says so. A file whose wavelengths change during the run is refused.

A file with nothing but spectra gets a trace at 254 nm, 4 nm wide, or at its strongest wavelength when 254 nm was not recorded. A note says so. Spectra in `.uv` and `.dx` keep the time each was really taken at, even when the detector changed its pace. Text with uneven times is drawn onto an even grid first, like any other text, so its number of spectra can differ from the file's.

## How it is worked out (`spectra.rs`)

**Map.** A cell keeps the highest point that falls into it, so no peak can vanish however small the picture. Each wavelength is measured from its own middle level over the run, so that solvent does not colour everything. Amounts are spread so that small ones stay visible: the scale beside the map shows how.

**One spectrum.** Within a peak the background is taken away: for each wavelength, a straight line from the start of the peak to its end. Elsewhere the spectrum is shown as recorded. Peaks that touch above 5% of the smaller one's height share one line, from before the first to after the last.

**One wavelength.** The mean of all wavelengths within half the chosen width on either side. It is taken from the spectra as recorded, without a blank. It will not match the instrument's own trace exactly, because detectors filter the two differently.

**Evenness.**

1. Take the background away as above. If there is a blank run with the same wavelengths, take that away first.
2. Use the wavelengths from 230 to 450 nm, and further up when something strong absorbs there.
3. Use every spectrum at least a tenth as strong as the one at the top.
4. Work out how much of each cannot be written as a multiple of the spectrum at the top. Add those up and divide by the total. That is the mismatch.
5. Measure the noise in quiet stretches as wide as a peak, treated the same way, and work out the mismatch it would give by itself.

Up to twice the noise is Even. Up to four times is Uneven. Above that is Mixed. Where noise alone would give more than 15%, where there are fewer than five spectra, or where the run has no quiet stretch, it is Too small to say.

Peaks come from the trace being measured. Peaks that show only at other wavelengths are judged as well, and marked as such.

**Angles.** For programs, each peak also carries the angle between its front or tail and its top: the arc cosine of their dot product over the product of their lengths. Same shape is 0 degrees. The spectra (3, 4) and (4, 3) are 16.2602 degrees apart, as they should be.

## How it was tested

| What | Result |
|---|---|
| ChemStation `DAD1.UV`, open data | 2,494 spectra of 241 wavelengths. Highest 539.466 mAU at 2.28417 min and 247 nm. All 601,054 numbers agree with ChemStation's own export of them, to the last digit it prints (0.1 mAU) |
| OpenLab `MeOH1.dx`, open data | 4,050 spectra of 156 wavelengths. Highest 662.3845 mAU |
| LabSolutions `Anthocyanin.lcd` | 4,689 spectra of 328 wavelengths. All 1,537,992 numbers and every wavelength are the ones in LabSolutions' own export |
| LabSolutions `shimadzu_tlm_sim.lcd`, open data | 1,876 spectra of 488 wavelengths. Highest 978.777 mAU at 8.533 min and 200.27 nm |
| Clarity `.prm`, one run | The spectra follow the two traces Clarity recorded at 220 and 254 nm in the same file. Correlation 0.9995 and 0.9994 |
| LabSolutions `.lcd` from an older version and from a Greek computer | 424 and 7,502 spectra. The highest value of each is the one LabSolutions stores in the same file |
| MassLynx, a peptide mix | 24,001 spectra of 190 wavelengths. Averaged over 4.8 nm around 220, 254 and 280 nm they give the three traces MassLynx recorded beside them: the tallest peak is 0.11%, 0.12% and 0.001% off |
| One reaction mixture in gradients of 2.5, 1.0 and 0.5 minutes, from [MOCCA](https://github.com/Bayer-Group/MOCCA) (MIT licence) | For the peaks found in the spectra: 10 Even. Then 6 Even and 4 Mixed. Then 4 Even, 2 Uneven and 4 Mixed. The words get worse as the peaks are pushed together, as they should |
| The same, by `scripts/evenness.py`, which shares no code | The same words for all 30 peaks |
| A simulated file with one clean peak, one with 15% of another substance and one with 4% | Even, Mixed, Uneven. Mismatches within 0.0002 percent of the script's |
| The demo | Of 14 runs, one peak is called Mixed: the catechin in the green tea, where a second substance was hidden that hardly absorbs at the wavelength being measured |
| Damaged files | Cut anywhere, with impossible counts, sizes, times, scales and wavelengths: refused in words |

The first two files are too large to keep here. To repeat these checks, get the data and run:

```sh
python3 scripts/evenness.py published FOLDER
ISOCRATIC_OPEN_DATA=FOLDER cargo test --release --test spectra -- --ignored of_the_open_data published
ISOCRATIC_OPEN_UV=FOLDER cargo test --release --test spectra -- --ignored export
```

**What you will see is not quite that table.** The page, the terminal and the agent tool judge the peaks you measured, and those start and end elsewhere than the ones found in the spectra. On the same three runs, measured at 254 nm:

| Gradient | Blank taken away | No blank |
|---|---|---|
| 2.5 minutes | 9 Even, 1 Uneven | 7 Even, 4 Uneven |
| 1.0 minute | 6 Even, 4 Mixed | 5 Even, 2 Uneven, 4 Mixed |
| 0.5 minutes | 4 Even, 1 Uneven, 2 Mixed | 2 Even, 3 Uneven, 4 Mixed |

The one Uneven peak in the slowest gradient is a very tall one. It differs by 0.2%, which is 2.1 times the noise, and the limit is 2. In the fastest gradient three substances make one peak at 254 nm. It is called Mixed once instead of three times.

**The blank matters.** Without it, the solvent that changes during a gradient makes some single substances look Uneven, and gives words to small peaks that are otherwise Too small to say. So the page takes away a run marked as a blank by itself and shows which. All three warn when there is none.

The limits of two and four times the noise were chosen on this one mixture. They have not been tried on a wide range of instruments.

## What it cannot do

- It cannot see a second substance with the same spectrum, or one that comes out exactly together with the first. Even is good evidence. It is not proof that a peak is one substance.
- It cannot say what a substance is. There is no library to search.
- On a very tall peak the noise is so small beside it that faults of the detector itself can show up as Uneven. The reason says so when the mismatch is under 1%. Above about 1,500 mAU many detectors bend the spectrum, and that is said too.
- It does not take merged peaks apart by their spectra.
- Version 31 files are read by the layout known for them, but no independent export was at hand to check their numbers against.
- The choice of blank and the four words are not part of the saved project.

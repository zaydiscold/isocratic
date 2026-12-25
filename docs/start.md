# Which page do I need?

Isocratic has one tab for looking at runs, one for each kind of calculation, and one for checks. This page gives a short path for each kind of work. The tabs are listed along the top of an open project.

## Drug assay and impurities

1. Open the run files in the app: choose **Open files** or **Open folder**. On the command line, check them first with `isocratic read run.cdf` and measure them with `isocratic peaks run.cdf`.
2. On the **Sequence** tab, set each run's role: Standard, Check, Blank or Sample. Type the stated amount, or choose **Weights and volumes** and enter weight, purity, flask volume, dilutions, unit weight and label claim. Use **Amount per compound** when a standard holds different amounts of each compound.
3. On the **Review** tab, click the main peak and choose **Name this peak**. Check the baseline, the warnings and the peak table. On the **Method** tab, set the limits for standards and checks, the impurity threshold, limits and main compound, and the content uniformity compound. The **Results** tab shows Impurities and Uniformity once those are set.
4. On the **Results** tab, read the Amounts and Impurities parts. On the **Checks** tab, read System suitability. From the terminal, `isocratic demo` shows the same kind of answer, and `isocratic process project.json` runs a sequence you wrote. Add `--json` for a program.
5. Export from **Results**, or run `isocratic export project.json results.xlsx` (or `.csv`). For a printable report, click **Report** at the top of the app.

## Peptides and oligos

1. Open the reference run and the stressed or later run in the app, or run `isocratic diff fresh.cdf stressed.cdf`. On the start screen, **Compare two runs** opens example pairs for a peptide, an antibody, seized methamphetamine, ecstasy tablets, an oligonucleotide and a nicotine liquid.
2. Open the **Compare** tab. Orange marks new or larger peaks, blue marks gone or smaller peaks. Check the "Not sure" rows, and untick **Take out injection size** if a weaker injection should not be divided out.
3. If the files carry diode array spectra, open the **Spectra** tab. Check whether each impurity peak is Even, Uneven or Mixed, and drag the wavelength line or choose **Measure at** to measure another wavelength.
4. For three or more runs, open the **Together** tab to see which runs differ from the rest, or run `isocratic together data/`. Use **Reference runs** to choose what is usual.
5. Export a figure from **Figure** beside the chart, or click **Report** for a printable report.

## Proteins in mL

1. Copy the UNICORN result `.zip` (not unpacked) and open it in the app, or run `isocratic read result.zip` and `isocratic peaks result.zip`.
2. The **Review** tab keeps the axis in millilitres and areas in signal times mL. Fraction marks from the file stand as ticks between each peak's start and end.
3. Check broad peaks and warnings. If many tiny peaks get in the way, set **Smallest height** on the **Method** tab, or pass `--min-height` to `isocratic peaks`. For a number of runs, use **Together** or `isocratic together data/`.
4. Save the sequence with **Save** or `isocratic save project.json run.isocratic`, then export from **Results** or with `isocratic export run.isocratic results.xlsx`.
5. Do not mix mL runs and minute runs in one method. A run on the other axis gets automatic settings and a failed check that says why.

## GC and forensics

1. Open the GC file: an Agilent ChemStation or MassHunter `.D` folder or `.ch`, a LabSolutions `.gcd`, an AIA/ANDI `.cdf` from any vendor, or an OpenChrom text export. On the command line, use `isocratic read run.cdf` and `isocratic peaks run.cdf`.
2. For two samples, open the **Compare** tab, or run `isocratic diff --demo "Seized methamphetamine, two bags"` first to see the shape of the answer, then `isocratic diff caseA.cdf caseB.cdf`.
3. For an impurity profile, name the main peak, open the **Results** tab and use the Impurities part. Set the main compound, reporting threshold and limits on the **Method** tab.
4. For a batch of runs, open the **Together** tab, or run `isocratic together data/ --reference standard`.
5. Remember the limits: no difference found does not prove two samples are the same. See [two.md](two.md) and [together.md](together.md).

## Ion chromatography, food and water

1. Open the run files. Chromeleon `.cmbx`, AIA/ANDI `.cdf` and text exports open. Check the signal list and any notes with `isocratic read run.cmbx`.
2. If the detector reads below the baseline (refractive index or indirect UV), turn on **Count dips** on the **Method** tab, or run `isocratic peaks run.cdf --dips`.
3. For text files that do not say whether times are minutes or seconds, settle it with `isocratic peaks run.cdf --time-unit seconds`, or set `time_unit` on the run in a project file.
4. Set standards, checks and samples on the **Sequence** tab, then read **Results** and **Checks**. `isocratic demo` is an example coffee and tea sequence you can run as it stands.
5. Compare many samples on the **Together** tab, or run `isocratic together data/ --from 1.5` to skip the solvent front.

## Teaching

1. Open [the web version](https://isocratic.zayd.wtf/) and choose **Try the demo**, or run `isocratic demo`. The demo is an example sequence of 14 coffee and tea runs with one failed check on purpose.
2. On the **Review** tab, switch **One**, **Overlay** and **Stacked**, drag a baseline, or use **Draw baseline** and **Split**. On the **Method** tab, compare **Merged peaks** set to Automatic, Drop line and Curve fit.
3. Click a peak and read **How steady the peak is** and choose **Show the sums**. The word and the sums show what would move a number. See [steady.md](steady.md).
4. Open the **Spectra** tab. The green tea's catechin peak is called Mixed because a second example substance is hidden under it.
5. Choose **Plan a gradient** on the start screen, or run `isocratic plan demo`, to see how another gradient would part an example mixture. See [plan.md](plan.md).

## People who script or let a program drive it

1. In a shell, use `isocratic folder data/` to list runs, `isocratic peaks data/ --csv > peaks.csv` for one table of peaks, and `isocratic peaks data/ --json` for one JSON object per run. `isocratic help scripts` gives the columns, exit codes and rules.
2. Read the exit codes: 0 is fine, 1 is a run that could not be done, 2 is wrong usage, and 3 is `process` with failed checks. Errors go to standard error.
3. Run `isocratic mcp` as a Model Context Protocol server, or register it with an agent as shown in [agents.md](agents.md). The 28 tools include `read_folder`, `read_run`, `find_peaks`, `process_sequence`, `try_changes`, `explain_result`, `save_project` and `plan_gradient`.
4. In the Mac app, let an agent look at the open window with **Let agents in**. It can suggest changes with `app_propose`; only a person can accept them.
5. To keep a sequence for the app, use `isocratic save demo new.isocratic`. An agent can do the same with `save_project`, and a person opens the file in the app to check and correct every baseline.

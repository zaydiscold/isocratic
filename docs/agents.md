# Command line and agents

Agents can drive Isocratic end to end. From raw files to a finished table they read the folder, find the peaks, build the calibration, work out the amounts, check them, look at pictures of the baselines, and save a project for you to open and correct.

Try telling yours: *"Work through the runs in this folder with isocratic. Tell me how much caffeine is in each sample and which numbers I should not trust."*

`isocratic mcp` is a [Model Context Protocol](https://modelcontextprotocol.io) server over standard input and output. It runs the same engine as the app. It changes no source file, replaces no file and makes no network connections.

An agent that has only a shell needs no server and no page of this documentation. The program describes itself:

```sh
isocratic schema                         # every command, option, exit code and tool name, as JSON
isocratic schema tool:process_sequence   # one tool, with every field it takes
isocratic call run_demo                  # any tool from a shell, answered as JSON
isocratic help skill                     # the instruction file below
```

## Set up

```sh
cargo install --git https://github.com/zaydiscold/isocratic isocratic
claude mcp add isocratic -- isocratic mcp        # Claude Code
```

This builds the newest version, the one this page describes. The ready-made downloads of 1.0.0 have the server and the main commands. `schema`, `call`, `try`, `report`, `help skill` and `--summary` come with the next download.

**Codex**, in `~/.codex/config.toml`

```toml
[mcp_servers.isocratic]
command = "isocratic"
args = ["mcp"]
```

**Claude Desktop, Cursor and most others**

```json
{ "mcpServers": { "isocratic": { "command": "isocratic", "args": ["mcp"] } } }
```

## The instruction file

[docs/skill/SKILL.md](skill/SKILL.md) is one page of plain instructions for an agent: how to find out what there is, which command and which tool does each job, how to read an answer, and what only a person may do. The program carries the same page, so the two cannot drift apart:

```sh
isocratic help skill > SKILL.md
```

Put it where your agent keeps its instructions, for Claude Code in `.claude/skills/isocratic/SKILL.md`. Nothing installs itself: the program writes this page nowhere unless you tell it to. Its example is run by the tests, line by line.

## Tools

| Tool | What it is for |
|---|---|
| `read_folder` | The runs in a folder, with a proposed role for each and the reason |
| `read_run` | What one file holds |
| `find_peaks` | The peaks of one run, measured |
| `read_trace` | The trace itself, thinned without losing a peak |
| `read_spectra` | Diode array spectra: whether each peak keeps one spectrum, the spectrum at a time, the peaks at a wavelength. See [spectra.md](spectra.md) |
| `process_sequence` | A whole sequence: peaks, calibration, amounts, repeats, checks |
| `try_changes` | Hand edits or other settings, answered with only what differs, before and after. Saves nothing |
| `look` | A picture of a run or a peak with its baselines, as PNG, or SVG to a file |
| `export_table` | Amounts, peaks, checks or calibration, as rows in the answer or to a new CSV |
| `export_report` | One HTML page to print: checks, amounts, calibration, peaks, method and chromatograms. It loads nothing from the network |
| `export_file` | One run or a sequence for other programs: `.xlsx` with formulas, `.csv`, or AIA `.cdf` ([more](export.md)) |
| `save_project` | One sealed file for a person to open, check and correct in the app |
| `explain_result` | One result taken apart: every step from the trace to the amount, how steady it is, what other choices would give, and whether a standard seems wrongly labelled |
| `compare_with_instrument` | Our peaks beside the instrument software's |
| `compare_two_runs` | One run against a reference, peak by peak: new, gone, larger, smaller. See [two.md](two.md) |
| `compare_runs` | Many runs side by side: which agree, and what stands out in the others |
| `read_project` | The method, the run settings or the audit trail of a project, without the files inside it |
| `verify_project` | Was the project or a source file changed outside Isocratic? |
| `run_demo` | The built-in sequence, to learn the shape of an answer |
| `app_status`, `app_show`, `app_look`, `app_propose`, `app_proposal` | The window the person has open, below |

Runs, peaks and hand edits count from 1. `project_file` takes a saved project, a project you wrote as JSON, or `"demo"`. A misspelt field or compound, a wrong type or a number written as text is refused with a sentence that says what is allowed.

## Twelve jobs, by command and by tool

Every line was run as it stands, on the command line and through the server.

| Job | Command | Tool |
|---|---|---|
| Find out what the program can do | `isocratic schema`, `isocratic help skill` | `tools/list` |
| Open a vendor file, a folder, an mzML | `isocratic read run.dx --json`, `isocratic folder data/ --json`, `isocratic read run.mzML --json` | `read_run`, `read_folder` |
| See the peaks as short JSON | `isocratic peaks run.mzML --summary` | `find_peaks` |
| Look at a trace | `isocratic trace run.cdf --from 8 --to 9 --points 40 --json` | `read_trace` |
| Check a doubtful peak | `isocratic look run.cdf --peak 3 peak.png --json`, `isocratic explain project.json --run 9 --compound Caffeine --summary` | `look`, `explain_result` |
| Change integration, with before and after | `isocratic try project.json changes.json` | `try_changes` |
| Calibrate | `isocratic process project.json --summary`, `isocratic table project.json calibration --json` | `process_sequence`, `export_table` |
| Judge a sequence | `isocratic process project.json --summary`, exit code 3 when a check failed | `process_sequence` |
| Compare two runs | `isocratic diff reference.cdf run.cdf --summary` | `compare_two_runs` |
| Write a report | `isocratic report project.json report.html` | `export_report` |
| Save a project | `isocratic save project.json review.isocratic --changes changes.json` | `save_project` |
| Prove nothing was changed | `isocratic verify review.isocratic --json` | `verify_project`, `read_project` |

`changes.json` is a list of changes as in [Try it, look at it](#try-it-look-at-it). `try` saves nothing. `save` with the same list writes a new file, and the project you started from stays as it was.

## Which files a tool may open

One rule holds for every tool.

- **A path you give in the call is followed wherever it leads**, links included: `file`, `folder`, `files`, `reference`, `run`, `blank`, `project_file`, `save_as`, and the runs of a `project` or a plan that you wrote into the call. It is your own word, as when a person names a file.
- **A name read from inside a project file grants nothing.** It is opened only inside the folder of that project file. Every link is followed first and judged by where it leads: the file itself, a folder on the way to it, and each file inside a run folder such as `run.D`. Anything else is refused with `this project names a file outside its own folder`, before a byte of it is read.
- `"allow_outside": true` in the same call lifts this for that call. Pass it when you or the person trust the project, as for a project that keeps its runs in a folder beside it.

So `process_sequence` with a `project_file` that names `../secret.csv` is refused, and `read_run` with `../secret.csv` opens it, because there you named it. `verify_project` and every other tool that takes `project_file` follow the same rule. `read_project` opens no run at all.

The commands that a person types, such as `isocratic process project.json`, follow a project anywhere: the person named it. `isocratic call` is the tools themselves and keeps the rule.

What the rule does not do. It is no sandbox: whoever may call `read_run` may read any chromatogram the user can. A folder you name is read with the links inside it. And a link that is swapped in the instant between the check and the reading could slip through, which takes somebody already able to write in that folder.

## A sequence, start to end

Each block is the arguments of one call.

1. `read_folder` with `{ "folder": "/data/coffee" }`. The roles and amounts come from file names. They are guesses, so check them.
2. `find_peaks` with `{ "file": "/data/coffee/std-10.cdf" }`, for the retention times.
3. `process_sequence`. The short way is a folder and a method. Without `runs` it takes every run in the folder, with the roles and amounts of step 1, and `runs_from_names` in the answer says what it guessed. An amount is taken from a name only when a unit stands beside it, as in `std 10 mg per L.cdf`. Where it does not, `no_amount` says how many standards have none, and the full way is the one to take:

```json
{ "folder": "/data/coffee", "project": { "method": { "compounds": [{ "name": "Caffeine", "retention_min": 8.47 }] } } }
```

The full way lists the runs:

```json
{
  "folder": "/data/coffee",
  "project": {
    "method": {
      "compounds": [{ "name": "Caffeine", "retention_min": 8.47, "window_min": 0.15 }],
      "calibration": { "curve": "linear", "weight": "1/x", "unit": "mg/L" }
    },
    "runs": [
      { "file": "std-1.cdf", "role": "standard", "amount": 1 },
      { "file": "std-10.cdf", "role": "standard", "amount": 10 },
      { "file": "std-50.cdf", "role": "standard", "amount": 50 },
      { "file": "check.cdf", "role": "check", "amount": 10 },
      { "file": "coffee.cdf", "sample": "Filter coffee", "dilution": 10 }
    ]
  }
}
```

4. `save_project`, with the same `project` and `folder` and `"save_as": "/data/coffee.isocratic"`, `"for_person": "R. Chen"`. The audit trail then says `agent: <your name>` and who it was for. An agent cannot sign as a person. From here on `project_file` is enough, and the project need not be sent again. `read_project` with `"section": "trail"` shows that trail.

Some files hold a whole sequence: Chromeleon `.cmbx`, OpenLab `.rslt` and `.sirslt`. `read_run` lists what is inside. Then give each run its `injection`, by number or by name:

```json
{ "file": "week.cmbx", "injection": 8, "role": "standard", "amount": 200 }
```

Roles are `standard`, `check`, `unknown` and `blank`. A run without one is a sample. Leave the integration settings out: the engine measures them from the standards. `isocratic help project` explains every field.

## How long an answer is

`process_sequence`, `find_peaks` and `run_demo` take `detail`:

- `summary`, the default: every amount, every failed check, every remark, and what was not tested. When a list is too long to print, it says how many are missing.
- `run`: every peak of one run. Give `run` too. `find_peaks` has no such level.
- `full`: everything the engine returns. Add `save_as` to put it in a file.

On the command line `--summary` is the short answer and `--json` is everything.

The demo, 14 runs and 4 compounds, is 4,200 characters as a summary, and one of its results taken apart 2,600. The list of all 25 tools is 44,000 characters long, roughly 11,000 tokens. An answer above 100,000 characters is refused with a word on how to ask for less. `look` answers with numbers and a picture. Through `isocratic call` the picture is left out unless `save_as` names a file for it, so that no shell fills with it.

**Units stand beside the numbers.** `measured_in` says `min` or `ml`, and every field of a time or a width ends in it: `retention_min`, `at_min`, `width_half_ml`. `units` is the unit of the signal and so of a height, `area_unit` that of the areas (`mAU x s`), `amount_unit` that of the amounts. In a table of peaks the column `width` is the width at half height, in the unit of `measured_in`.

## Long calls

A call with a `progressToken` hears once a second how many files are done. `notifications/cancelled` stops a call between two files, and no answer follows. The sums after the last file cannot be stopped: for a thousand runs side by side they take some seconds.

## Plan the next gradient

`plan_gradient` takes two or more runs of one mixture with different gradients, as files, and answers with the shortest gradient that keeps every pair apart, the one with the most room, and the run that would teach the most. Without `compounds` it proposes which peak is which and hands the times back, so you can correct them and call again. Ask the person for the dwell time. A prediction is no result: say that it has to be run. How it works and how often it is right: [plan.md](plan.md).

## Try it, look at it

These two work on the demo as they stand.

`try_changes`:

```json
{ "project_file": "demo", "changes": [{ "run": 9, "edit": { "kind": "set", "start_min": 8.2, "end_min": 8.7 } }] }
```

It answers that caffeine in Filter coffee goes from 41.153 to 37.168, that 55 amounts stay, and that the end of the new baseline lies 5% of the peak's height above the automatic one, so it probably runs through the peak. Nothing is saved.

`look`:

```json
{ "project_file": "demo", "run": 13, "compound": "Theobromine" }
```

The picture has two panels: the whole height, and the bottom few percent, where small peaks and wrong baselines show. How many percent stands above the panel.

A PNG draws Latin, Greek and Cyrillic letters. It has no shapes for Chinese, Japanese, Korean, Arabic and other writing, and says so in their place: `[4 Chinese characters] 3`. The answer then has a line `not_drawn`, and its numbers keep the true names. An SVG holds the names themselves, so any browser shows them.

One change does one thing:

| Change | Example |
|---|---|
| Draw a baseline, split or remove a peak | `{ "run": 9, "edit": { "kind": "split", "at_min": 8.45 } }` |
| Take a hand edit back | `{ "run": 9, "clear_edit": 1 }` |
| Leave a standard out of a curve, or put it back | `{ "run": 2, "leave_out": "Caffeine" }`, `{ "run": 2, "bring_back": "Caffeine" }` |
| Move a time window | `{ "compound": "Caffeine", "retention_min": 8.5, "window_min": 0.2 }` |
| Change a setting. `null` is automatic | `{ "setting": "overlap", "value": "drop" }` |

`look`, `export_table` and `save_project` take the same `changes`.

## The person's open window

In the Mac app the person can choose **Let Agents See This Window** in the File menu, and then **Let agents in**. It is off until they do, a bar at the top shows while it is on, and it ends with Stop or when the app closes. The web version has no such thing.

- `app_status`: what is open, and `state`, a short name for exactly this sequence.
- `app_show`: turn to a run, compound, peak, stretch or page. If the person is working, it leaves a button for them and moves nothing.
- `app_look`: what they see, as numbers and a picture.
- `app_propose`: give `state`, a `reason` and `changes`. The person sees a card with before and after, worked out by the app and not by you.
- `app_proposal`: `waiting`, `accepted`, `refused`, `stale` (the sequence changed meanwhile) or `withdrawn`, with the person's note.

**No tool can accept.** Only a click in the window does, and Undo takes it back. The audit trail keeps the person as the one who did it, with the agent, its reason and the numbers before and after beside it. Refusals are kept too.

How it is built: a Unix socket in `~/.isocratic/live`, a folder only that user can enter. It carries five fixed questions, 1 MB and 20 a second at most.

What this cannot do: an agent's name is what it says it is, and the trail marks it as claimed. An agent that already controls the whole screen could press Accept like any person. Do not give one that power and this app together.

## Before you trust a number

- Pass on `failed_checks`, `remarks`, `problems` and `not_tested`. They say why a number may be wrong or was never tested.
- Read `other_peaks`: peaks outside every window of the method, with the largest share of the area they reach. No check looks at them, so an impurity can stand beside "all checks passed".
- When a standard or check fails `Error %`, ask `explain_result` about that run. It tries whether one standard holds something other than its label says.
- `runs_from_names` marks roles and amounts as guesses. Pass them on as guesses.
- An empty cell was not measured. It has not passed anything.
- A run whose notes say the time windows moved along came early or late. `"fixed_windows": true` forbids it.
- `problems` names runs measured on another signal than the standards, or counted in another unit. Their amounts mean nothing.
- Look at `measured_in`. Protein purification runs count in ml, and so do their fields: `retention_ml`, `width_half_ml`, `area_unit` "mAU x ml". Give such a method its retentions, windows and widths in ml too. The names in a project stay `retention_min` and so on.
- Run `explain_result` without a run or compound for one word on every result. Look at those that say `hangs`, and tell the person which choice moves them. `steady` is not an error bar: see [steady.md](steady.md).
- With an internal standard, give its amount in **every** run, samples too. If only some runs state it, the others get no amount and a failed check. If no run states it, all are taken to hold the same.
- Read `verdict` on each sample: `usable`, `look`, `partly usable` or `not usable`, with the reasons. With `partly usable`, the list `not_usable` names the compounds to leave out, and `others` is the word on the rest. `usable` only means that nothing spoke against it ([how it is decided](sums.md)).
- A text file may not say whether its times are minutes or seconds. `read_run` then has a note. Settle it with `time_unit`.
- `verify_project` needs a file that Isocratic saved. A project you wrote yourself has no audit trail.

## On the command line

Name a file, and you see its peaks. Name a folder, and you see what is in it.

```sh
isocratic run.cdf
isocratic data/
```

`isocratic help` lists the commands, `isocratic help peaks` explains one with examples. Everything a command prints for people fits 80 columns, with whatever failed at the top.

```sh
isocratic look run.cdf --peak 3                 # run.png with that peak, large
isocratic help project > project.json           # a template: replace the file names with your own
isocratic process project.json                  # what failed, amounts, curves, other peaks
isocratic explain project.json --run "Filter coffee" --compound Caffeine
isocratic try project.json changes.json         # what a change would do, before and after. Saves nothing
isocratic report project.json report.html       # one page to print, with every check and chromatogram
isocratic watch data/                           # measures each new run as it lands
```

For a peak without a name, `explain` takes `--at 8.45` in place of `--compound`.

### Commands and options

| Command | What it does and what it takes |
|---|---|
| `peaks <files or folders>` | Measure peaks. Takes `--signal`, `--injection`, `--from`, `--to`, `--width`, `--widening`, `--slope`, `--min-height`, `--overlap auto\|drop\|fit`, `--dips`, `--void`, `--time-unit minutes\|seconds`, `--csv`, `--summary`, `--json`. A single `-` reads one run from standard input. |
| `look <file or project> [new.png or new.svg]` | Draw a run or peak with its baselines. Takes `--changes <changes.json>`, `--signal`, `--injection`, `--from`, `--to`, `--run`, `--compound`, `--peak`, `--panels both\|full\|baseline`, `--time-unit`, `--json`. |
| `read <file>` | List sample, signals, length, notes and injections. Takes `--injection`, `--time-unit`, `--json`. |
| `trace <file or project>` | Print the trace as CSV, time first. With `--json`, a short trace that loses no peak. Takes `--run`, `--signal`, `--injection`, `--time-unit`, `--from`, `--to`, `--points` (10 to 2000, default 400), `--json`. |
| `spectra <file or project>` | Check whether each peak keeps one spectrum. Takes `--run`, `--at <min>`, `--nm <nm>`, `--width <nm>`, `--blank <file>`, `--blank-injection`, `--from`, `--to`, `--injection`, `--json`. |
| `compare <file>` | Put our peaks beside the instrument software's peak table. Takes `--injection`, `--from`, `--to`, `--width`, `--widening`, `--slope`, `--min-height`, `--overlap`, `--dips`, `--time-unit`, `--summary`, `--json`. |
| `folder <folder>` | List runs and propose roles and amounts from names. Takes `--json`. |
| `together <files, folders or project>` | Compare many runs. Takes `--reference <text>` (repeatable), `--from`, `--to`, `--signal`, `--time-unit`, `--no-stretch`, `--table`, `--demo`, `--summary`, `--json`. |
| `diff <reference> <run>`, or `diff <project> --runs <a,b>` | Compare two runs peak by peak. Takes `--over`, `--from`, `--to`, `--signal`, `--injections <a,b>`, `--time-unit`, `--no-line-up`, `--keep-size`, `--csv`, `--demo <name>`, `--summary`, `--json`. |
| `process <project>` | Run a sequence. Takes `--run`, `--summary`, `--json`. Exit code 3 means it ran and some checks failed. A single `-` reads the project from standard input. |
| `explain <project or file>` | Explain one result or print one word for every result. Takes `--run`, `--compound`, `--at`, `--signal`, `--injection`, `--time-unit`, `--summary`, `--json`. |
| `watch <folder>` | Measure each new run as it arrives. Takes `--signal`, `--from`, `--to`, `--width`, `--widening`, `--slope`, `--min-height`, `--overlap`, `--dips`, `--void`, `--time-unit`, `--csv`, `--summary`, `--all` (also measure runs already there), `--json`. |
| `plan <plan.json>` | Plan the next gradient. Takes `--summary`, `--json`. A single `-` reads the plan from standard input. |
| `try <file or project> <changes.json>` | Preview baseline or method changes: only what differs, before and after, as JSON. Saves nothing. Takes `--signal`, `--injection`, `--time-unit`. A `-` reads the changes from standard input. |
| `table <project> <amounts, peaks, checks or calibration> [new.csv]` | Print a results table or write it to a new CSV file. Takes `--changes`, `--json`. |
| `report <project> [new.html]` | Write a report to print, as one HTML file that loads nothing. Takes `--changes`, `--no-charts`, `--json`. |
| `export <file or project> <new file>` | Write `.xlsx`, `.csv` or AIA `.cdf`. Single-run options are those of `peaks` without `--csv` and `--summary`. Takes `--json`. |
| `save <project> <new.isocratic>` | Write one sealed file for the app. Takes `--changes`, `--json`. |
| `verify <project>` | Check whether a saved project or its files changed outside Isocratic. Takes `--json`. |
| `demo` | Run the built-in example sequence. Takes `--run`, `--summary`, `--json`. |
| `schema [command or tool:name]` | Describe the commands, their options, the exit codes and the tools as JSON. With a name, one command, or one tool with every field it takes. |
| `call <tool> [arguments.json]` | Call one agent tool and print its JSON answer. A `-` reads the arguments from standard input. Without arguments, the tool is called with none. |
| `mcp` | Serve the tools on standard input and output. No options. |
| `completions <bash\|zsh\|fish\|powershell>` | Print a shell completion script. |

`isocratic help`, `isocratic help <command>`, `isocratic help files`, `isocratic help project`, `isocratic help scripts` and `isocratic help skill` print the same reference. With `--json`, `help` and `help <command>` print what `schema` prints, `help files`, `help scripts` and `help skill` print `{ "topic", "text" }`, and `version` prints `{ "name", "version" }`. `-o`, `--out` and `--output` name the new file of `look`, `table`, `report`, `export` and `save`, in place of the last word. `--width`, `--widening`, `--slope` and `--min-height` overrule the automatic measurement of peak width, widening, slope and smallest height. `--void` sets the void time or void volume used for retention factors. `--overlap` chooses automatic fitting or cutting for merged peaks. `--dips` counts departures below the baseline as peaks. `--signal` picks a detector signal by number from 0 or by name, and `--injection` picks a run from a file that holds several.

The Tab key can finish commands, options and names. For zsh, the shell of a Mac: `echo 'eval "$(isocratic completions zsh)"' >> ~/.zshrc`. There are such scripts for bash, fish and PowerShell too.

### In scripts

```sh
isocratic peaks data/ --csv > peaks.csv         # one row per peak, thousands of runs
isocratic peaks data/ --json | jq '.path, (.peaks | length)'
isocratic table project.json amounts > amounts.csv
curl -s https://example.org/run.csv | isocratic peaks -
```

- What goes below the baseline is not a peak unless you ask with `--dips`, as for a refractive index detector.
- `peaks` takes files, folders and archives, and works on as many at a time as the computer has cores. The order is always the same: as named, and inside a folder by name, with 2 before 10.
- `--csv` always has the same columns: `file, injection, sample, signal, peak, retention, start, end, width_half, height, area, area_percent, resolution, tailing, asymmetry, plates, signal_to_noise, retention_factor, measured_in, signal_unit, area_unit, warnings, note, sha256`. A run without a peak and a file that could not be read have a row too, with the reason in `note`. An empty cell was not measured.
- `--json` works after every command but `mcp` and `completions`. Standard output then holds JSON and nothing else: one object, or one line per run with `peaks` and `watch`. `path` is the name you gave.
- `--summary` is the short answer that the agent tools give, for `peaks`, `watch`, `compare`, `process`, `demo`, `explain`, `diff`, `together` and `plan`. It is JSON too.
- An error stands on standard error, begins with `isocratic:` and says what to do next. With `--json` or `--summary` it is also `{ "error": "..." }` on standard output, and nothing else is there.
- A `-` in place of a file reads a run, a project, a plan, a list of changes or the arguments of a tool from standard input. File names in it start from the folder you are in.
- Runs, peaks and hand edits count from 1, signals from 0. `amounts[].peak` is the number of the peak, the same as `peaks[].peak` and `look --peak`. Until December 2026 it counted from 0.
- `measured_in` and `area_unit` stand on every run: `min` and `mAU x s`, or `ml` and `mAU x ml`, and then the fields end in `_ml`.
- The same input gives the same output, byte for byte. There are no colours. A file that exists is never replaced.

| Exit code | Meaning |
|---|---|
| 0 | Fine |
| 1 | It could not be done. With several runs: at least one could not, and the others are there |
| 2 | Wrong usage |
| 3 | `process` ran, and some checks of the sequence failed. The results are there |

`call` ends with 0 when the tool answered, with 1 when it refused, and with 2 when there is no such tool. It does not end with 3: read `failed` and `failed_checks` in the answer.

## Every field of a project

`isocratic help project` prints a template on standard output and the notes on standard error. A project has `method` and `runs`. File names in `runs` start from the folder of the project file. For a run measured in millilitres, every value ending in `_min` is in millilitres.

**Method**

| Field | Meaning |
|---|---|
| `compounds` | List of `{ name, retention_min }`. Optional `window_min` (half width, default 0.15), `relative_response` (default 1, used for impurities) and `limit_percent` (this compound's own impurity limit). |
| `calibration.curve` | `linear`, `linear_zero`, `quadratic` or `one_point` (one standard, for samples from 80 to 120% of it). |
| `calibration.weight` | `none`, `1/x` (default) or `1/x2`. |
| `calibration.height` | `true` uses heights in place of areas. |
| `calibration.unit` | The amount unit shown in results, such as `mg/L`. |
| `calibration.internal` | Name of the internal standard compound. Give its amount in every run, or in none when it is always the same. |
| `calibration.bracketing` | `none`, `overall` (standards on both sides, one curve) or `each` (nearest standards on each side, which takes out drift). |
| `integration` | `peak_width_min`, `widening`, `slope`, `min_height`, `from_min`, `to_min`, `overlap` (`auto`, `drop` or `fit`), `dips`. Leave out unless a result looks wrong; the engine measures them from the standards. |
| `fixed_windows` | `true` keeps time windows where they are in a run that came early or late. Default follows the windows when several compounds agree. |
| `void_min` | Void time or void volume, for retention factors. |
| `limits` | `min_resolution` (default 1.5), `min_tailing` (0.8), `max_tailing` (1.8), `min_plates` (2000), `min_signal_to_noise` (10), `min_r2` (0.995), `max_error_percent` (15), `max_rsd_percent`, `max_drift_percent`, `internal_range_percent` ([50, 150]) and `max_blank_percent` (1). A limit that is left out takes its default. Set a limit to null to switch that test off. |
| `related` | Impurities as percentages. `main` names the main compound. `against` is `total`, `main` or `reference`; `reference` is `{ sample, percent }` for a diluted solution. Also `threshold_percent`, `limit_percent`, `limit_total_percent`, `ignore_before_min` and `round_first`. |
| `uniformity` | `{ compound }` for content uniformity over 10 or 30 runs. Optional `target_percent` (default 100) is the labelled strength the result is compared with. |

**Each run**

| Field | Meaning |
|---|---|
| `file` | File or folder name, relative to the project file. |
| `sample` | Name to show in place of the name in the file. |
| `role` | `standard`, `check`, `blank` or `unknown` (default; `sample` means `unknown`). |
| `amount` | What a standard or check holds of every compound. |
| `amounts` | `{ compound: amount }` when a standard holds different amounts of each compound. |
| `dilution` | Times a sample was diluted. Taken from the file when the file says so. |
| `signal` | Detector signal by number from 0 or by name. |
| `time_unit` | `minutes` or `seconds`, for text that does not say. |
| `injection` | Run of a file that holds several, by number from 1 or by name. |
| `prep` | Preparation: `weight`, `purity_percent` (default 100), `volumes` (`[50, [5, 50]]` for 50 mL then 5 to 50), `unit_weight`, `label_claim`, `label_claims` (`{ compound: amount }`) and `recovery_percent` (default 100). In a standard it gives the amount; in a sample it gives the content of one unit. |
| `edits` | Hand edits in order: `{ kind: "set", start_min, end_min }`, `{ kind: "split", at_min }` or `{ kind: "remove", start_min, end_min }`. |
| `skip` | Compounds to leave out of this run's curve. |
| `reference` | `true` marks a run as a reference for the **Together** page. |
| `bands` | Up to 20 traces added from the run's spectra: `{ nm, width }`, with `width` default 4 nm. They appear as signals named like `280 nm, 4 nm wide`. |

## What each agent tool takes

All tools that work on a sequence accept `project_file` (a saved `.isocratic`, a `.json` project or `"demo"`), `project`, `folder` (where project file names start) and `allow_outside` (let a project file name files outside its folder, [as above](#which-files-a-tool-may-open); use only when you trust it). `isocratic schema tool:<name>` prints the same as this table, with the type and the limits of every field. `detail` is `summary` (default), `run` (with `run`) or `full` (requires `save_as` to keep a large answer in a file).

| Tool | Other arguments |
|---|---|
| `read_folder` | `folder`, `most` (default 100, at most 500). |
| `read_run` | `file`, `time_unit`, `injection`. |
| `find_peaks` | `file`, `signal`, `time_unit`, `injection`, `from`, `to`, `width`, `widening`, `min_height`, `slope`, `overlap`, `dips`, `void`, `edits`, `detail` (`summary` or `full`), `save_as`. |
| `read_trace` | `file`, or `project_file` with `run` and `allow_outside`. `signal`, `time_unit`, `injection`, `from`, `to`, `points` (10 to 2000, default 400). |
| `read_spectra` | `file`, or `project_file` with `run` and `allow_outside`. `injection`, `at`, `nm`, `width` (default 4), `blank`, `blank_injection`, `from`, `to`. |
| `process_sequence` | `project` or `project_file` or `folder`, `detail`, `run`, `save_as`. |
| `try_changes` | `file` or `project_file`, `signal`, `time_unit`, `injection`, `changes`. |
| `look` | `file` or `project_file`, `signal`, `time_unit`, `injection`, `run`, `compound`, `peak`, `from`, `to`, `changes`, `panels` (`both`, `full` or `baseline`), `width` (400 to 2000, default 1200), `height` (300 to 2000, default 640), `save_as` (`.svg` or `.png`). |
| `export_table` | `what` (`amounts`, `peaks`, `checks` or `calibration`), `save_as` (`.csv` or `.tsv`), `changes`, plus sequence arguments. Without `save_as` the rows come in the answer, `most` at a time (1 to 100) from row `start`. |
| `export_report` | `save_as` (`.html`), `changes`, `charts` (`false` leaves the chromatograms out), plus sequence arguments. |
| `export_file` | `save_as` (`.xlsx`, `.csv` or `.cdf`), `file`, `signal`, `time_unit`, `injection`, plus sequence arguments. |
| `save_project` | `save_as` (`.isocratic`), `for_person`, `changes`, plus sequence arguments. |
| `explain_result` | `file`, or the sequence arguments. `signal`, `time_unit`, `injection`, `run`, `compound`, `at`. |
| `compare_with_instrument` | `file`, `time_unit`, `injection`, `from`, `to`, `width`, `widening`, `min_height`, `slope`, `overlap`, `dips`. |
| `compare_two_runs` | `reference` and `run` as files, or `project_file` with `pair` (`[reference, run]`, as run numbers) and `allow_outside`. `injections` (`[reference, run]`), `signal`, `time_unit`, `from`, `to`, `over` (default 5), `line_up` (default true), `same_size` (default true). |
| `compare_runs` | `files`, or `project_file` with `allow_outside`. `reference` (list of text matched in names), `signal`, `time_unit`, `from`, `to`, `stretch`, `table`. |
| `plan_gradient` | `dead_min`, `dwell_min`, `runs` (each `{ name, file, signal, injection, program }`, with `program` a list of `[minutes, percent]` pairs), optional `goal` (default 1.5), `compounds` (each `{ name, at_min, width_half_min }`), `try` and `map` (`{ minutes, start, end }`). |
| `read_project` | `project_file`, `section` (`method`, `runs` or `trail`), `most` (1 to 100) and `start` for a long list. It opens no run. |
| `verify_project` | `project_file` (a saved `.isocratic` file), `allow_outside`. |
| `run_demo` | `run`, `detail`, `save_as`. |
| `app_status`, `app_look` | `window`, when more than one is open. |
| `app_show` | `page`, `run`, `compound`, `peak`, `from`, `to`, `window`. |
| `app_propose` | `state`, `reason`, `changes`, `window`. |
| `app_proposal` | `proposal`, optional `withdraw`, `window`. |

A change in `changes` does one thing: `{ run, edit }` draws a baseline, splits or removes a peak; `{ run, clear_edit }` takes back that hand edit by its number; `{ run, leave_out }` or `{ run, bring_back }` removes or restores a standard for one compound; `{ compound, retention_min, window_min }` moves a time window; `{ setting, value }` changes one setting. `setting` is one of `peak_width_min`, `widening`, `slope`, `min_height`, `from_min`, `to_min`, `overlap`, `dips`, `fixed_windows`, `curve`, `weight` or `height`, and `value: null` makes an integration setting automatic.

## How it was tested

`crates/cli/tests/people.rs` follows a chemist, a script and an agent through their work, with areas and amounts that were put in beforehand. It asks every command for JSON, in the right and in the wrong way, and reads standard output, standard error and the exit code each time. It runs the example of the instruction file line by line. `crates/cli/tests/agents.rs` holds a server open and sends it broken bytes, endless lines, every wrong type for every field, and calls to every tool. It hands every tool a project that names a file outside its folder, by its name, through a linked file, a linked folder, a link to a link and a link inside a run folder. Areas are compared with the formula of a bell curve, and pictures with the numbers they show. `crates/cli/tests/live.rs` does the same to the socket. `apps/web/test/agent.test.mjs` plays the agent at a real page: clicks from a script are ignored, 300 random questions change nothing, and Undo brings every number back.

The protocol follows the revisions 2024-11-05 to 2025-11-25 with a handshake, and 2026-07-28 without one.

Which page to open for each kind of work: [start.md](start.md).

Pictures are drawn with [resvg](https://github.com/linebender/resvg) (MIT or Apache-2.0). Their letters are outlines from [Inter](https://github.com/google/fonts/tree/main/ofl/inter) (SIL Open Font License 1.1, in `crates/cli/font/OFL.txt`).

# Command line and agents

`isocratic mcp` is a [Model Context Protocol](https://modelcontextprotocol.io) server over standard input and output. It runs the same engine as the app. It changes no source file, replaces no file and makes no network connections.

## Set up

```sh
cargo install --git https://github.com/zaydiscold/isocratic isocratic
claude mcp add isocratic -- isocratic mcp        # Claude Code
```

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

## Tools

| Tool | What it is for |
|---|---|
| `read_folder` | The runs in a folder, with a proposed role for each and the reason |
| `read_run` | What one file holds |
| `find_peaks` | The peaks of one run, measured |
| `read_trace` | The trace itself, thinned without losing a peak |
| `read_spectra` | Diode array spectra: whether each peak keeps one spectrum, the spectrum at a time, the peaks at a wavelength. See [spectra.md](spectra.md) |
| `process_sequence` | A whole sequence: peaks, calibration, amounts, repeats, checks |
| `try_changes` | Hand edits or other settings, answered with only what differs |
| `look` | A picture of a run or a peak with its baselines, as PNG, or SVG to a file |
| `export_table` | Amounts, peaks, checks or calibration to a new CSV |
| `export_file` | One run or a sequence for other programs: `.xlsx` with formulas, `.csv`, or AIA `.cdf` ([more](export.md)) |
| `save_project` | One sealed file for a person to open, check and correct in the app |
| `explain_result` | One result taken apart: every step from the trace to the amount, how steady it is, what other choices would give, and whether a standard seems wrongly labelled |
| `compare_with_instrument` | Our peaks beside the instrument software's |
| `compare_two_runs` | One run against a reference, peak by peak: new, gone, larger, smaller. See [two.md](two.md) |
| `compare_runs` | Many runs side by side: which agree, and what stands out in the others |
| `verify_project` | Was the project or a source file changed outside Isocratic? |
| `run_demo` | The built-in sequence, to learn the shape of an answer |
| `app_status`, `app_show`, `app_look`, `app_propose`, `app_proposal` | The window the person has open, below |

Runs, peaks and hand edits count from 1. `project_file` takes a saved project, a project you wrote as JSON, or `"demo"`. A misspelt field or compound, a wrong type or a number written as text is refused with a sentence that says what is allowed.

## A sequence, start to end

Each block is the arguments of one call.

1. `read_folder` with `{ "folder": "/data/coffee" }`. The roles and amounts come from file names. They are guesses, so check them.
2. `find_peaks` with `{ "file": "/data/coffee/std-10.cdf" }`, for the retention times.
3. `process_sequence`. The short way is a folder and a method. Without `runs` it takes every run in the folder, with the roles and amounts of step 1, and `runs_from_names` in the answer says what it guessed:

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

4. `save_project`, with the same `project` and `folder` and `"save_as": "/data/coffee.isocratic"`, `"for_person": "R. Chen"`. The audit trail then says `agent: <your name>` and who it was for. An agent cannot sign as a person. From here on `project_file` is enough, and the project need not be sent again.

Some files hold a whole sequence: Chromeleon `.cmbx`, OpenLab `.rslt` and `.sirslt`. `read_run` lists what is inside. Then give each run its `injection`, by number or by name:

```json
{ "file": "week.cmbx", "injection": 8, "role": "standard", "amount": 200 }
```

Roles are `standard`, `check`, `unknown` and `blank`. A run without one is a sample. Leave the integration settings out: the engine measures them from the standards. `isocratic help project` explains every field.

## How long an answer is

`process_sequence`, `find_peaks` and `run_demo` take `detail`:

- `summary`, the default: every amount, every failed check, every remark, and what was not tested. When a list is too long to print, it says how many are missing.
- `run`: every peak of one run. Give `run` too.
- `full`: everything the engine returns. Add `save_as` to put it in a file.

A sequence of 14 runs and 3 compounds takes about 850 tokens as a summary, and one result taken apart about 900. The list of all 23 tools is 37,000 characters long, roughly 9,000 tokens. An answer above 100,000 characters is refused with a word on how to ask for less.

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

In the Mac app the person can choose **Let agents in**. It is off until they do, a bar at the top shows while it is on, and it ends with Stop or when the app closes. The web version has no such thing.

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
isocratic help project > project.json           # a sequence to start from
isocratic process project.json                  # what failed, amounts, curves, other peaks
isocratic explain project.json --run "Filter coffee" --compound Caffeine
isocratic watch data/                           # measures each new run as it lands
```

For a peak without a name, `explain` takes `--at 8.45` in place of `--compound`.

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
- `--json` works after every command but `trace` and `mcp`. With `peaks` and `watch` it writes one line per run. `path` is the name you gave. An error is `{ "error": "..." }`, and stands on standard error as well.
- Runs, peaks and hand edits count from 1, signals from 0. `amounts[].peak` is the number of the peak, the same as `peaks[].peak` and `look --peak`. Until December 2026 it counted from 0.
- `measured_in` and `area_unit` stand on every run: `min` and `mAU x s`, or `ml` and `mAU x ml`, and then the fields end in `_ml`.
- The same input gives the same output, byte for byte. There are no colours. A file that exists is never replaced.

| Exit code | Meaning |
|---|---|
| 0 | Fine |
| 1 | It could not be done. With several runs: at least one could not, and the others are there |
| 2 | Wrong usage |
| 3 | `process` ran, and some checks of the sequence failed |

## How it was tested

`crates/cli/tests/people.rs` follows a chemist, a script and an agent through their work, with areas and amounts that were put in beforehand. `crates/cli/tests/agents.rs` holds a server open and sends it broken bytes, endless lines, every wrong type for every field, and calls to every tool. Areas are compared with the formula of a bell curve, and pictures with the numbers they show. `crates/cli/tests/live.rs` does the same to the socket. `apps/web/test/agent.test.mjs` plays the agent at a real page: clicks from a script are ignored, 300 random questions change nothing, and Undo brings every number back.

The protocol follows the revisions 2024-11-05 to 2025-11-25 with a handshake, and 2026-07-28 without one.

Pictures are drawn with [resvg](https://github.com/linebender/resvg) (MIT or Apache-2.0). Their letters are outlines from [Inter](https://github.com/google/fonts/tree/main/ofl/inter) (SIL Open Font License 1.1, in `crates/cli/font/OFL.txt`).

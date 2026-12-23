# Command line and agents

`isocratic mcp` is a [Model Context Protocol](https://modelcontextprotocol.io) server over standard input and output. It runs the same engine as the app. Nothing it does changes a source file, and it makes no network connections.

## Set up

```sh
cargo install --git https://github.com/zaydiscold/isocratic isocratic
```

**Claude Code**

```sh
claude mcp add isocratic -- isocratic mcp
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
| `read_run` | What a file holds. Start here with an unknown file |
| `find_peaks` | Find and measure the peaks in one run |
| `read_trace` | The trace itself, thinned to as many points as asked |
| `process_sequence` | A whole sequence: peaks, calibration, amounts, repeats, checks |
| `save_project` | The same, kept as one sealed file for a person to open, check and correct in the app |
| `explain_result` | One result taken apart: every step from the trace to the amount, how steady it is, what other choices would give, and whether a standard seems wrongly labelled |
| `compare_with_instrument` | Our peaks beside the instrument software's |
| `verify_project` | Was the project or a source file changed outside Isocratic? |
| `run_demo` | The built-in sequence, to learn the shape of the output |

Only `save_project` writes anything, and it never replaces a file.

## A sequence in one call

`isocratic help project` prints a project to start from and explains every field. Save this as `coffee.json` next to your files and run `isocratic process coffee.json`, or pass the object to `process_sequence`.

```json
{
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
```

Roles are `standard`, `check`, `unknown` and `blank`. A run without one is a sample. Leave the integration settings out: the engine measures them from the standards.

## Work that a person can check

1. `read_run` on each file: sample names, signals, notes.
2. `find_peaks` on one standard, to learn the retention times.
3. `process_sequence`, and read what comes with the numbers (below).
4. `save_project` to `something.isocratic`. The person opens it in the app, sees every baseline on the trace, and corrects what they do not like. Each correction goes into the audit trail.

Say in `prepared_by` that an agent made it. The app shows the name as it was given and cannot check it.

## Before you trust a number

- Read `warnings` on each peak and `flags` on each amount. They say why a number may be wrong.
- Check `note` on each amount: it marks results outside the calibrated range or below the detection limit.
- Read `notes` on each run. One that says the time windows moved along means that the run came early or late. Set `"fixed_windows": true` in the method to forbid it.
- Run `explain_result` without a run or compound for one word on every result. Look at those that say `hangs`, and tell the person which choice moves them. `steady` is not an error bar: see [steady.md](steady.md).
- Look at `problems`. It names runs measured on another detector signal than the standards. Their amounts mean nothing.
- With an internal standard, give its amount in **every** run, samples too.
- Count the compounds you got back. A compound that was found in no standard fails no check.
- `noise_widths` below 5 makes signal to noise a rough guide.
- A text file may not say whether its times are minutes or seconds. `read_run` then has a note. Settle it with `time_unit`.
- `verify_project` needs a saved `.isocratic` file. A project you wrote yourself, like the example above, has no audit trail, so there is nothing to vouch for it.

`isocratic explain coffee.json --run "Filter coffee" --compound Caffeine` takes one result apart at the terminal. For a peak without a name, use `--at 8.45` in place of `--compound`.

Add `--json` to any command for the full result. Exit codes: 0 fine, 1 failed, 2 wrong usage.

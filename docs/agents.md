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
| `process_sequence` | A whole sequence: peaks, calibration, amounts, checks |
| `compare_with_report` | Our peaks beside the instrument software's |
| `verify_project` | Was the project or a source file changed outside Isocratic? |
| `run_demo` | The built-in sequence, to learn the shape of the output |

## A sequence in one call

Save this as `coffee.json` next to your files and run `isocratic process coffee.json --json`, or pass the object to `process_sequence`.

```json
{
  "method": {
    "integration": { "peak_width_min": 0.08, "from_min": 1.6, "overlap": "drop" },
    "compounds": [{ "name": "Caffeine", "retention_min": 8.47, "window_min": 0.15 }],
    "calibration": { "curve": "linear", "weight": "1/x", "unit": "mg/L" }
  },
  "runs": [
    { "file": "std-1.cdf", "role": "standard", "amount": 1 },
    { "file": "std-10.cdf", "role": "standard", "amount": 10 },
    { "file": "std-50.cdf", "role": "standard", "amount": 50 },
    { "file": "check.cdf", "role": "check", "amount": 10 },
    { "file": "coffee.cdf", "role": "unknown" }
  ]
}
```

Roles are `standard`, `check`, `unknown` and `blank`.

## Before you trust a number

- Read `warnings` on each peak. A warning about a dip in the baseline means the area is not dependable.
- Check `note` on each amount: it marks results outside the calibrated range or below the quantitation limit.
- Look at `problems`. It names runs measured on another detector signal than the standards. Their amounts mean nothing.
- `noise_widths` below 5 makes signal to noise a rough guide.

- `verify_project` needs a project saved by the app. One you wrote yourself, like the example above, has no audit trail, so there is nothing to vouch for it.

Exit codes: 0 fine, 1 failed, 2 wrong usage.

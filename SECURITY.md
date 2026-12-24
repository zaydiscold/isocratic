# Security

Isocratic opens files from strangers, so a file that crashes it, fills the memory or makes it show something false is worth a report.

**Report it privately** through [GitHub's form](https://github.com/zaydiscold/isocratic/security/advisories/new). Attach the file if you can.

What follows is how it behaves. If you find that one of these is not so, that is a report too.

## Connections

- **The engine, the command line and the server for agents (`isocratic mcp`) make no network connections.** There is no telemetry and no check for updates anywhere, the desktop app included.
- **The page makes none until a person sets up [Ask](docs/assistant.md).** Then it connects only to the one they chose: a program on their own computer, Anthropic, OpenAI or OpenRouter. The first request goes out when they press *Find models*. It asks for the list of models and carries their key.
- **The list of places is fixed in the page**, in its content security policy, and the browser enforces it: `https://api.anthropic.com`, `https://api.openai.com`, `https://openrouter.ai`, and `http://localhost` and `http://127.0.0.1` on any port. `ipc:` and `http://ipc.localhost` are the desktop app talking to itself. The desktop app sets the same list a second time.
- **Files are not sent.** Questions, names of samples and compounds, and results are, and stretches of a trace when the model asks for them. *What was sent* shows every request.
- **The key** stays in memory until the window closes. On a Mac the app can keep it in the Keychain, if the person ticks that. It is never put in a project, a log, a web address or the browser's storage.

Opening the web version loads the page itself from GitHub, like any website. After that it is one file, and it works offline.

## Files

- It never changes a source file by itself. The command line writes new files only and refuses to replace one. The desktop app writes where the person chose in a save dialog.
- Text from a file is shown as text, never run. The policy lets the page run its own one script and no other. In a spreadsheet or CSV export, a name such as `=1+1` stays a name.
- Archives are unpacked in memory. One member may unpack to 256 MB at most, and what is kept in memory of one run, workbook or Clarity file to 512 MB. An archive may hold 5,000 runs, a workbook 1,000 sheets. A workbook that unfolds to far more cells than its size explains is refused.
- The command line reads files up to 500 MB. The page has no such limit, so a very large file can use up its memory.
- The browser runs the engine inside its sandbox. When a file makes the engine fail, the page starts a new one with the runs that were open and refuses that file.

## Agents and models

- An agent on the command line can read files and write new ones where its user can.
- In the open app it can look and suggest. A person accepts, with a real click. The door is shut until the person opens it: a socket in `~/.isocratic/live` that only the same user can reach, with five fixed questions, 1 MB for each and 20 a second. It exists on a Mac and on Linux, not on Windows and not in the web version.
- A model under Ask has the same limits. It cannot accept, save, export or open anything.
- Names in files can be written to mislead a model. It can then say something wrong. It still cannot change a result.
- A program that controls the whole screen could press Accept like a person.

## Projects

The seal on a project shows that something was changed outside the app. It is a checksum, not a signature: it does not say who changed it, and someone determined can make a new one.

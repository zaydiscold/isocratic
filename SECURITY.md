# Security

Isocratic opens files from strangers, so a file that crashes it, fills the memory or makes it show something false is worth a report.

**Report it privately** through [GitHub's form](https://github.com/zaydiscold/isocratic/security/advisories/new). Attach the file if you can.

What to know about how it behaves:

- It makes no network connections. The page is one file, and the browser runs the engine inside its sandbox.
- It never changes a source file. Saving and exporting write new files.
- Text from a file is shown as text, never run. In a spreadsheet export, a name such as `=1+1` stays a name.
- Archives are unpacked in memory with a limit on their size.
- An agent can read files and write new ones where its user can. In the open Mac app it can only suggest. A person accepts.
- The seal on a project shows that something was changed outside the app. It is a checksum, not a signature: it does not say who changed it, and someone determined can make a new one.

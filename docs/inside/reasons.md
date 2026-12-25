# A reason for every change made by hand

`engine/all/reasons.blood`.

A person can cut a peak, set its limits, take it out or leave a compound out of a run. The trail already says that it happened. These three operations say why, and whether somebody looked.

| Operation | Takes | Answers |
|---|---|---|
| `hand_changes` | `runs`, `trail`, and `method` to judge the review | every change with its words, the newest reason with who, when, the number of the entry and `by_agent`, the rule that made it if one did, how many have no reason, and the last review with `current` and `by_agent` |
| `give_reasons` | `runs`, `trail`, `reasons: [{run, change, reason}]`, both counted from one as `hand_changes` lists them | `entry`, for the operation `record`. The caller adds `who`, `when` and `engine` |
| `review_project` | `method`, `runs`, `trail`, `note` | `entry` for `record`, and what a review means. Refused while a change has no reason |

- **Reasons live in the trail.** 1.0 refuses a project with an unknown word in a run or an edit and keeps any entry of the trail whole ([rules-record.md](rules-record.md)), so older copies still open the file.
- **A reason belongs to a trace and a change, not to a row.** The trace is the file name, its fingerprint, the injection inside it and the signal. Sorting runs keeps reasons. Altering an edit leaves it without one. Two spellings of one thing are one thing: a run without `signal` shows its first, which is signal 0, and 3 is 3.0. If the same trace stands in the list twice with the same edit, one reason covers both.
- **A newer reason replaces an older one on screen, and both stay in the trail.**
- **An edit made by a rule** has the rule as its reason and takes no other.
- **A review** holds two seals: `reviewed`, the seal of a save, over every letter of the method and the runs, and
  `means`, over what they say. A page that opens a project writes out what holds where nothing is said (the role of a
  sample, an empty list, the usual limits). That changes the first seal and not the second, and the review still
  stands. After any change to what the method or a run says it does not. A setting that is taken back brings it back.
- **A trail that was altered gives no reasons at all.** The call is refused and names the entry.
- **It is not an electronic signature.** There are no accounts; a name is what somebody typed. The answer to `review_project` says so and a page that shows it must too.

## Keeping a reason and a review from the command line and the tools

```sh
isocratic reasons seq.isocratic                      # every change with its reason, who gave it and when
isocratic save seq.isocratic new.isocratic --reason "2.1: carryover from the wash"   # change 1 of run 2
isocratic save seq.isocratic new.isocratic --reasons reasons.json --review "all runs seen"
isocratic reasons new.isocratic reasons.csv          # the table in a new file; reasons.html for a page
```

`reasons.json` is `[{"run": 2, "change": 1, "reason": "why"}]`. The tool `save_project` takes the same as `reasons`
and `review`. Runs and changes count from one as `reasons` and `hand_changes` list them for the project that is given.

- **The entries go in before the save entry**: "Give reason", then "Review", through `give_reasons` and
  `review_project`, so what they refuse reaches the person in their words and nothing is written.
- **A review covers what is written, not what was read.** It holds the same seal as the save entry beside it, taken
  of the method and the runs after save put in what it adds (a dilution the file states, the edits of rules beside
  the runs). `save` refuses to finish if the two seals differ. After reopening `current` is true: held for a plain
  project, for one with a blank and rules of the method, and for one with rules beside the runs.
- **Rules beside the runs put their edits first**, so a change counted in the project as given stands further on in
  the file. `save` moves the count; a count past the changes of the given project is refused in the count that was given.
- **A reason is found again by the change it names**, and both are read back from the file. `save` asks
  `hand_changes` with what it is about to write, read back from its own text, and refuses when a reason would not be
  found (a time written with seventeen digits can read back one unit off).
- **An agent shows as an agent.** The shell marks every entry an agent records (`agent` in the entry, `who` starting
  with `agent:`), whatever the agent calls itself and whoever it says it works for. `hand_changes` answers
  `by_agent` for each reason and for the review; `reasons` writes it in its table and its page. A person who reviews
  afterwards makes a newer review, which is then the one shown.
- **What the answers say.** `process`, its short answer and `verify` count the changes made by hand without a reason
  and say whether the last review still stands, only for a project that has such a change or a review. A project
  without either answers as in 1.0.
- **Text made to hurt** (line breaks, control characters, quotes, marks that turn the reading direction, a formula, a
  script, 2,000 bytes) is kept in the file as it was typed. Shown as text, a character that steers a terminal becomes
  U+FFFD. In CSV it stays in one quoted cell and a text a spreadsheet would run gets a quote in front. In the page it
  is text only, its lines kept, and the page allows no script and loads nothing. JSON writes such characters as codes.

`tools/cli/reasons.py` holds all of this, with 1.0 asked whether it finds every saved file whole.

## On the page

The Audit trail page (`apps/page/reason_list.blood`) lists every change made by hand above the entries: run, words,
reason, who, when, and "by an agent" where the trail says so. The words lead to the peak on the Review page.

- A reason is typed in its row. For several, mark them and give one reason below the list. With nothing marked it goes
  to all that have none. Each step is one entry of the trail.
- The tab shows how many have no reason. While one is missing no review is offered, and the page says why.
- An emptied box takes nothing back: what was given stays in the trail, and a new reason takes its place.
- A change that a rule made shows the rule as its reason and has no box.
- The last review says whether it stands. What a review means, and that it is no signature, stands beside the button.

The browser's part is in `app.js`: `savedRuns` gives the runs as `saveProject` writes them, `handChanges` asks the
engine once for each state of the project, `giveReasons` and `reviewProject` write the entries.

**Reports.** The report of the page shows changes with their reasons, and the review, once there is a reason or a
review. The page to print of the engine (`print_report`, `isocratic printout`) does so too: give it the project the runs
come from as `project` with `method`, `runs` and `trail`. Without a reason and a review both are byte for byte what they
were. A trail that was altered gives no reasons, and the printed page says so. The report of 1.0 (`isocratic report`)
shows none.

**Beside the edit.** With a peak picked on the Review page, the panel at the side holds a box for the reason of each
change by hand under that peak. With none picked it holds those of the whole run. It is the same reason as in the list.

`apps/web/page/reasons.test.mjs` holds the page to all of this, to the command line, and to 100 ms with 200 changes over
60 runs (measured: 16 ms).

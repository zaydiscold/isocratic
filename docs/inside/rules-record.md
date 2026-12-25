# Where applied rules are written down

A set of rules (docs/inside/windows.md) turns into plain edits, run by run. A run then has to say which
rule made which edit. This note says where that is kept, and what 1.0 said to each place that
was tried. 24 December 2026.

## What was found

1.0 calls a project intact whatever stands in its method and its runs, as long as the seal was
made over the same text. But it takes no word it does not know in a run, in the method or in an
edit, and refuses to work such a project at all. An entry of the audit trail is different: 1.0
checks it link by link without reading what is in it, and keeps it whole when it saves again.

| Where the rules were put | `verify` in 1.0 | `process` and `save` in 1.0 |
|---|---|---|
| an entry of the trail, `"action":"Apply rules"`, the record under `rules` | intact, 2 entries | work; saved again with the entry kept byte for byte |
| a run, as `rules`, sealed again to fit | intact | refused: `run 1: there is no setting called "rules"` |
| the method, as `rules`, sealed again to fit | intact | refused: ``unknown field `rules`, expected one of `integration`, ...`` |
| inside an edit, as `rule` | intact | refused: ``unknown field `rule`, expected `start_min` or `end_min` `` |
| the top of the file, beside `runs` | intact | work, but no hash covers it and a save by 1.0 drops it |

So the sealed part (the method and the runs) keeps plain edits of 1.0 and nothing else, and the
rules go into the trail. They are still held by a hash there: every entry is chained to the one
before it, and the chain ends in the save that seals the runs.

## What this version does

The operation `apply_rules` of `iso.all` (engine/all/rules.blood) takes what `window_rules`
takes and answers with the same, and more:

- `runs[i].edits`: the edits to give to the usual processing, rule edits first, then those by hand.
- `runs[i].by`: for each of those edits the rule that made it, counted from one as the warnings
  count them, or null for an edit made by hand.
- `record`: the rules as they were written and, for each run, its name, `edits`, `by` and every
  rule with what it settled on in that run: `span_min`, `hits`, `first_edit`, `edit_count`, the
  areas before and after, and the warnings, also for a rule that made no edit there.
- `in_words`: one line, such as "2 rules made 1 edit in 1 of 2 runs".

A shell that applies rules writes the edits into the runs and adds one entry to the trail with the
operation `record`: `{"action":"Apply rules","detail":<in_words>,"rules":<record>, "who", "when",
"engine"}`, before the entry of the save. From the command line: `isocratic calculate apply_rules
request.json --json`. `isocratic save` does this by itself for a project that has `rules`
(below).

## How it was checked

1. `blood test engine/all`: the test "applied rules say which rule made which edit, and the trail
   that holds them stays whole" resolves two rules on two runs with one edit by hand, holds `by`
   to `[2,null]`, puts the record into a trail with `record`, seals with `seal`, and `verify`
   says intact.
2. Against the 1.0 program (the public version at 39cb4a9, built in `target/cli-rust`):
   `isocratic save demo one.isocratic` made a sealed project of 14 runs. A script rebuilt its
   trail and seal for each row of the table (SHA-256 over the text before, a line end and the
   entry as compact JSON with sorted keys, which gave 1.0's own hashes back for the untouched
   project), and `verify`, `process --json` and `save` of 1.0 were run on each. The first row was
   also done with a record that the new program itself printed.

## `process` with rules

`process` takes `rules` beside `method` and `runs` and does it all by itself (engine/all/rules.blood,
`process_with_rules`): it processes once with no edit to find each run's peaks, lets the rules
settle on them run by run, and processes again with the edits they made before those made by hand.
A rule can follow a compound of the method by name: `{"marker":"Caffeine","offset_min":0.02}`
stands for the peak that was taken for it before any edit. The answer is that of `process`. Beside
each run's `edits` stand `by` and `rules`, and at the top `rules` holds `record` and `in_words`
for the trail. Without `rules` the call goes to the engine untouched.

The test "process takes rules by itself and says which rule made which edit" runs it on the real
finder and the real numbers: a rule that follows a marker cuts one peak, a rule that finds nothing
is recorded with its reason, an edit by hand takes another peak out, `by` is `[1,null]`, and the
same edits given by hand come to the same peaks. Processing twice costs the time of two: the
search itself is kept from the first pass, so the second is the cheaper one.

The rules that stand in the method itself (docs/inside/rules.md) are different: `process` carries them out
on the peaks it finds, after the edits, and answers with their own record. `rules` beside the method
and rules in the method can be given together.
Given together, both records are kept: `rules.record` and `rules.in_words` are those of the rules
beside the method, and `rules.method` is the record of the rules in the method, as `process`
answers it when they stand alone.

## What `save` writes

`isocratic save` and the tool `save_project` take a project with `rules` beside `method` and
`runs`. The saved file has no `rules` at its top. Each run holds the edits the rules made, before
those by hand, and the trail holds, before the entry of the save:

| entry | when | carries |
|---|---|---|
| `Take off blank` | a blank was taken off a run (`method.blank`, or `blank` in a run) | `blank`: which blank went off which run |
| `Apply rules of the method` | the method has `rules` | `rules`: the record of `process` |
| `Apply rules` | the project has `rules` beside its runs | `rules`: `record`, as above |
| `Apply calculations of the method` | the method has tests, columns, qualifiers, groups, borrowed curves or calibration options, so that `process` answers `method_record` (docs/inside/method-fields.md) | `method_record`: that record |

`detail` is the line `in_words` of each. In every record a run is named by its place in the
project, from one.

A number in a record or in an edit that a rule made is first read back from its own text, since
the seal is checked against what is read and the reader of 1.0 takes some numbers of seventeen
digits one unit off. The edit that is saved can so differ from the
one the rule settled on in its last digit.

`python3 tools/cli/settings.py --program bin/isocratic --old <1.0>` holds all of this: the
entries, the edits in the runs, that the saved file gives the same peaks and amounts, that it
saves again letter for letter, and that 1.0 finds it whole.

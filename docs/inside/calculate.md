# The Calculate page, and how to add a calculation to it

The page opens every calculation that the engine lists in [operations.blood](https://github.com/zaydiscold/isocratic/blob/main/engine/all/operations.blood):
a list by job, a form, and the answer beside it, renewed with every keystroke. A calculation is an **entry**,
a few lines of text in one of `apps/page/calc_list_*.blood`. No screen is written for it.

| file in `apps/page` | what it does |
|---|---|
| `calc_list_amounts`, `_studies`, `_peaks`, `_plan`, `_sep`, `_moving` | the entries |
| `calc_entry` | reads an entry, the jobs in their order, and `CALC_ELSEWHERE`: operations without a form, which lead to the Audit trail page |
| `calc_form` | from the boxes to the request, and what is wrong with a box |
| `calc_fill` | from the open sequence, or from the example, to the boxes |
| `calc_answer`, `calc_chart` | from the reply to sentences, numbers, tables and charts |
| `calc_use` | puts an answer into the method, as a change that can be undone |
| `calc`, `calc_do`, `calc_style` | the page, what a person does on it, its styles |

`apps/web/page/calc.js` only carries questions to the engine and paints the charts. All the rest is in the
tools part, which is loaded at the first use.

## An entry

```
@ chiral
group special
title Enantiomeric excess
line The minor fraction and the excess of one hand over the other, from the areas of a pair.
needs The names and areas of the two peaks.
find ee er enantiomer enantiomeric R S chirality optical purity
f first.name*|First of the pair|name||<pair.first
f first.area|Its area|amount||Type <2 if it was not found and 2 is the least that would have been|<pair.first_area
f first.factor|Its response factor|number||=1
say excess_percent|{excess_percent|.2}% enantiomeric excess of {major}
say |No excess can be given
warn why
fig Excess|excess_percent|.3|%
example {"first":{"name":"R","area":75},"second":{"name":"S","area":25}}
```

This one is shortened; the real one stands in `calc_list_amounts.blood`.

`@` names the operation. `group` is a key of `CALC_JOBS`. `title` and `line` say in a chemist's words what it
answers. `needs` says what a person must bring. `find` holds other words people search for. `example` is a
request the engine answers. If the example works on runs, `stage demo` opens the built-in sequence for it, and
`before` is a list of questions asked once before that. `file` is the file an example reads: text, or bytes
behind `base64:`.

### Fields

`f path*|Label|kind mode|options|more parts`. The path is the way down in the request, with points; `~name` stays in
the form. A star means that the engine cannot do without it. Behind the options the first sign says what a part is:

| part | means |
|---|---|
| `=usual` | the usual value. It is shown pale, and sent only where the field is needed |
| `?condition` | stands only then: `?method=dilution`, `?@open` (filled from open runs), `?!@open` |
| `<source` | what of the open sequence fills it (`calc_fill.blood`) |
| anything else | a hint below the box |

Kinds: `number` (options: its unit, or `~unit` for the unit the person gives), `whole`, `amount` (a number or `<2`), `name`
(a compound of the open method, or any name), `text`, `texts` and `numbers`
(several in one box), `yes`, `choice` (`value=Words,value=Words`), `compound`, `run`, `runs`, `signal`, `peak`, `row`,
`trace` (a run whose readings go along), `file`, `data` (sent as it is and not shown), `table`.

`part Title|?condition` puts a heading over the short fields after it, which then stand side by side.
`+ study` puts in the runs of a gradient study, `+ study maybe` the same where they are optional.

A table names its columns as `key:Label*:kind:unit:choices` with `;` between. Its mode says how rows become JSON:

| mode | the request holds |
|---|---|
| `objects` | an object for each row |
| `pairs`, `list` | a list of lists, or one plain list |
| `columns` | one list for each column |
| `map` | an object, the first column being the key |
| `wide` | objects, and a person adds columns |
| `group x` | rows under what they belong to, in a list `x`. A column with `^` belongs to the upper level, and an empty cell there means the one above |
| `beside x` | the columns with `^` go in a second list `x` |
| `traces`, `runs`, `study`, `studies`, `join` | see the entries that use them |

### The answer

A path leads into the reply, `*` going through a list or an object: `runs.*.peaks`. A sentence has holes, `{path|format}`.

| line | shows |
|---|---|
| `say condition\|sentence` | the headline: the first whose condition holds |
| `also condition\|sentence` | a line below it |
| `warn path` | the engine's warnings |
| `fig Label\|path\|format\|unit\|condition` | a number that matters |
| `table Title\|rows\|key:Label:format:unit;...\|condition` | a table |
| `chart kind\|across\|upward\|items\|condition` | a chart: `xy`, `bars`, `control` or `map` |
| `sweep` | asks the same again along a range, for a line with its band |
| `text Title\|path\|file name` | a text to save |
| `use condition\|Button\|what\|hint` | a button that applies the answer (`calc_use.blood`) |
| `how sentence` | under "How this was worked out" |
| `hide keys` | what a person has no use for |

In a path, `=x` is of the request, `~x` of the form and `#x` counts a list. In a row `^x` is of what stands above, `@x` of
a list beside, `.` the row itself, `#` its number, `%0` its place on the first axis of a map.
Conditions: `x`, `!x`, `x=a`, `x!=a`, `x>1`, `x<1`, joined by `&`.
Formats: `4` significant digits, `.2` decimals, `pc` a fraction as percent, `pass` and `mark` a judgement with its mark,
`is=value/Words,...`, `n=run/runs`, `run` the name of a run, `join`, `list`, `place`, `steps` a gradient.

**Nothing may be dropped in silence.** A key of the reply that no line shows fails the check `calcMissed`, unless `hide` names it.

## What the page promises, and the test that holds it

`apps/web/page/calc.test.mjs`, about a minute. `tools/pagegate.sh` builds what it needs and runs it. By hand:

```sh
blood build iso.cli.main -o target/bin/isocratic && sh bench/browser.sh && node apps/web/page/stage.mjs
cd target/page && node --test apps/web/page/calc.test.mjs
```

- An operation of the engine without an entry and without a reason in `CALC_ELSEWHERE` fails it.
- Every example answers in a browser, wide and at 390 pixels, light and dark, with no name of the engine's own on screen.
- Every number on screen is held against the line under "Do this from the command line", run in a shell with the command
  line program. The same from the open sequence, saved and named in that line.
- Every box takes empty, words, 1e400, a negative number, HTML and marks that turn the writing direction.
- The answer stands within 100 ms of the last keystroke. Every control has a name and is reached by the keyboard.
- What a button puts into the method stands in the trail and is undone.

## What is not applied

These answers have no place in a method yet, so there is no button: amounts by several internal standards (it needs the amount of
each standard in each run), one amount for a group of peaks (a compound without a time of its own), the choice between
drop line and tangent for one pair, and the signal chosen while bringing a method over.

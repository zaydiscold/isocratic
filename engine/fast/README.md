# iso.fast

The fast peak finder ("finder 2") in Blood 0.0.22. No dependencies. The same steps, in the same
order. What it costs and how right it is: `docs/inside/fast.md`.

## Asking

```blood
let set = iso.fast.find.Settings { overlap: iso.fast.find.Overlap.Auto }
let found = iso.fast.find.peaks(values, start, step, set, edits, void)   // Result<Found, str>
```

`values` are the readings at even times, `start` and `step` in minutes. `edits` are changes by hand
(`Edit.Set`, `Edit.Remove`, `Edit.Split`), `void` the void time for retention factors. A trace that
cannot be measured (a reading that is not a number, or one over 1e300) is refused with a sentence
that says which reading and why. Everything else comes back as a `Found`: the peaks, the noise, the
peak width used, notes about the whole run, and what each edit did.

To ask again about the same run and pay only for what changed, keep a `Memory`:

```blood
let memory = iso.fast.find.Memory {}
let found = memory.find(id, values, start, step, set, edits, void)
```

`id` names the run: a new trace needs a new number. An answer from the memory is the answer from
nothing to the last bit, which `tests.blood` holds for 36 mixed questions. An edit or another void
time costs no new search; another width keeps the noise; another part of the run starts over.

A table of text becomes a trace with `iso.fast.trace.from_table(table, column, seconds)`. It says so
in a note when the times are uneven by more than 5% of a step and the trace was drawn again on even
ones. `read.blood` is the prototype's reader for one kind of CSV and goes when `iso.io` can be used.

## The stages

| Stage | File | Depends on | What it does |
|---|---|---|---|
| ready | `find.blood` | the trace, the part asked for | refuses what cannot be measured, bridges stray readings, measures the noise |
| laid | `base.blood` | ready, the peak width | finds the width when none is given, thins a long trace, lays the baseline, smooths |
| seen | `scan.blood` | laid, overlap choice, dips, least height | what stands out of the baseline, cut at valleys or fitted with `emg.blood` |
| complete | `finish.blood` | seen, edits, void time | hand edits, then every measure that depends on neighbours, warnings and notes |

`memory.blood` keeps the stages of the last 6 sets of settings.

## Programs

```sh
blood build --release --opt 3 --lto thin -o ../../bin/fast
fast peaks <file.csv> [column] [--overlap auto|drop|fit] [--width MIN] [--widening PART]
     [--min-height H] [--from MIN] [--to MIN] [--void MIN] [--dips]
     [--edit set:FROM:TO | remove:FROM:TO | split:AT]...
fast again <file.csv> fresh|same|edit|width <rounds>     # one run asked many times, for timing
fast fits <file.f64>                                     # the fits alone, for timing

blood build iso.fast.web.main --release --target wasm32-wasip1 -o ../../bin/fast.wasm
```

`web.blood` is the entry for WebAssembly. It reads "mode rounds" and then the CSV from standard
input, because there are no files to open there; "peaks 0" gives the peak table. In a WebAssembly
build `emg.blood` works its polynomials out with a multiplication and an addition, because a fused
multiply-add is a slow routine there ([reported to Blood](https://github.com/anomalyco/blood/issues/5578)). The answers agree with the
native ones to 3e-7 of any number. A second program in one package has to be a public
function called `main` in a namespace of its own.

Run `blood check`, `blood test` and a build: `blood test` alone only checks what the tests reach.

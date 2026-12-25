# Helping out

The most useful thing you can give this project is **a real file**. Simulated traces only fail in ways their maker thought of.

## A file that will not open, or opens wrongly

[Open an issue](https://github.com/zaydiscold/isocratic/issues/new?template=file.yml) with the file, if you are free to share it, and with what the instrument's own software shows: an export as text, or a picture of the peak table. Without that second half nobody can tell whether a reader is right.

**Everything attached to an issue is public.** Sample names, operators and folder paths sit inside most instrument files. If yours cannot be shared, say which program and version wrote it and copy the message Isocratic gave. That already helps.

## A number that looks wrong

Say which number, what you expected and why. `isocratic explain project.isocratic --run "..." --compound "..."` prints every step from the trace to the amount. Paste it.

## Code

```sh
blood test                                    # the engine, the command line and the page's own rules
blood build iso.cli.main -o bin/isocratic     # what the scripts below measure
python3 scripts/truth.py 300 --check          # accuracy on peaks of known area, needs numpy and scipy
python3 scripts/hard.py --check               # the cases that go wrong
python3 scripts/plan.py 240 5000 --check      # planned gradients against the exact answer
```

Some comments and notes name proving scripts (`tools/prove_*`, `tools/finder1`, `tests/*.rs`). They held each part to version 1.0 while it was being converted, and needed 1.0 beside them to run. The code they compared with is at the tag [v1.0.0](https://github.com/zaydiscold/isocratic/tree/v1.0.0), and what they found is written down where they are named.

Four rules explain most decisions in here:

1. **No number the data does not support.** If something cannot be known, the app says so in a sentence. No purity from a mismatch of spectra, no percentage of confidence.
2. **A test needs an answer from somewhere else.** The instrument's own table, a published value, another program, or a peak whose area is known by construction. Our own output from yesterday does not count.
3. **A file is read with certainty or refused.** What it holds and we do not show is named in a note.
4. **The page stays one file that works offline.** No framework, no fonts or scripts from elsewhere, no tracking.

A new reader needs a small file that may lie in this repository, with its source and licence in `docs/readers.md`, a value-by-value comparison with another program, and the damaged-file test the others go through. Learn a format from files and published descriptions. Do not copy code from projects under the GPL.

A change to peak finding needs the accuracy scripts before and after. Many ideas that sound right made things worse. The ones we tried and dropped are in [docs/methods.md](docs/methods.md).

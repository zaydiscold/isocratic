# Isocratic for Python

Open a chromatography file and get its peaks and areas as a table, on the same engine as the
Isocratic program.

```python
import isocratic

run = isocratic.open("sample.ch")
peaks = run.peaks()
print(peaks[["retention_min", "area", "area_percent"]])
```

`peaks` is a pandas DataFrame when pandas is installed, and a small table with the same columns
when it is not. Python 3.10 or later, and no other package is required.

```python
run.signals[0].values          # the trace: a NumPy array, or a memoryview without NumPy
run.signals[0].time            # minutes
run.figure().save("run.svg")
demo = isocratic.demo()        # fourteen runs with standards
demo.process().amounts         # amounts, curves and checks
isocratic.call("version")      # any operation of the engine, by name
```

Nothing leaves your machine: the engine is a library inside the package and opens no network
connection.

Errors carry the engine's own words and what to do next. A result that may not be used says so
where you will see it, in its `repr` and in the table.

Everything else is in [docs/inside/python.md](../../docs/inside/python.md). Coming from MOCCA or another Python
chromatography tool: [docs/coming-from-other-tools.md](docs/coming-from-other-tools.md).

GPL, version 3 or later. The parts it is built with keep their own licences, in `licenses/`.

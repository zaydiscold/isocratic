"""An open run: what the file says, its traces and spectra as NumPy arrays."""

from __future__ import annotations

import os
from pathlib import Path
from typing import Any, Iterable, Iterator, Mapping, NamedTuple


from . import arrays, errors, notebook
from .answer import Answer
from .arrays import Array
from .engine import Engine, encode
from .tables import table

VENDOR_COLUMNS = ["number", "name", "retention_min", "area", "height", "start_min", "end_min", "width_min", "area_percent",
                  "plates", "tailing", "resolution"]


class Readings(NamedTuple):
    """A trace point by point as the detector gave it, each value with its own time."""

    time: Array
    values: Array


class Signal:
    """One detector trace.

    ``values`` is a read-only float64 array, one value every ``step`` from ``start``. ``axis`` is
    "min", or what the run is measured along when that is not minutes, such as "ml".

    >>> rows = "".join(f"{i / 100},{1 + (20 <= i < 30)}\\n" for i in range(40))
    >>> run = Engine().open(("time,signal\\n" + rows).encode(), name="a.csv")
    >>> s = run.signals[0]
    >>> len(s), s.axis, s.time[:3].tolist()
    (40, 'min', [0.0, 0.01, 0.02])
    """

    def __init__(self, index: int, meta: Mapping[str, Any], values: Array, measured: Readings | None) -> None:
        self.index = index
        self.name: str = meta["name"]
        self.units: str = meta["units"]
        self.start: float = meta["start_min"]
        self.step: float = meta["step_min"]
        self.axis: str = meta.get("axis") or "min"
        self.band: dict | None = meta.get("band")
        self.gaps: list[tuple[float, float]] = [(g[0], g[1]) for g in meta.get("gaps") or []]
        self.values = values
        #: The detector's own readings, where they did not lie at even steps and ``values`` was drawn
        #: again from them. None when ``values`` are the readings themselves.
        self.measured = measured
        self._vendor: list[dict] = list(meta.get("vendor") or [])
        self._time: Array | None = None

    def __len__(self) -> int:
        return len(self.values)

    @property
    def time(self) -> Array:
        """The time of every point, in ``axis`` units."""
        if self._time is None:
            np = arrays.numpy()
            if np is not None:
                t = arrays.sealed(self.start + np.arange(len(self.values), dtype=np.float64) * self.step)
            else:
                t = arrays.of(self.start + i * self.step for i in range(len(self.values)))
            self._time = t
        return self._time

    @property
    def instrument_peaks(self) -> Any:
        """The peaks the instrument's own software reported for this trace, if they came with it.
        These are not Isocratic's peaks.
        """
        columns = [c for c in VENDOR_COLUMNS if not self._vendor or any(c in p for p in self._vendor)]
        return table(self._vendor, columns, {"source": "instrument software"})

    def __repr__(self) -> str:
        end = self.start + self.step * max(len(self) - 1, 0)
        return f"<Signal {self.index} {self.name!r}: {len(self)} points, {self.start:.6g} to {end:.6g} {self.axis}, {self.units or 'no unit'}>"


class Spectra:
    """A spectrum at every moment, from a diode array detector: ``values[time, wavelength]``."""

    def __init__(self, units: str, time: Array, wavelengths: Array, values: Array) -> None:
        self.units = units
        self.time = time
        self.wavelengths = wavelengths
        self.values = values

    def at(self, wavelength: float) -> Array:
        """The trace at the wavelength nearest to the one asked for."""
        nm = self.wavelengths.tolist()
        j = min(range(len(nm)), key=lambda i: abs(nm[i] - wavelength))
        if arrays.numpy() is not None:
            return self.values[:, j]
        return self.values.cast("B").cast("f")[j :: len(nm)]

    def __repr__(self) -> str:
        return (f"<Spectra: {len(self.time)} times by {len(self.wavelengths)} wavelengths, "
                f"{self.wavelengths[0]:.6g} to {self.wavelengths[-1]:.6g} nm>")


class Run:
    """An open run. Comes from ``isocratic.open`` or ``Engine.open``.

    The run stays open in its engine until ``close`` or until Python drops it. The arrays of its
    traces are copies and stay yours.

    >>> rows = "".join(f"{i / 100},{1 + (20 <= i < 30)}\\n" for i in range(40))
    >>> run = Engine().open(("time,signal\\n" + rows).encode(), name="a.csv")
    >>> run.file, run.format
    ('a.csv', 'Text table')
    >>> len(run.sha256)
    64
    """

    def __init__(self, engine: Engine, meta: dict) -> None:
        self.engine = engine
        self.id: int = meta["id"]
        self._spectra: Spectra | None = None
        self._spectra_read = False
        #: Peaks by signal, filled by ``peaks`` and ``process``, for the notebook picture.
        self._found: dict[int, list[dict]] = {}
        self._gone = False
        self._take(meta)
        import weakref

        self._finalizer = weakref.finalize(self, engine._closed.append, self.id)
        self._finalizer.atexit = False

    def _take(self, meta: dict) -> None:
        """Takes in what the engine says of the run, and reads its traces."""
        self.meta = meta
        self.file: str = meta["file"]
        self.sha256: str = meta["sha256"]
        self.format: str = meta["format"]
        self.sample: str = meta["sample"]
        self.acquired: str = meta["acquired"]
        self.operator: str = meta["operator"]
        self.method: str = meta["method"]
        self.notes: list[str] = list(meta.get("notes") or [])
        self.hints: dict = meta.get("hints") or {}
        self.injection: int | None = meta.get("injection")
        self.marks: list[dict] = meta.get("marks") or []
        self.also: list[dict] = meta.get("also") or []
        self.beside: list[str] = meta.get("beside") or []
        signals = []
        for i, about in enumerate(meta["signals"]):
            values = self.engine._array(_lib().iso_signal, "d", self.id, i)
            times = self.engine._array(_lib().iso_measured, "d", self.id, i, 0)
            readings = self.engine._array(_lib().iso_measured, "d", self.id, i, 1)
            if values is None or times is None or readings is None:
                raise errors.EngineCrashed(f"the engine lost trace {i} of {self.file}", errors.CRASH_NEXT)
            signals.append(Signal(i, about, values, Readings(times, readings) if len(times) else None))
        self.signals: tuple[Signal, ...] = tuple(signals)
        self._spectra = None
        self._spectra_read = False

    def __reduce__(self) -> Any:
        raise TypeError("a run cannot be pickled: open the file in the process that uses it, or send its arrays")

    @property
    def spectra(self) -> Spectra | None:
        """The spectra of a diode array run, or None. Read when first asked for."""
        if not self._spectra_read:
            self._open_check()
            lib = _lib()
            if "spectra" in self.meta:
                time = self.engine._array(lib.iso_axis, "d", self.id, 0)
                nm = self.engine._array(lib.iso_axis, "d", self.id, 1)
                values = None if time is None or nm is None else (
                    self.engine._array(lib.iso_spectra, "f", self.id, shape=(len(time), len(nm))))
                if values is not None:
                    self._spectra = Spectra(self.meta["spectra"]["units"], time, nm, values)
            self._spectra_read = True
        return self._spectra

    # Diode array runs ------------------------------------------------------------

    def _spectral(self, operation: str, blank: "Run | None", **given: Any) -> Answer:
        self._open_check()
        params = {k: v for k, v in given.items() if v is not None}
        if blank is not None:
            params["blank"] = blank.id
        return Answer(self.engine.call(operation, {"run": self.id, **params}), operation)

    def highest(self, *, blank: "Run | None" = None) -> Answer:
        """The highest reading in the spectra, and what they span (``highest``)."""
        return self._spectral("highest", blank)

    def spectrum_at(self, minutes: float, *, between: tuple[float, float] | None = None,
                    blank: "Run | None" = None) -> Answer:
        """The spectrum at one moment (``spectrum``). ``between`` names two times whose spectra,
        joined by a straight line, are taken away first.
        """
        return self._spectral("spectrum", blank, at_min=minutes, between=None if between is None else list(between))

    def picture(self, width: int, height: int, *, from_min: float | None = None, to_min: float | None = None,
                from_nm: float | None = None, to_nm: float | None = None, level: bool | None = None,
                blank: "Run | None" = None) -> Answer:
        """The spectra as a picture of ``width`` by ``height`` cells (``picture``)."""
        return self._spectral("picture", blank, width=width, height=height, from_min=from_min, to_min=to_min,
                              from_nm=from_nm, to_nm=to_nm, level=level)

    def evenness(self, peaks: Iterable[Mapping[str, Any]] | None = None, *, from_nm: float | None = None,
                 to_nm: float | None = None, short: bool | None = None, blank: "Run | None" = None) -> Answer:
        """Whether the spectrum stays the same across each peak (``evenness``). Give ``peaks`` as
        ``process`` measured them; without them only those found in the spectra are judged.
        """
        spans = None if peaks is None else [
            {k: p[k] for k in ("start_min", "retention_min", "end_min")} for p in peaks]
        return self._spectral("evenness", blank, peaks=spans, from_nm=from_nm, to_nm=to_nm, short=short)

    def band(self, nm: float, width: float | None = None, *, blank: "Run | None" = None) -> Signal:
        """The trace of a stretch of wavelengths, without adding it to the run (``band``)."""
        told = self._spectral("band", blank, nm=nm, width=width)
        return Signal(-1, told, arrays.of(float("nan") if v is None else v for v in told["values"]), None)

    def add_bands(self, *bands: "float | Mapping[str, Any]") -> tuple[Signal, ...]:
        """Takes traces out of the spectra and adds them to the run, replacing those added before
        (``bands``). Each is a wavelength, or ``{"nm": ..., "width": ...}``. Returns the new ones.
        """
        asked = [dict(b) if isinstance(b, Mapping) else {"nm": float(b)} for b in bands]
        told = self._spectral("bands", None, bands=asked)
        kept = [s for s in self.meta["signals"] if not s.get("band") or s["band"].get("auto")]
        fresh = [{k: v for k, v in s.items() if k != "values"} for s in told["signals"]]
        found = dict(self._found)
        self._take(dict(self.meta, signals=kept + fresh))
        self._found = {k: v for k, v in found.items() if k < told["first"]}
        return self.signals[told["first"] :]

    def signal(self, which: int | str = 0) -> Signal:
        """A trace by number or by name."""
        for s in self.signals:
            if which == s.index or which == s.name:
                return s
        names = ", ".join(f"{s.index} ({s.name})" for s in self.signals)
        raise errors.Refused(f"{self.file} has no signal {which!r}. It has {names}", "Ask for one of these.")

    def __iter__(self) -> Iterator[Signal]:
        return iter(self.signals)

    def _open_check(self) -> None:
        if self._gone:
            raise errors.Refused(f"{self.file} was closed", "Open it again.")

    def close(self) -> None:
        """Lets the run go. The arrays already read stay yours."""
        if not self._gone:
            self._gone = True
            self._finalizer.detach()
            if self.engine.usable:
                self.engine.call("close", {"id": self.id})

    def __enter__(self) -> "Run":
        return self

    def __exit__(self, *exc: object) -> None:
        self.close()

    def instrument_report(self, report: Any) -> list[str]:
        """Puts the instrument software's peak tables beside the signals they belong to, from a
        report it wrote (``Result.xml``, ``Report.TXT``). Returns the tables that fit no signal.
        """
        self._open_check()
        data = Path(report).read_bytes() if isinstance(report, (str, os.PathLike)) else bytes(report)
        reply = self.engine.call("report", {"run": self.id}, data)
        for signal, peaks in zip(self.signals, reply["vendor"]):
            signal._vendor = peaks
        return reply.get("without_trace") or []

    def peaks(self, signal: int | str = 0, *, method: Mapping[str, Any] | None = None, **integration: Any) -> Any:
        """Isocratic's peaks and areas in one trace, as a table.

        ``integration`` takes the engine's settings by name: ``peak_width_min``, ``slope``,
        ``min_height``, ``from_min``, ``to_min``, ``widening``, ``overlap``, ``dips``. ``method``
        is a whole method, when there is one.
        """
        from .results import process

        self._open_check()
        which = self.signal(signal).index
        wanted = dict(method or {})
        if integration:
            wanted["integration"] = {**wanted.get("integration", {}), **integration}
        return process([(self, {"signal": which})], wanted, engine=self.engine).peaks

    def compare(self, **integration: Any) -> Answer:
        """Isocratic's peaks beside the instrument software's (``compare``). ``table("rows")``."""
        self._open_check()
        params: dict = {"run": self.id}
        if integration:
            params["integration"] = integration
        return Answer(self.engine.call("compare", params), "compare")

    def figure(self, signal: int | str = 0, **options: Any) -> "Any":
        """A figure of this run, ready for a report. See ``isocratic.figure`` for the options."""
        from .results import figure

        return figure([(self, self.signal(signal).index)], **options)

    def __repr__(self) -> str:
        head = f"<Run {self.file!r}: {self.format or 'unknown format'}"
        if self.sample:
            head += f", sample {self.sample!r}"
        head += ">"
        lines = [head]
        lines += [f"  {s!r}" for s in self.signals[:6]]
        if len(self.signals) > 6:
            lines.append(f"  and {len(self.signals) - 6} more signals")
        lines += [f"  ! {note}" for note in self.notes]
        return "\n".join(lines)

    def _repr_html_(self) -> str:
        return notebook.run_html(self)


def _lib() -> Any:
    from . import _lib as loaded

    return loaded.lib


class Demo:
    """The runs of the demo with their roles and amounts, and the method that goes with them."""

    def __init__(self, items: list[tuple[Run, str, float | None]], method: dict) -> None:
        self.items = items
        self.method = method
        self.runs = [run for run, _, _ in items]

    def __len__(self) -> int:
        return len(self.items)

    def __repr__(self) -> str:
        return f"<Demo: {len(self.items)} runs, {len(self.method.get('compounds', []))} compounds>"

    def process(self) -> Any:
        """Works the whole demo out."""
        from .results import process

        items = [(run, {"role": role, "amount": amount}) for run, role, amount in self.items]
        return process(items, self.method, engine=self.runs[0].engine)

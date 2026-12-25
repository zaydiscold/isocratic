"""Splitting a window of a diode array run into compounds. docs/inside/splitting.md says when not to.

Every result says whether it may be used. A warning means its areas must not be used without a
person looking, and the table says so on every row.

>>> import numpy as np
>>> t = np.linspace(0, 1, 101)
>>> nm = np.arange(200.0, 281.0, 5.0)
>>> peak = lambda c, w: np.exp(-0.5 * ((t - c) / w) ** 2)
>>> a = 1 + np.cos(nm / 20); b = 1 + np.sin(nm / 13)
>>> data = np.outer(peak(0.45, 0.04), a) + np.outer(peak(0.6, 0.04), b)
>>> data += np.random.default_rng(1).normal(0, 1e-4, data.shape)
>>> r = split(t, nm, data, references=np.stack([a, b]))
>>> len(r.peaks), r.usable
(2, True)
>>> np.allclose(r.areas, [0.04 * np.sqrt(2 * np.pi) * a.mean(), 0.04 * np.sqrt(2 * np.pi) * b.mean()], rtol=0.01)
True
"""

from __future__ import annotations

import ctypes as C
import json
from typing import Any, Mapping

from . import _lib, arrays, errors
from .arrays import Array
from .engine import Engine, default, encode
from .tables import table

COLUMNS = ["apex", "area", "lower", "upper", "sigma", "tau", "slow_tau", "slow_fraction", "load", "skew", "usable", "warning"]


class Split:
    """The compounds found in a window.

    ``peaks`` is a table, ``areas`` their areas in signal units times the time unit, ``spectra``
    one mean-one spectrum for each, and ``warning`` why the result may not be used, or "".
    """

    def __init__(self, raw: dict) -> None:
        self.raw = raw
        self.warning: str = raw.get("warning") or ""
        self.masked: int = raw.get("masked", 0)
        self.reduced_chi_square: float | None = raw.get("reduced_chi_square")
        self._peaks: list[dict] = raw.get("peaks") or []
        spectra = [p["spectrum"] for p in self._peaks]
        rows = (len(spectra), len(spectra[0]) if spectra else 0)
        flat = arrays.empty("d", rows[0] * rows[1])
        for i, v in enumerate(v for row in spectra for v in row):
            flat[i] = v
        self.spectra = arrays.sealed(flat, rows if spectra else None)
        self.areas = arrays.of(p["area"] for p in self._peaks)

    @property
    def usable(self) -> bool:
        return not self.warning and bool(self._peaks)

    @property
    def peaks(self) -> Any:
        rows = [dict(p, usable=self.usable, warning=self.warning) for p in self._peaks]
        if not rows:
            rows = [{"usable": False, "warning": self.warning or "no compound was found"}]
        return table(rows, COLUMNS, {"problems": [self.warning] if self.warning else []})

    def __repr__(self) -> str:
        if self.usable:
            head = f"<Split: {len(self._peaks)} compounds>"
        else:
            head = f"<Split: NOT USABLE. {self.warning or 'no compound was found'}>"
        lines = [head]
        lines += [f"  {i + 1}: apex {p['apex']:.6g}, area {p['area']:.6g} ({p['lower']:.6g} to {p['upper']:.6g})"
                  + ("" if self.usable else "  [not usable]") for i, p in enumerate(self._peaks)]
        return "\n".join(lines)


class Assay(Split):
    """A split against known standards or measured shapes, with what is left over.

    ``baseline`` and ``residual`` have the shape of the data; ``profiles`` holds one trace for
    each compound, and ``unexplained`` what each wavelength could not account for.
    """

    def __init__(self, raw: dict, held: list, scans: int, wavelengths: int) -> None:
        super().__init__(raw)
        self.relative_residual: float | None = raw.get("relative_residual")
        self.noise_rms: float | None = raw.get("noise_rms")
        baseline, profiles, residual, unexplained = held
        shape = (scans, wavelengths)
        self.baseline = arrays.sealed(baseline, shape)
        self.residual = arrays.sealed(residual, shape)
        self.profiles = arrays.sealed(profiles)
        self.unexplained = arrays.sealed(unexplained)


def _grid(times: Any, wavelengths: Any, data: Any) -> tuple[Any, Any, Any]:
    t, w = arrays.flat(times)[0], arrays.flat(wavelengths)[0]
    d, shape = arrays.flat(data)
    if len(shape) == 2 and shape != (len(t), len(w)):
        raise errors.Refused(f"data is {shape[0]} by {shape[1]}, and the axes {len(t)} by {len(w)}",
                             "Give data as times by wavelengths.")
    return t, w, d


def _ask(engine: Engine | None, function: str, given: tuple, options: Mapping[str, Any],
         extra: tuple = ()) -> tuple[dict, list]:
    engine = engine or default()
    text = encode({k: v for k, v in options.items() if v is not None})
    pointers: list[Any] = []
    for a in given:
        pointers += arrays.pointer(a)
    with engine._lock:
        engine._ready()
        engine._drain()
        reply = engine._say(function, getattr(_lib.lib, "iso_" + function), *pointers, *extra, text, len(text))
        out = []
        if function != "split":
            for i in range(4):
                n = _lib.lib.iso_array(engine._handle, i, None, 0)
                a = arrays.empty("d", max(n, 0))
                if n > 0 and _lib.lib.iso_array(engine._handle, i, *arrays.pointer(a)) != n:
                    raise engine._crash()
                out.append(a)
    return json.loads(reply), out


def split(times: Any, wavelengths: Any, data: Any, references: Any = None, *, engine: Engine | None = None,
          **settings: Any) -> Split:
    """Fits a window. ``data`` is times by wavelengths; ``references`` one spectrum per row, when
    known. ``settings``: ``void_until``, ``max_peaks``, ``drift_cycles``, ``check_tails``,
    ``baseline_degree``, ``ceiling``, ``noise``, ``offsets``.
    """
    t, w, d = _grid(times, wavelengths, data)
    refs = arrays.flat([] if references is None else references)[0]
    raw, _ = _ask(engine, "split", (t, w, d, refs), settings)
    return Split(raw)


def assay(times: Any, wavelengths: Any, data: Any, references: Any, *, wings: int, limit: float,
          profile_scatter: float, transfer_scatter: float, void_until: float | None = None,
          engine: Engine | None = None) -> Assay:
    """Integrates compounds whose spectra are known, with a detector characterised beforehand."""
    t, w, d = _grid(times, wavelengths, data)
    refs = arrays.flat(references)[0]
    detector = {"wings": wings, "limit": limit, "profile_scatter": profile_scatter,
                "transfer_scatter": transfer_scatter, "void_until": void_until}
    raw, held = _ask(engine, "assay", (t, w, d, refs), detector)
    return Assay(raw, held, len(t), len(w))


def measured_pair(times: Any, wavelengths: Any, data: Any, kernels: Any, *, wings: int, limit: float,
                  profile_scatter: float, transfer_scatter: float, void_until: float | None = None,
                  engine: Engine | None = None) -> Assay:
    """Splits two compounds from measured peak shapes (one odd-length row each), without spectra."""
    t, w, d = _grid(times, wavelengths, data)
    k, shape = arrays.flat(kernels)
    detector = {"wings": wings, "limit": limit, "profile_scatter": profile_scatter,
                "transfer_scatter": transfer_scatter, "void_until": void_until}
    raw, held = _ask(engine, "pair", (t, w, d, k), detector, extra=(shape[-1],))
    return Assay(raw, held, len(t), len(w))


def window(run: Any, start: float, end: float, wavelengths: tuple[float, float] | None = None
           ) -> tuple[Array, Array, Array]:
    """The times, wavelengths and values of a diode array run between two times, ready for
    ``split``.
    """
    s = run.spectra
    if s is None:
        raise errors.Refused(f"{run.file} holds no spectra", "Splitting needs a diode array run.")
    time, nm = s.time.tolist(), s.wavelengths.tolist()
    rows = [i for i, t in enumerate(time) if start <= t <= end]
    cols = [j for j, w in enumerate(nm) if wavelengths is None or wavelengths[0] <= w <= wavelengths[1]]
    np = arrays.numpy()
    if np is not None:
        data = arrays.sealed(np.asarray(s.values[np.ix_(rows, cols)], dtype=np.float64))
    else:
        flat = s.values.cast("B").cast("f")
        held = arrays.empty("d", len(rows) * len(cols))
        for k, (i, j) in enumerate((i, j) for i in rows for j in cols):
            held[k] = flat[i * len(nm) + j]
        data = arrays.sealed(held, (len(rows), len(cols)))
    return arrays.of(time[i] for i in rows), arrays.of(nm[j] for j in cols), data

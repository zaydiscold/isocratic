"""Processing a sequence, and what is made from it: tables, exports, figures and a report."""

from __future__ import annotations

import base64
import os
from pathlib import Path
from typing import TYPE_CHECKING, Any, Iterable, Mapping, Sequence

from . import errors
from .engine import Engine, default
from .tables import table

if TYPE_CHECKING:
    from .run import Run

PEAK_COLUMNS = ["run", "file", "sample", "role", "signal", "compound", "retention_min", "area", "area_percent", "height",
                "start_min", "end_min", "width_half_min", "tailing", "asymmetry", "resolution", "plates",
                "retention_factor", "signal_to_noise", "peak_to_valley", "kind", "manual", "warnings"]
AMOUNT_COLUMNS = ["run", "file", "sample", "role", "compound", "amount", "unit", "stated", "error_percent",
                  "retention_min", "area", "flagged", "note", "flags"]
CURVE_COLUMNS = ["compound", "points", "curve", "equation", "r2", "factor_rsd_percent", "coefficients", "low", "high", "lod", "loq", "problem", "detection_note", "notes"]


def _words(x: Any) -> str:
    if x is None:
        return ""
    if isinstance(x, (list, tuple)):
        return "; ".join(_words(y) for y in x if y)
    if isinstance(x, dict):
        return "; ".join(f"{k}: {v}" for k, v in x.items())
    return str(x)


def _curve(c: Mapping[str, Any]) -> dict:
    """One calibration curve as one row: the fit's numbers in columns of their own."""
    fit = c.get("fit") or {}
    used = sum(1 for p in c.get("points") or [] if not p.get("skipped"))
    # A point to point curve has no coefficients (the engine sends zeros); a cubic has a fourth.
    held = [] if fit.get("levels") else [float(x) for x in fit.get("coefficients") or []]
    if held and fit.get("cubic") is not None:
        held.append(float(fit["cubic"]))
    return dict(c, **{k: fit.get(k) for k in ("curve", "r2", "factor_rsd_percent", "low", "high", "lod", "loq")}, points=used,
                coefficients=held or None, notes=_words(c.get("notes")), problem=c.get("problem") or "")


def method_of(method: Mapping[str, Any] | None, compounds: Any = None, integration: Mapping[str, Any] | None = None,
              calibration: Mapping[str, Any] | None = None, void_min: float | None = None) -> dict:
    """A method as the engine takes it. ``compounds`` may be ``{name: minutes}``.

    >>> method_of(None, compounds={"caffeine": 4.0}, calibration={"unit": "mg/L"})
    {'compounds': [{'name': 'caffeine', 'retention_min': 4.0}], 'calibration': {'unit': 'mg/L'}}
    """
    out = dict(method or {})
    if compounds is not None:
        if isinstance(compounds, Mapping):
            compounds = [{"name": k, "retention_min": float(v)} for k, v in compounds.items()]
        out["compounds"] = [dict(c) for c in compounds]
    out.setdefault("compounds", [])
    if integration is not None:
        out["integration"] = {**out.get("integration", {}), **integration}
    if calibration is not None:
        out["calibration"] = {**out.get("calibration", {}), **calibration}
    if void_min is not None:
        out["void_min"] = void_min
    return out


def _items(runs: Any, engine: Engine | None) -> tuple[Engine, list[dict], list["Run"]]:
    from .run import Run

    if isinstance(runs, Run):
        runs = [runs]
    items: list[dict] = []
    kept: list[Run] = []
    for entry in runs:
        extra: dict = {}
        if isinstance(entry, tuple):
            entry, extra = entry
        elif isinstance(entry, Mapping):
            extra = {k: v for k, v in entry.items() if k != "run"}
            entry = entry["run"]
        if not isinstance(entry, Run):
            raise TypeError(f"expected a Run, not {type(entry).__name__}")
        if engine is None:
            engine = entry.engine
        if entry.engine is not engine:
            raise errors.Refused("these runs are open in different engines", "Open them with the same Engine().")
        entry._open_check()
        item = {"id": entry.id, "file": entry.file, "sha256": entry.sha256}
        if entry.sample:
            item["sample"] = entry.sample
        item.update({k: v for k, v in extra.items() if v is not None})
        items.append(item)
        kept.append(entry)
    return engine or default(), items, kept


class Results:
    """What processing a sequence gave: ``peaks``, ``amounts``, ``curves`` and ``problems``.

    ``raw`` is the whole reply of the engine.
    """

    def __init__(self, raw: dict, items: Sequence[Mapping[str, Any]], unit: str = "", kind: str = "linear") -> None:
        self.raw = raw
        self.unit = unit
        #: The curve the method asked for; the newer kinds say so in each fit as well.
        self.kind = kind
        self._items = {i["id"]: i for i in items}
        self.problems: list[str] = [_words(p) for p in raw.get("problems") or []]
        self.passed: int = raw.get("passed", 0)
        self.failed: int = raw.get("failed", 0)
        self.not_tested: int = raw.get("not_tested", 0)
        self.untested: list = raw.get("untested") or []

    def _about(self, run: Mapping[str, Any]) -> dict:
        item = self._items.get(run.get("id"), {})
        return {"run": run.get("id"), "file": run.get("file"), "sample": run.get("sample"), "role": run.get("role"),
                "signal": item.get("signal", 0)}

    def _table(self, rows: list[dict], columns: list[str]) -> Any:
        # A problem belongs in the table too, where a row could be read on its own.
        if self.problems:
            columns = columns + ["problems"]
            text = _words(self.problems)
            rows = [dict(r, problems=text) for r in rows] or [{"problems": text}]
        return table(rows, columns, {"problems": self.problems, "unit": self.unit, "failed": self.failed})

    @property
    def peaks(self) -> Any:
        """Every peak of every run, as a table."""
        rows = []
        for run in self.raw.get("runs") or []:
            named = {a["peak"]: a["compound"] for a in run.get("amounts") or [] if a.get("peak") is not None}
            for i, peak in enumerate(run.get("peaks") or []):
                row = dict(peak, **self._about(run), compound=named.get(i))
                row["warnings"] = _words(peak.get("warnings"))
                rows.append(row)
        return self._table(rows, PEAK_COLUMNS)

    @property
    def amounts(self) -> Any:
        """Every amount of every compound in every run, as a table."""
        rows = []
        for run in self.raw.get("runs") or []:
            peaks = run.get("peaks") or []
            for a in run.get("amounts") or []:
                k = a.get("peak")
                peak = peaks[k] if k is not None and k < len(peaks) else {}
                flags, note = _words(a.get("flags")), a.get("note") or ""
                rows.append(dict(a, **self._about(run), unit=self.unit, retention_min=peak.get("retention_min"),
                                 area=peak.get("area"), flags=flags, note=note,
                                 flagged=bool(flags or note or a.get("amount") is None)))
        return self._table(rows, AMOUNT_COLUMNS)

    @property
    def curves(self) -> Any:
        """The calibration curve of every compound, as a table: how many standards it used, how
        well it fits, its range, detection limits and ``coefficients`` (constant first). The newer
        curve kinds also give ``curve`` and ``equation``; point to point has no coefficients. Every
        standard's own point is in ``raw["curves"]``.
        """
        rows = [_curve(c) for c in self.raw.get("curves") or []]
        for row in rows:
            row["curve"] = row["curve"] or self.kind
        return self._table(rows, CURVE_COLUMNS)

    def __repr__(self) -> str:
        runs = self.raw.get("runs") or []
        lines = [f"<Results: {len(runs)} runs, {sum(len(r.get('peaks') or []) for r in runs)} peaks, "
                 f"{self.passed} checks passed, {self.failed} failed, {self.not_tested} not tested>"]
        lines += [f"  ! {p}" for p in self.problems]
        lines += [f"  ! not tested: {_words(u)}" for u in self.untested]
        for run in runs:
            lines += [f"  ! {run.get('file')}: {n}" for n in run.get("notes") or []]
            for a in run.get("amounts") or []:
                if a.get("flags") or a.get("note"):
                    lines.append(f"  ! {run.get('file')}, {a.get('compound')}: {_words([a.get('note'), *a.get('flags', [])])}")
            for c in run.get("checks") or []:
                if isinstance(c, dict) and (c.get("passed") is False or c.get("pass") is False):
                    lines.append(f"  ! {run.get('file')}: failed {_words(c)}")
        return "\n".join(lines[:40] + ([f"  and {len(lines) - 40} more lines"] if len(lines) > 40 else []))


def process(runs: Any, method: Mapping[str, Any] | None = None, *, compounds: Any = None,
            integration: Mapping[str, Any] | None = None, calibration: Mapping[str, Any] | None = None,
            void_min: float | None = None, saved: bool = False, engine: Engine | None = None) -> Results:
    """Finds peaks, names compounds and works out amounts for a sequence of runs.

    ``runs`` holds runs, or pairs of a run and what is known of it: ``role`` ("standard", "check",
    "blank" or "unknown"), ``amount``, ``signal``, ``dilution``, ``edits`` and the rest of the
    engine's item.
    """
    engine, items, kept = _items(runs, engine)
    wanted = method_of(method, compounds, integration, calibration, void_min)
    raw = engine.call("process", {"method": wanted, "runs": items, "saved": saved})
    by_id = {item["id"]: item for item in items}
    for run in raw.get("runs") or []:
        which = by_id.get(run.get("id"), {}).get("signal", 0)
        for held in kept:
            if held.id == run.get("id") and isinstance(which, int):
                held._found[which] = run.get("peaks") or []
    asked = wanted.get("calibration") or {}
    return Results(raw, items, asked.get("unit", ""), asked.get("curve") or "linear")


class Files:
    """Files the engine wrote, as names and bytes. ``save`` puts them in a folder."""

    def __init__(self, reply: dict) -> None:
        self.files: dict[str, bytes] = {f["name"]: base64.b64decode(f["data"]) for f in reply["files"]}
        self.notes: list[str] = reply.get("notes") or []

    def __len__(self) -> int:
        return len(self.files)

    def __getitem__(self, name: str) -> bytes:
        return self.files[name]

    def save(self, folder: str | os.PathLike = ".", *, replace: bool = False) -> list[Path]:
        """Writes the files into ``folder``. A file already there is kept unless ``replace`` is set."""
        out = []
        base = Path(folder)
        base.mkdir(parents=True, exist_ok=True)
        for name, data in self.files.items():
            path = base / Path(name).name
            with open(path, "wb" if replace else "xb") as f:
                f.write(data)
            out.append(path)
        return out

    def __repr__(self) -> str:
        lines = [f"<Files: {', '.join(self.files) or 'none'}>"]
        lines += [f"  ! {n}" for n in self.notes]
        return "\n".join(lines)


def export(runs: Any, kind: str = "csv", method: Mapping[str, Any] | None = None, *, engine: Engine | None = None,
           **more: Any) -> Files:
    """Writes a sequence out: ``kind`` is "csv", "xlsx" or "aia" (AIA/ANDI, ``.cdf``)."""
    engine, items, _ = _items(runs, engine)
    params = {"kind": kind, "method": method_of(method), "runs": items, "saved": False, **more}
    return Files(engine.call("export", params))


class Figure:
    """A figure as SVG. Shows itself in a notebook."""

    def __init__(self, reply: dict) -> None:
        self.svg: str = reply["svg"]
        self.axis = reply.get("axis")
        self.units = reply.get("units")
        self.vertical = reply.get("vertical")

    def save(self, path: str | os.PathLike, *, replace: bool = False) -> Path:
        """Writes the drawing to ``path`` and returns it."""
        out = Path(path)
        with open(out, "w" if replace else "x", encoding="utf-8") as f:
            f.write(self.svg)
        return out

    def __repr__(self) -> str:
        return f"<Figure: {len(self.svg)} characters of SVG, {self.units or 'no unit'} against {self.axis or 'min'}>"

    def _repr_svg_(self) -> str:
        return self.svg


def figure(traces: Any, *, engine: Engine | None = None, **options: Any) -> Figure:
    """A figure of one or more traces, ready for a report.

    ``traces`` holds runs, or pairs of a run and a signal number or name. ``options`` are the
    engine's: ``title``, ``from_`` and ``to`` in minutes, ``vertical`` (two limits), ``offset``,
    ``inset``.

    >>> rows = "".join(f"{i / 100},{1 + (20 <= i < 30)}\\n" for i in range(40))
    >>> run = Engine().open(("time,signal\\n" + rows).encode(), name="a.csv")
    >>> figure([run], title="A").svg.startswith("<svg")
    True
    """
    from .run import Run

    if isinstance(traces, Run):
        traces = [traces]
    picked = []
    for entry in traces:
        run, signal = entry if isinstance(entry, tuple) else (entry, 0)
        if engine is None:
            engine = run.engine
        if run.engine is not engine:
            raise errors.Refused("these runs are open in different engines", "Open them with the same Engine().")
        run._open_check()
        picked.append({"id": run.id, "signal": signal})
    if "from_" in options:
        options["from"] = options.pop("from_")
    return Figure((engine or default()).call("figure", {"runs": picked, **options}))


class Report:
    """A printed report as one HTML page. Shows itself in a notebook."""

    def __init__(self, reply: dict) -> None:
        self.html: str = reply["html"]

    def save(self, path: str | os.PathLike, *, replace: bool = False) -> Path:
        """Writes the report to ``path`` and returns it."""
        out = Path(path)
        with open(out, "w" if replace else "x", encoding="utf-8") as f:
            f.write(self.html)
        return out

    def __repr__(self) -> str:
        return f"<Report: {len(self.html)} characters of HTML>"

    def _repr_html_(self) -> str:
        return self.html


def print_report(runs: Any, method: Mapping[str, Any] | None = None, *, engine: Engine | None = None, **options: Any) -> Report:
    """A report of a sequence, ready to print. ``options`` are the engine's: ``title``,
    ``columns``, ``sections`` ("peaks", "curves", "repeats", "charts", "method").
    """
    engine, items, _ = _items(runs, engine)
    return Report(engine.call("print_report", {"method": method_of(method), "runs": items, **options}))


def project(runs: Iterable[Any], method: Mapping[str, Any] | None = None, trail: Sequence[dict] = ()) -> dict:
    """The parts of a project that ``seal`` and ``verify`` read, from open runs.

    >>> rows = "".join(f"{i / 100},{1 + (20 <= i < 30)}\\n" for i in range(40))
    >>> run = Engine().open(("time,signal\\n" + rows).encode(), name="a.csv")
    >>> p = project([run])
    >>> p["runs"][0]["file"], len(Engine().seal(p))
    ('a.csv', 64)
    """
    _, items, _ = _items(list(runs), None)
    for item in items:
        del item["id"]
    return {"method": method_of(method), "runs": items, "trail": list(trail)}

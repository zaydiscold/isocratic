"""Isocratic: chromatography from Python, on the same engine as the program.

>>> import isocratic
>>> rows = "".join(f"{i / 100},{1 + (20 <= i < 30)}\\n" for i in range(40))
>>> run = isocratic.open(("time,signal\\n" + rows).encode(), name="a.csv")
>>> run.signals[0].values[18:22].tolist()
[1.0, 1.0, 2.0, 2.0]
"""

from __future__ import annotations

from typing import Any, Mapping

from . import errors
from .engine import Engine, Verdict, default
from .errors import EngineBusy, EngineCrashed, IsocraticError, NotPorted, Refused
from .results import Figure, Files, Report, Results, export, figure, print_report, process, project
from .run import Demo, Run, Signal, Spectra
from .answer import Answer
from .tables import Table

__version__ = "2.0.0.dev0"

__all__ = [
    "Engine", "Run", "Signal", "Spectra", "Demo", "Results", "Files", "Figure", "Report", "Table", "Verdict",
    "IsocraticError", "Refused", "NotPorted", "EngineCrashed", "EngineBusy",
    "open", "open_all", "inside", "demo", "call", "process", "export", "figure", "print_report", "project",
    "seal", "verify", "record", "defaults", "version", "default", "pack_folder", "Answer",
    "plan", "sep", "split", "studies", "stats", "windows", "errors",
]


def open(source: Any, **options: Any) -> Run:  # noqa: A001
    """Opens a chromatogram in the shared engine. See ``Engine.open``."""
    return default().open(source, **options)


def open_all(source: Any, **options: Any) -> list[Run]:
    """Opens every injection a file holds, in order. A file with one run gives a list of one."""
    engine = options.pop("engine", None) or default()
    held = engine.inside(source)
    if not held:
        return [engine.open(source, **options)]
    return [engine.open(source, injection=i["number"], **options) for i in held if not i["empty"]]


def inside(source: Any) -> list[dict] | None:
    """The injections a file holds, or None when it holds one run."""
    return default().inside(source)


def demo() -> Demo:
    """The runs of the demo and their method."""
    return default().demo()


def call(operation: str, params: Any = None, data: bytes = b"") -> Any:
    """Any operation of the engine by name: ``isocratic.call("version")``.

    >>> call("version")
    {'version': '2.0.0'}
    """
    return default().call(operation, params, data)


def seal(project: Mapping[str, Any]) -> str:
    """One fingerprint over everything in a project that can change a result."""
    return default().seal(project)


def verify(project: Mapping[str, Any]) -> Verdict:
    """Checks a project's audit trail, and that nothing sealed in it was changed."""
    return default().verify(project)


def record(entry: Mapping[str, Any], previous: str = "") -> dict:
    """Adds an entry to an audit trail."""
    return default().record(entry, previous)


def defaults() -> dict:
    """The method the engine starts from."""
    return default().defaults()


def pack_folder(folder: Any) -> bytes:
    """A Waters MassLynx ``.raw`` folder as one file. See ``Engine.pack_folder``."""
    return default().pack_folder(folder)


def version() -> str:
    """The version of the engine."""
    return default().version()


from . import plan, sep, split, stats, studies, windows  # noqa: E402  (they use the module functions above)

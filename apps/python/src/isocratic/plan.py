"""Method development. docs/methods.md gives each question's shape; these functions build it.

>>> t = transfer(
...     method={"flow_ml_min": 1.0, "program": [[0, 5], [20, 95]], "injection_ul": 10, "dead_min": 1.55},
...     from_={"length_mm": 150, "id_mm": 4.6, "particle_um": 5, "dwell_ml": 1.1},
...     to={"length_mm": 100, "id_mm": 2.1, "particle_um": 5, "dwell_ml": 0.35})
>>> round(t["method"]["flow_ml_min"], 3)
0.208
"""

from __future__ import annotations

from typing import Any, Mapping, Sequence

from .answer import Answer
from .engine import default


def _answer(op: str, params: dict) -> Answer:
    return Answer(default().call(op, params), op)


def _ask(op: str, **params: Any) -> Answer:
    return _answer(op, {k: v for k, v in params.items() if v is not None})


def plan(params: Mapping[str, Any]) -> Answer:
    """The gradient planner of Isocratic 1.0 (``plan``)."""
    return _answer("plan", dict(params))


def match(params: Mapping[str, Any]) -> Answer:
    """Which peak is which between two planning runs, as 1.0 does it (``plan_match``)."""
    return _answer("plan_match", dict(params))


def demo() -> Answer:
    """The planner's demo (``plan_demo``).

    >>> sorted(demo())
    ['dead_min', 'dwell_min', 'runs']
    """
    return _answer("plan_demo", {})


def transfer(method: Mapping[str, Any], from_: Mapping[str, Any], to: Mapping[str, Any], *,
             flow_ml_min: float | None = None, peaks: Sequence[Mapping[str, Any]] | None = None) -> Answer:
    """The same method on another column, flow or instrument."""
    return _ask("plan_transfer", method=dict(method), **{"from": dict(from_)}, to=dict(to), flow_ml_min=flow_ml_min,
                peaks=peaks)


def at(study: Mapping[str, Any], at: Mapping[str, Any] | None = None) -> Answer:
    """What one condition would give, from what the runs showed."""
    return _ask("plan_at", study=dict(study), at=at)


def map(study: Mapping[str, Any], axes: Sequence[Mapping[str, Any]], at: Mapping[str, Any] | None = None) -> Answer:  # noqa: A001
    """A map over one to three settings."""
    return _ask("plan_map", study=dict(study), axes=list(axes), at=at)


def robust(study: Mapping[str, Any], tolerances: Mapping[str, float], at: Mapping[str, Any] | None = None) -> Answer:
    """Whether the chosen setting is still good when every setting is off by its tolerance."""
    return _ask("plan_robust", study=dict(study), tolerances=dict(tolerances), at=at)


def columns(columns: Sequence[Mapping[str, Any]], axes: Sequence[Mapping[str, Any]], at: Mapping[str, Any] | None = None,
            goal: float | None = None) -> Answer:
    """The same compounds on several columns: ``columns`` holds ``{"name", "study"}``."""
    return _ask("plan_columns", columns=list(columns), axes=list(axes), at=at, goal=goal)


def next(**params: Any) -> Answer:  # noqa: A001
    """Which run to make next, or how to start when there are none."""
    return _ask("plan_next", **params)


def budget(params: Mapping[str, Any]) -> Answer:
    """Solvent and time a sequence will take."""
    return _answer("plan_budget", dict(params))

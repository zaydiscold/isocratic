"""Several runs set against each other, and how far a number can be trusted.

Runs are given as ``process`` takes them: open ``Run`` objects, ``(run, {"role": ..., ...})``
pairs, or a ``Demo``. Every answer is an ``Answer``: a dict under the engine's names, with
``table(...)`` for its lists.

>>> demo = isocratic.demo()
>>> first, second = demo.items[1][0], demo.items[2][0]
>>> answer = compare_two(first, second, demo.method)
>>> answer["reference"]["count"], len(answer.table("peaks"))
(4, 4)
>>> answer["verdict"]
'No difference found in 4 peaks.'
"""

from __future__ import annotations

from typing import Any, Iterable, Mapping

import isocratic

from .answer import Answer
from .engine import Engine, default
from .results import _items
from .run import Demo, Run


def _runs(runs: Any, engine: Engine | None) -> tuple[Engine, list[dict]]:
    """The engine and its items for these runs."""
    if isinstance(runs, Demo):
        runs = [(run, {"role": role, "amount": amount}) for run, role, amount in runs.items]
    engine, items, _ = _items(runs, engine)
    return engine, items


def _ask(engine: Engine, operation: str, **given: Any) -> Answer:
    return Answer(engine.call(operation, {k: v for k, v in given.items() if v is not None}), operation)


def _method(method: Mapping[str, Any] | None) -> dict | None:
    return None if method is None else dict(method)


def line_up(runs: Any, method: Mapping[str, Any] | None = None, *, stretch: bool | None = None,
            reference: Iterable[Run] | None = None, reach_min: float | None = None,
            engine: Engine | None = None) -> Answer:
    """Lays many runs over each other and says which of them differ (``together``).

    ``reference`` names the runs that count as usual; without it the engine takes the majority.
    """
    engine, items = _runs(runs, engine)
    chosen = None if reference is None else [run.id for run in reference]
    return _ask(engine, "together", runs=items, method=_method(method), stretch=stretch, reference=chosen,
                reach_min=reach_min)


def line_up_examples() -> list[tuple[str, bytes]]:
    """Thirty example files to try ``line_up`` on, as names and their bytes (``thirty``)."""
    return [(f["name"], f["text"].encode()) for f in default().call("thirty")]


def compare_two(reference: Run, other: Run, method: Mapping[str, Any] | None = None, *,
                over_percent: float | None = None, line_up: bool | None = None, same_size: bool | None = None,
                traces: bool | None = None, engine: Engine | None = None) -> Answer:
    """What differs between two runs: the first is the reference (``two``). ``table("peaks")``."""
    engine, items = _runs([reference, other], engine)
    return _ask(engine, "two", runs=items, method=_method(method), over_percent=over_percent, line_up=line_up,
                same_size=same_size, traces=traces)


def two_run_examples() -> list[dict]:
    """The pairs of example runs that come with the engine (``two_demos``)."""
    return default().call("two_demos")


def two_run_example(name: str | None = None) -> Answer:
    """One pair of example runs with its compounds (``two_demo``). ``["runs"]`` holds each file's
    ``name`` and ``text``.
    """
    return _ask(default(), "two_demo", name=name)


def steady(runs: Any, method: Mapping[str, Any] | None = None, *, only: Iterable[Run] | None = None,
           engine: Engine | None = None) -> Answer:
    """One word for each peak on whether its number holds when the peak is measured in other
    reasonable ways (``steady``). ``table("runs.peaks")``.
    """
    engine, items = _runs(runs, engine)
    chosen = None if only is None else [run.id for run in only]
    return _ask(engine, "steady", runs=items, method=_method(method), only=chosen)


def explain(run: Run, runs: Any, method: Mapping[str, Any] | None = None, *, compound: str | None = None,
            peak: int | None = None, moves: bool | None = None, points: bool | None = None,
            engine: Engine | None = None) -> Answer:
    """How one number was worked out, step by step, and what would move it (``explain``).

    ``run`` must be one of ``runs``. Name a ``compound``, or a ``peak`` by its place in the run.
    """
    engine, items = _runs(runs, engine or run.engine)
    if compound is None and peak is None:
        raise isocratic.Refused("which compound, or which peak?", "Pass compound= or peak=.")
    return _ask(engine, "explain", runs=items, method=_method(method), run=run.id, compound=compound, peak=peak,
                moves=moves, points=points)

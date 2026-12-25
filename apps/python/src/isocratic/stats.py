"""Four calculations Isocratic 2 adds: intervals on amounts, spike recovery, chiral excess and
ion balance. docs/inside/numbers.md, section D, gives each rule and what it was checked against.

>>> a = interval([[1, 10], [2, 20.5], [3, 29.9]], response=15)
>>> round(a["amount"], 3), round(a["low"], 3), round(a["high"], 3)
(1.489, 0.93, 2.186)
>>> recovery(1.0, [{"found": 6.0, "added": 5.0}])["spikes"][0]["recovery_percent"]
100.0
>>> chiral({"name": "R", "area": 98.0}, {"name": "S", "area": 2.0})["excess_percent"]
96.0
"""

from __future__ import annotations

from typing import Any, Mapping, Sequence

from .answer import Answer
from .engine import Engine, default
from .results import _items
from .run import Demo


def _ask(engine: Engine | None, operation: str, runs: Any, method: Mapping[str, Any] | None, **given: Any) -> Answer:
    params = {k: v for k, v in given.items() if v is not None}
    if runs is not None:
        if isinstance(runs, Demo):
            method = runs.method if method is None else method
            runs = [(run, {"role": role, "amount": amount}) for run, role, amount in runs.items]
        engine, items, _ = _items(runs, engine)
        params["runs"] = items
    if method is not None:
        params["method"] = dict(method)
    return Answer((engine or default()).call(operation, params), operation)


def interval(points: Sequence[Sequence[float]], *, response: float | None = None, amount: float | None = None,
             curve: str | None = None, weight: str | None = None, zero: bool | None = None,
             repeats: int | None = None, level: float | None = None, scale: float | None = None) -> Answer:
    """The amount of one reading with its prediction interval, from the calibration ``points``
    (amount, response). Give the ``response`` read, or the ``amount`` it gave.
    """
    return _ask(None, "interval", None, None, points=[list(p) for p in points], response=response, amount=amount,
                curve=curve, weight=weight, zero=zero, repeats=repeats, level=level, scale=scale)


def intervals(runs: Any, method: Mapping[str, Any] | None = None, *, level: float | None = None,
              engine: Engine | None = None) -> Answer:
    """The interval of every amount in a processed sequence. ``table("runs.intervals")``."""
    return _ask(engine, "intervals", runs, method, level=level)


def recovery(parent: Any, spikes: Sequence[Mapping[str, Any]], *, duplicate: Any = None, on: str | None = None,
             limits: Mapping[str, Any] | None = None, runs: Any = None, method: Mapping[str, Any] | None = None,
             engine: Engine | None = None) -> Answer:
    """Matrix spike recoveries, the difference between two, and a duplicate of the parent.

    Each spike has ``found`` and ``added``, or ``volumes`` with ``sample``, ``spike`` and ``stock``.
    """
    return _ask(engine, "recovery", runs, method, parent=parent, spikes=[dict(s) for s in spikes],
                duplicate=duplicate, on=on, limits=None if limits is None else dict(limits))


def chiral(first: Mapping[str, Any], second: Mapping[str, Any], *, runs: Any = None,
           method: Mapping[str, Any] | None = None, engine: Engine | None = None) -> Answer:
    """The minor fraction and the excess of a named pair. Each has ``name``, ``area`` (or ``run``)
    and, if known, a response ``factor``.
    """
    return _ask(engine, "chiral", runs, method, first=dict(first), second=dict(second))


def balance(ions: Sequence[Mapping[str, Any]], *, limit: float | None = None, cations: Any = None,
            anions: Any = None, runs: Any = None, method: Mapping[str, Any] | None = None,
            engine: Engine | None = None) -> Answer:
    """The ion balance of a water. Each ion has ``name``, ``amount`` and ``charge``, and ``mass``
    and ``unit`` as they apply. ``cations`` and ``anions`` name the runs the amounts come from.
    """
    return _ask(engine, "balance", runs, method, ions=[dict(i) for i in ions], limit=limit,
                cations=getattr(cations, "id", cations), anions=getattr(anions, "id", anions))

"""Other separations: size exclusion, simulated distillation, retention indices and fraction
collecting. docs/inside/separations.md gives each question's shape.

>>> r = index(kind="programmed",
...           alkanes=[{"carbon": 8, "at_min": 2.1}, {"carbon": 9, "at_min": 3.0}, {"carbon": 10, "at_min": 3.9}],
...           peaks=[{"name": "limonene", "at_min": 3.6}, {"name": "late", "at_min": 5}])
>>> round(r["peaks"][0]["index"], 1), r["peaks"][1]["index"]
(966.7, None)
"""

from __future__ import annotations

from typing import Any

from .answer import Answer
from .engine import default


def _answer(op: str, params: dict) -> Answer:
    return Answer(default().call(op, params), op)


def _ask(op: str, params: dict) -> Answer:
    return _answer(op, {k: v for k, v in params.items() if v is not None})


def calibration(**params: Any) -> Answer:
    """A size exclusion calibration from ``standards``, straight and cubic (``sep_calibration``)."""
    return _ask("sep_calibration", params)


def sec(**params: Any) -> Answer:
    """Molar mass averages from a ``trace`` or ``slices`` (``sep_sec``).

    >>> r = sec(curve="line", standards=[{"name": "a", "m": 1000000, "at_min": 9}, {"name": "b", "m": 2000, "at_min": 15.2}],
    ...         slices=[[11.0, 1.0], [12.0, 2.0], [13.0, 1.0]])
    >>> r["mn"] < r["mw"] < r["mz"]
    True
    """
    return _ask("sep_sec", params)


def distillation(**params: Any) -> Answer:
    """Boiling points by percent off (``sep_distillation``)."""
    return _ask("sep_distillation", params)


def index(**params: Any) -> Answer:
    """Retention indices on an alkane ladder (``sep_index``)."""
    return _ask("sep_index", params)


def fractions(**params: Any) -> Answer:
    """What is in each tube of a fraction collector (``sep_fractions``)."""
    return _ask("sep_fractions", params)


def pool(**params: Any) -> Answer:
    """Which tubes to put together, with purity and recovery (``sep_pool``).

    >>> r = pool(tubes=[{"name": "7", "amounts": {"product": 12, "impurity": 3}},
    ...                 {"name": "8", "amounts": {"product": 40, "impurity": 0.2}},
    ...                 {"name": "9", "amounts": {"product": 18, "impurity": 2}}],
    ...          target="product", purity_percent=95)
    >>> r["tubes"], round(r["target_purity_percent"], 1)
    (['8', '9'], 96.3)
    """
    return _ask("sep_pool", params)

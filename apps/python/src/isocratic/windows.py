"""Named time ranges, rules that edit peaks, and retention time correction. docs/inside/windows.md gives
every setting and what each number means.

>>> a = measure([0, 1, 2, 3, 4], [0, 2, 2, 2, 0], [{"name": "total", "start_min": 0, "end_min": 4, "baseline": "straight"}])
>>> a["windows"][0]["whole_area"]
360.0
>>> correct_times([[1, 2], [3, 5], [7, 7]], [2, 5])["old_new_min"]
[[2.0, 3.5], [5.0, 6.0]]
"""

from __future__ import annotations

from typing import Any, Mapping, Sequence

from .answer import Answer
from .engine import default


def _ask(operation: str, **given: Any) -> Answer:
    return Answer(default().call(operation, {k: v for k, v in given.items() if v is not None}), operation)


def measure(times: Any, values: Any, windows: Sequence[Mapping[str, Any]], *,
            peaks: Sequence[Mapping[str, Any]] = (), markers: Mapping[str, int] | None = None) -> Answer:
    """Areas of named time ranges of one trace (``windows``). ``table("windows")``."""
    return _ask("windows", times=times, values=values, windows=[dict(w) for w in windows],
                peaks=[dict(p) for p in peaks], markers=None if markers is None else dict(markers))


def preview_rules(rules: Sequence[Mapping[str, Any]], runs: Sequence[Mapping[str, Any]]) -> Answer:
    """What a list of rules would do to each run, without doing it (``window_rules``). Each run has
    ``name``, ``times``, ``values`` and ``peaks``.
    """
    return _ask("window_rules", rules=[dict(r) for r in rules], runs=[dict(r) for r in runs])


def apply_rules(rules: Sequence[Mapping[str, Any]], runs: Sequence[Mapping[str, Any]]) -> Answer:
    """The same, with the edits to give ``process`` and the record for the audit trail."""
    return _ask("apply_rules", rules=[dict(r) for r in rules], runs=[dict(r) for r in runs])


def correct_times(references: Sequence[Sequence[float]], times: Any) -> Answer:
    """Maps ``times`` through reference pairs of (time in this run, time it should be)."""
    return _ask("correct_times", references=[list(r) for r in references], times=times)

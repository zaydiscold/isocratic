"""A reply of the engine that stays a dict and can also be read as a table.

>>> a = Answer({"runs": [{"id": 1, "peaks": [{"area": 2.0}, {"area": 3.0}]}], "warnings": ["look"]}, "steady")
>>> len(a.table("runs.peaks"))
2
>>> a
<Answer of steady: runs (1), warnings (1)>
  ! look
"""

from __future__ import annotations

from typing import Any, Mapping, Sequence

from .tables import table

# Where the engine says that something needs a person.
_SAYS = ("warnings", "problems", "notes", "why", "verdict", "advice")


class Answer(dict):
    """What one operation answered, under the engine's own names.

    It is a dict, so ``answer["peaks"]`` works. ``table`` makes a DataFrame (or a ``Table``) of one
    of its lists, and its repr shows every warning and verdict in it.
    """

    def __init__(self, data: Mapping[str, Any], operation: str = "") -> None:
        super().__init__(data)
        self.operation = operation

    def table(self, path: str, columns: Sequence[str] | None = None) -> Any:
        """The list at ``path`` as rows. A dotted path goes through lists: ``"runs.peaks"`` gives
        every peak of every run, each with the ``id``, ``name`` or ``sample`` of its run.
        """
        rows: list[dict] = [dict(self)]
        for depth, key in enumerate(path.split(".")):
            found: list[dict] = []
            for row in rows:
                if key not in row:
                    raise KeyError(f"there is no {key!r} here; the keys are {', '.join(map(str, row))}")
                carried = {f"run_{k}": row[k] for k in ("id", "name", "sample") if depth and k in row}
                value = row[key]
                for item in value if isinstance(value, list) else [value]:
                    found.append({**carried, **(item if isinstance(item, dict) else {key: item})})
            rows = found
        if columns is None:
            columns = list(dict.fromkeys(k for row in rows for k in row))
        said = self.said
        return table(rows, columns, {"problems": said} if said else {})

    @property
    def said(self) -> list[str]:
        """Every warning, note and verdict at the top of the reply."""
        out: list[str] = []
        for key in _SAYS:
            value = self.get(key)
            if isinstance(value, str) and value:
                out.append(value)
            elif isinstance(value, list):
                out += [v for v in value if isinstance(v, str)]
        return out

    def __repr__(self) -> str:
        parts = []
        for key, value in self.items():
            if key in _SAYS:
                if isinstance(value, list) and value:
                    parts.append(f"{key} ({len(value)})")
            elif isinstance(value, list):
                parts.append(f"{key} ({len(value)})")
            elif isinstance(value, dict):
                parts.append(f"{key} {{...}}")
            elif isinstance(value, float):
                parts.append(f"{key}={value:.6g}")
            elif value is not None and len(str(value)) <= 40:
                parts.append(f"{key}={value!r}")
            elif value is not None:
                parts.append(key)
        head = f"<Answer of {self.operation}: {', '.join(parts)}>"
        return "\n".join([head, *(f"  ! {text}" for text in self.said[:8])])

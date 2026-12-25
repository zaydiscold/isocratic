"""Tables: a pandas DataFrame when pandas is installed, and a small table of the same shape when not."""

from __future__ import annotations

import html
import importlib.util
from typing import Any, Iterator, Mapping, Sequence

from . import arrays
from .arrays import Array


_pandas: bool | None = None


def has_pandas() -> bool:
    global _pandas
    if _pandas is None:
        _pandas = importlib.util.find_spec("pandas") is not None
    return _pandas


class Table:
    """Rows and named columns. ``table["area"]`` is a column as an array, ``table.rows`` the rows.

    ``attrs`` holds what is true of the whole table, such as the problems of a sequence.

    >>> t = Table([{"name": "A", "area": 1.5}, {"name": "B", "area": None}], ["name", "area"])
    >>> len(t)
    2
    >>> t["area"].tolist()
    [1.5, nan]
    >>> print(t)
    name  area
    A      1.5
    B        -
    """

    def __init__(self, rows: Sequence[Mapping[str, Any]], columns: Sequence[str], attrs: Mapping[str, Any] | None = None) -> None:
        self.columns = list(columns)
        self.rows = [{c: r.get(c) for c in self.columns} for r in rows]
        self.attrs = dict(attrs or {})

    def __len__(self) -> int:
        return len(self.rows)

    def __iter__(self) -> Iterator[dict]:
        return iter(self.rows)

    def __getitem__(self, column: str) -> Array:
        if column not in self.columns:
            raise KeyError(column)
        return arrays.column([r[column] for r in self.rows])

    def to_dict(self) -> dict[str, list]:
        """Columns by name, each a list."""
        return {c: [r[c] for r in self.rows] for c in self.columns}

    def to_pandas(self) -> Any:
        """The same rows as a pandas DataFrame, which needs pandas installed."""
        import pandas as pd  # type: ignore[import-untyped]

        frame = pd.DataFrame(self.rows, columns=self.columns)
        frame.attrs.update(self.attrs)
        return frame

    def _cells(self) -> list[list[str]]:
        return [[_show(r[c]) for c in self.columns] for r in self.rows]

    def __repr__(self) -> str:
        cells = self._cells()
        widths = [max([len(c)] + [len(row[i]) for row in cells]) for i, c in enumerate(self.columns)]
        numbers = [all(isinstance(r[c], (int, float)) or r[c] is None for r in self.rows) for c in self.columns]

        def line(items: list[str]) -> str:
            return "  ".join(x.rjust(w) if n else x.ljust(w) for x, w, n in zip(items, widths, numbers)).rstrip()

        out = [line(self.columns)] + [line(row) for row in cells]
        if not cells:
            out.append("(no rows)")
        out += [f"! {p}" for p in self.attrs.get("problems", [])]
        return "\n".join(out)

    def _repr_html_(self) -> str:
        head = "".join(f"<th>{html.escape(c)}</th>" for c in self.columns)
        body = "".join("<tr>" + "".join(f"<td>{html.escape(x)}</td>" for x in row) + "</tr>" for row in self._cells())
        problems = "".join(f"<p><b>{html.escape(str(p))}</b></p>" for p in self.attrs.get("problems", []))
        return f"<table><thead><tr>{head}</tr></thead><tbody>{body}</tbody></table>{problems}"


def _show(v: Any) -> str:
    if v is None:
        return "-"
    if isinstance(v, float):
        return f"{v:.6g}"
    return str(v)


def table(rows: Sequence[Mapping[str, Any]], columns: Sequence[str], attrs: Mapping[str, Any] | None = None) -> Any:
    """A DataFrame if pandas is there, and a ``Table`` if not."""
    t = Table(rows, columns, attrs)
    return t.to_pandas() if has_pandas() else t

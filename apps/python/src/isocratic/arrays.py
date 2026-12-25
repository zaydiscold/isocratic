"""NumPy arrays when NumPy is installed, and the standard library's when it is not.

With NumPy every array this package gives is a ``numpy.ndarray``. Without it, it is a read-only
``memoryview`` of the same numbers, which indexes, slices, iterates and has ``tolist()``; a table of
spectra is a two-dimensional one, read as ``values[time, wavelength]``. Either way it is read-only.
"""

from __future__ import annotations

import array
import ctypes as C
import math
from typing import Any, Iterable

#: A row of numbers: ``numpy.ndarray`` with NumPy, a ``memoryview`` without.
Array = Any

_UNTRIED = object()
_numpy: Any = _UNTRIED


def numpy() -> Any:
    """NumPy, or None when it is not installed. Imported when first needed, so that importing
    this package does not.
    """
    global _numpy
    if _numpy is _UNTRIED:
        try:
            import numpy as found
        except ImportError:
            found = None  # type: ignore[assignment]
        _numpy = found
    return _numpy


def empty(kind: str, n: int) -> Any:
    """A writable array of ``n`` zeros for the engine to fill. ``kind`` is "d" or "f"."""
    np = numpy()
    if np is not None:
        return np.zeros(n, dtype=kind)
    return array.array(kind, bytes(n * array.array(kind).itemsize))


def pointer(a: Any) -> tuple[C.c_void_p, int]:
    """Where an array from ``empty`` or ``flat`` lies, and how many numbers it holds."""
    if isinstance(a, array.array):
        return C.c_void_p(a.buffer_info()[0]), len(a)
    return C.c_void_p(a.ctypes.data), a.size


def sealed(a: Any, shape: tuple[int, int] | None = None) -> Any:
    """The array as it is handed out: read-only, and in rows and columns when ``shape`` says so."""
    if isinstance(a, array.array):
        view: Any = memoryview(a)
        if shape is not None and len(a) == shape[0] * shape[1] and len(a) > 0:
            view = view.cast("B").cast(a.typecode, list(shape))
        return view.toreadonly()
    if shape is not None and a.size == shape[0] * shape[1]:
        a = a.reshape(shape)
    a.flags.writeable = False
    return a


def of(values: Iterable[float], kind: str = "d") -> Any:
    """A read-only array of these numbers."""
    np = numpy()
    if np is not None:
        return sealed(np.array(list(values), dtype=kind))
    return sealed(array.array(kind, values))


def column(values: list) -> Any:
    """One column of a table: numbers as an array, with nan where there is none."""
    np = numpy()
    if all(v is None or (isinstance(v, (int, float)) and not isinstance(v, bool)) for v in values):
        return of(math.nan if v is None else v for v in values)
    return np.array(values, dtype=object) if np is not None else list(values)


def flat(x: Any) -> tuple[Any, tuple[int, ...]]:
    """Any one or two dimensional numbers as doubles lying in one row, and their shape."""
    np = numpy()
    if np is not None:
        a = np.ascontiguousarray(x, dtype=np.float64)
        return a.ravel(), a.shape
    if isinstance(x, memoryview):
        shape = x.shape or (len(x),)
        x = x.tolist()
    else:
        x = list(x)
        shape = (len(x), len(x[0])) if x and hasattr(x[0], "__len__") else (len(x),)
    if len(shape) == 1:
        return array.array("d", x), shape
    rows = [list(row) for row in x]
    if any(len(row) != shape[1] for row in rows):
        raise ValueError("the rows are not all the same length")
    return array.array("d", (v for row in rows for v in row)), shape

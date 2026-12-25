"""The C library, and the plain calls into it. Nothing here keeps state but the library itself."""

from __future__ import annotations

import ctypes as C
import os
import sys
import threading
from pathlib import Path

ABI = 2

OK, REFUSED, MISSING, GONE, BUSY = 1, 2, 3, 4, 5


def _path() -> Path:
    name = {"darwin": "libisocratic.dylib", "win32": "isocratic.dll"}.get(sys.platform, "libisocratic.so")
    asked = os.environ.get("ISOCRATIC_LIBRARY")
    return Path(asked) if asked else Path(__file__).parent / "_native" / name


def _load() -> C.CDLL:
    path = _path()
    try:
        lib = C.CDLL(str(path))
    except OSError as e:
        raise ImportError(
            f"isocratic could not load its engine at {path}: {e}. "
            "Install a wheel made for this system, or set ISOCRATIC_LIBRARY to a library you built."
        ) from e
    u8s = [C.c_char_p, C.c_size_t]
    f64s = [C.c_void_p, C.c_size_t]
    size = C.POINTER(C.c_uint64)
    h = C.c_uint64
    signatures = {
        "iso_abi": (C.c_uint32, []),
        "iso_new": (C.c_uint64, []),
        "iso_fault": (C.c_int32, [h, C.c_uint64]),
        "iso_free": (C.c_int32, [h]),
        "iso_call": (C.c_int32, [h, *u8s, *u8s, *u8s, size]),
        "iso_open": (C.c_int32, [h, *u8s, *u8s, *u8s, size]),
        "iso_reply": (C.c_int32, [h, C.c_void_p, C.c_size_t]),
        "iso_array": (C.c_int64, [h, C.c_uint64, *f64s]),
        "iso_signal": (C.c_int64, [h, C.c_uint32, C.c_uint64, *f64s]),
        "iso_measured": (C.c_int64, [h, C.c_uint32, C.c_uint64, C.c_uint32, *f64s]),
        "iso_spectra": (C.c_int64, [h, C.c_uint32, *f64s]),
        "iso_axis": (C.c_int64, [h, C.c_uint32, C.c_uint32, *f64s]),
        "iso_split": (C.c_int32, [h, *f64s, *f64s, *f64s, *f64s, *u8s, size]),
        "iso_assay": (C.c_int32, [h, *f64s, *f64s, *f64s, *f64s, *u8s, size]),
        "iso_pair": (C.c_int32, [h, *f64s, *f64s, *f64s, *f64s, C.c_uint64, *u8s, size]),
        "blood_thread_enter": (C.c_int32, []),
        "blood_last_trap_code": (C.c_int32, []),
        "blood_last_trap_msg": (C.c_char_p, []),
    }
    for name, (result, arguments) in signatures.items():
        f = getattr(lib, name)
        f.restype = result
        f.argtypes = arguments
    if lib.iso_abi() != ABI:
        raise ImportError(f"the engine at {path} speaks version {lib.iso_abi()}, and this package {ABI}")
    return lib


lib = _load()

_entered = threading.local()


def enter() -> None:
    """Tells the engine's runtime about this thread, once, so what it uses is given back with it."""
    if not getattr(_entered, "done", False):
        lib.blood_thread_enter()
        _entered.done = True


def trap() -> str | None:
    """The words of the trap that ended the last call on this thread, if one did."""
    if lib.blood_last_trap_code() == 0:
        return None
    text = lib.blood_last_trap_msg()
    return text.decode("utf-8", "replace") if text else "trap"

"""Where the recorded files are, and a few inputs the tests share."""

from __future__ import annotations

import json
import math
import os
from pathlib import Path

import numpy as np
import pytest

import isocratic

#: What 1.0 answered, with its fixes: call by call, and the files the calls were made on.
TAPE = Path(os.environ.get("ISO_TAPE", "recorded")).expanduser()
#: Small real files of several makers.
FIXTURES = Path(__file__).resolve().parents[3] / "tests" / "fixtures"


def trace(rows: int = 40, peak: tuple[int, int] = (20, 30)) -> bytes:
    """A small text table the engine takes: a flat line with a step in it."""
    lines = "".join(f"{i / 100},{1 + (peak[0] <= i < peak[1])}\n" for i in range(rows))
    return ("time,signal\n" + lines).encode()


def gaussian(rows: int = 600, at: float = 2.15, width: float = 0.05, height: float = 50.0) -> bytes:
    """A text table with one Gaussian peak on a flat line, sampled every 0.01 min. Its area in the
    engine's units (signal times seconds) is height * width * sqrt(2 pi) * 60.
    """
    noise = np.random.default_rng(1).normal(0, 0.05, rows)
    lines = "".join(f"{i / 100:.2f},{1 + height * math.exp(-0.5 * ((i / 100 - at) / width) ** 2) + noise[i]:.4f}\n" for i in range(rows))
    return ("time,signal\n" + lines).encode()


def recorded(name_ends: str, *, spectra: bool | None = None) -> tuple[bytes, str]:
    """The bytes and name of a recorded file that opens, by the end of its name."""
    if not TAPE.is_dir():
        pytest.skip("the recorded files are not in this repository")
    for path in sorted(TAPE.glob("*.jsonl")):
        with open(path, encoding="utf-8", errors="replace") as f:
            for line in f:
                if '"op":"open"' not in line or '"ok"' not in line:
                    continue
                try:
                    entry = json.loads(line)
                except ValueError:
                    continue
                name = entry["params"].get("name", "")
                if name.endswith(name_ends) and entry["file"] and (spectra is None or ("spectra" in entry["ok"]) == spectra):
                    return (TAPE / "files" / entry["file"]).read_bytes(), name
    pytest.skip(f"no recorded file ending in {name_ends}")

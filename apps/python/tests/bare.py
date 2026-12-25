"""The package without NumPy or pandas. Prints what it got as JSON, so that the same numbers can be
checked against a run with them. Uses the standard library only.

    python tests/bare.py [--with-numpy]

Without --with-numpy, NumPy and pandas are hidden even if they are installed.
"""

from __future__ import annotations

import json
import math
import random
import sys

if __name__ == "__main__" and "--with-numpy" not in sys.argv:
    sys.modules["numpy"] = None  # type: ignore[assignment]
    sys.modules["pandas"] = None  # type: ignore[assignment]

import isocratic


def rows(values) -> list:
    return [None if isinstance(v, float) and math.isnan(v) else v for v in values]


def main() -> None:
    random.seed(1)
    text = "".join(f"{i / 100:.2f},{1 + 50 * math.exp(-0.5 * ((i / 100 - 2.15) / 0.05) ** 2) + random.gauss(0, 0.05):.4f}\n"
                   for i in range(600))
    run = isocratic.open(("time,signal\n" + text).encode(), name="a.csv")
    peaks = run.peaks()
    signal = run.signals[0]
    demo = isocratic.demo()
    results = demo.process()
    first = demo.runs[1]  # a standard; runs[0] is the blank
    spectra = first.spectra
    start, nm, data = isocratic.split.window(first, 3.8, 4.1, wavelengths=(230.0, 300.0))
    split = isocratic.split.split(start, nm, data)
    added = first.add_bands(230)
    html = run._repr_html_()
    out = {
        "values": rows(signal.values.tolist()[200:230]), "time": signal.time.tolist()[200:230],
        "peaks": {c: rows(list(peaks[c])) for c in ("retention_min", "area", "height")},
        "amounts": rows(list(results.amounts["amount"])),
        "spectra": [len(spectra.time), len(spectra.wavelengths), spectra.values[100, 3].item() if hasattr(spectra.values[100, 3], "item")
                    else spectra.values[100, 3]],
        "at": spectra.at(254).tolist()[470:500], "window": [len(start), len(nm)],
        "areas": split.areas.tolist(), "warning": split.warning, "band": added[0].values.tolist()[100:110],
        "picture": "1 peaks" in html and "<svg" in html,
    }
    assert "numpy" not in sys.modules or sys.modules["numpy"] is not None or type(signal.values) is memoryview
    print(json.dumps(out))


if __name__ == "__main__":
    main()

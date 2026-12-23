"""Checks the word Steady against peaks whose true areas are known.

The runs come from truth.py. The engine gets each one as a file and says, for every peak, Steady,
Moves a little or Hangs on choices. Then the truth is looked up. A result counts as wrong here when
its area is more than 2% off.

    python3 scripts/steady.py [runs] [first run] [--other]

The rule was chosen on runs 3,000,000 to 3,000,119 and 4,000,000 to 4,000,119. The numbers in
docs/steady.md are from runs no one had looked at. Needs numpy and scipy, like truth.py.
"""
import json, os, subprocess, sys, tempfile
from concurrent.futures import ProcessPoolExecutor

import truth

WORDS = {"steady": "Steady", "moves": "Moves a little", "hangs": "Hangs on choices"}


def one(seed):
    kind, t, y, peaks, noise = truth.make(seed)
    f = tempfile.NamedTemporaryFile("w", suffix=".csv", delete=False)
    f.write("Time (min),Signal (mAU)\n" + "\n".join(f"{a:.9g},{b:.9g}" for a, b in zip(t, y)))
    f.close()
    said = json.loads(subprocess.run([truth.TOOL, "explain", f.name, "--json"], capture_output=True, text=True, check=True).stdout)
    os.unlink(f.name)
    left, out = said["runs"][0]["peaks"], []
    for p in peaks:
        near = min(left, key=lambda q: abs(q["retention_min"] - p["top"]), default=None)
        if near is None or abs(near["retention_min"] - p["top"]) >= p["width"] / 2:
            continue
        left.remove(near)
        inside = near.get("low") is not None and near["low"] <= p["area"] <= near["high"]
        out.append((near["steady"], 100 * abs(near["area"] / p["area"] - 1), inside))
    return len(peaks), out


if __name__ == "__main__":
    plain = [a for a in sys.argv[1:] if a.isdigit()]
    runs, first = int(plain[0]) if plain else 200, int(plain[1]) if len(plain) > 1 else 9_000_000
    with ProcessPoolExecutor(int(os.environ.get("JOBS", 2))) as pool:
        got = list(pool.map(one, range(first, first + runs)))
    found = [p for _, part in got for p in part]
    wrong = [p for p in found if p[1] > 2]
    print(f"{sum(n for n, _ in got)} peaks, {len(found)} found, {len(wrong)} of them more than 2% wrong")
    for key, word in WORDS.items():
        mine = [p for p in found if p[0] == key]
        bad = sum(p[1] > 2 for p in mine)
        print(f"{word:17} {len(mine):5} peaks, {100 * len(mine) / len(found):.1f}% of all; {bad} wrong, {100 * bad / max(len(mine), 1):.2f}%")
    print(f"Wrong peaks called Steady: {100 * sum(p[0] == 'steady' for p in wrong) / max(len(wrong), 1):.1f}%")
    print(f"Good peaks not called Steady: {100 * sum(p[0] != 'steady' and p[1] <= 2 for p in found) / (len(found) - len(wrong)):.1f}%")
    print(f"True area between the three answers: {100 * sum(p[2] for p in found) / len(found):.0f}%")

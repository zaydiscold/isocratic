"""Checks the word Steady against peaks whose true areas are known.

The runs come from truth.py. The engine gets each one as a file and says, for every peak, Steady,
Moves a little or Hangs on choices. Then the truth is looked up. A result counts as wrong here when
its area is more than 2% off.

    python3 scripts/steady.py [runs] [first run] [--other]
    python3 scripts/steady.py [sequences] [first] --labels

With --labels it checks the search for a wrong label instead. Each sequence has six standards with
2% of random error from preparing them. In every second one a standard holds 10 to 50% more or less
than it says.

The rule was chosen on runs 3,000,000 to 3,000,119 and 4,000,000 to 4,000,119. The numbers in
docs/steady.md are from runs no one had looked at. Needs numpy and scipy, like truth.py.
"""
import hashlib, json, os, subprocess, sys, tempfile
from concurrent.futures import ProcessPoolExecutor

import numpy as np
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


def sequence(seed):
    """What was wrong, and what the engine said about it."""
    r = np.random.default_rng(seed)
    says = np.array([1, 2.5, 5, 10, 25, 50.0])
    holds = says * (1 + 0.02 * r.standard_normal(6))
    k = int(r.integers(6)) if seed % 2 else None
    off = float(r.uniform(0.1, 0.5) * r.choice([-1, 1])) if seed % 2 else 0.0
    if k is not None:
        holds[k] *= 1 + off
    t = np.arange(1200) / 300
    with tempfile.TemporaryDirectory() as d:
        runs = []
        for i, h in enumerate([*holds, 20.0]):
            y = 2 + 4 * h * np.exp(-0.5 * ((t - 2) / 0.05) ** 2) + 0.02 * r.standard_normal(len(t))
            text = "Time (min),UV (mAU)\n" + "\n".join(f"{a:.6f},{b:.6f}" for a, b in zip(t, y))
            open(f"{d}/{i}.csv", "w").write(text)
            runs.append({"file": f"{i}.csv", "sha256": hashlib.sha256(text.encode()).hexdigest(), "sample": f"S{i}", "role": "standard" if i < 6 else "unknown", "amount": says[i] if i < 6 else None})
        json.dump({"method": {"compounds": [{"name": "A", "retention_min": 2.0}]}, "runs": runs, "trail": []}, open(f"{d}/p.json", "w"))
        said = json.loads(subprocess.run([truth.TOOL, "explain", f"{d}/p.json", "--run", "S6", "--compound", "A", "--json"], capture_output=True, text=True, check=True).stdout)
    label = said["label"]
    return k, off, label and (label["samples"], label["implied"][0] / label["stated"][0] - 1)


def labels(runs, first):
    with ProcessPoolExecutor(int(os.environ.get("JOBS", 2))) as pool:
        got = list(pool.map(sequence, range(first, first + runs)))
    good = [g for g in got if g[0] is None]
    print(f"{len(good)} sequences with nothing wrong: {sum(g[2] is not None for g in good)} accused")
    for lo, hi in ((0.1, 0.15), (0.15, 0.2), (0.2, 0.3), (0.3, 0.5)):
        part = [g for g in got if g[0] is not None and lo <= abs(g[1]) < hi]
        right = sum(g[2] is not None and g[2][0] == [f"S{g[0]}"] for g in part)
        print(f"One off by {100 * lo:.0f} to {100 * hi:.0f}%: {len(part)} sequences, right one named in {right}, another one in {sum(g[2] is not None for g in part) - right}")


if __name__ == "__main__":
    plain = [a for a in sys.argv[1:] if a.isdigit()]
    runs, first = int(plain[0]) if plain else 200, int(plain[1]) if len(plain) > 1 else 9_000_000
    if "--labels" in sys.argv:
        sys.exit(labels(runs, first))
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

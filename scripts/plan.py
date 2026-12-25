"""Checks the gradient planner against mixtures whose behaviour is known.

Every mixture has eight simulated compounds that follow the Neue-Kuss equation with a bend that the
planner does not know. This script works out when they leave by stepping through the gradient in small
steps, not with the planner's formula. The planner sees only times that are 0.002 min uncertain, and
widths. Then every condition it calls safe is looked up, and so are its proposals.

    python3 scripts/plan.py [mixtures] [first] [--two] [--straight] [--slip min] [--check]

--two gives it two scouting runs in place of three. --straight makes compounds that hardly bend.
--slip tells the planner a dwell time that is wrong by so many minutes.
--check ends with an error when it does worse than docs/plan.md says. Needs numpy.
"""
import json, os, subprocess, sys, tempfile
from concurrent.futures import ProcessPoolExecutor

import numpy as np

TOOL = os.environ.get("ISOCRATIC") or os.path.join(os.path.dirname(__file__), "..", "bin", "isocratic")
DEAD, DWELL, PLATES, GOAL = 1.0, 0.8, 10_000, 1.5
TWO, STRAIGHT = "--two" in sys.argv, "--straight" in sys.argv
SLIP = float(sys.argv[sys.argv.index("--slip") + 1]) if "--slip" in sys.argv else 0.0
RUNS = [[[0, 5], [5, 95]], [[0, 5], [15, 95]], [[0, 25], [12, 95]]][: 2 if TWO else 3]


def mixture(seed):
    r = np.random.default_rng(seed)
    bend = r.uniform(*((0, 0.3) if STRAIGHT else (0.6, 2.0)), 8)
    steep = r.uniform(12, 25, 8) * (1 + 0.35 * bend)
    three = r.uniform(0.22, 0.55, 8)  # the part of strong solvent at which k is 3
    return np.log(3) + steep * three / (1 + bend * three) - 2 * np.log1p(bend * three), steep, bend, r


def leave(program, mix, h=0.002):
    """When each leaves and how wide, by adding up dt/k until it makes the dead time."""
    lnkw, steep, bend = (np.asarray(v)[:, None] for v in mix[:3])
    p = np.array(program, float)
    t = np.arange(0, p[-1, 0] + DWELL + 60, h) + h / 2
    f = np.interp(t - DWELL, p[:, 0], p[:, 1] / 100)
    k = np.exp(np.minimum(lnkw + 2 * np.log1p(bend * f) - steep * f / (1 + bend * f), 50))
    gone = np.cumsum(h / k, axis=1)
    i = np.argmax(gone >= DEAD, axis=1)
    if (gone[:, -1] < DEAD).any():
        return None
    row = np.arange(len(i))
    at = t[i] + h / 2 - (gone[row, i] - DEAD) * k[row, i] + DEAD
    ke, k0 = k[row, i], k[:, 0]
    fe, rise = f[i], np.gradient(f, h)[np.maximum(i - 2, 0)]
    b, s = bend[:, 0], steep[:, 0]
    q = np.maximum((s / (1 + b * fe) ** 2 - 2 * b / (1 + b * fe)) * rise * DEAD * k0 / (1 + k0), 0)
    return at, np.sqrt(1 + q + q * q / 3) / (1 + q) * DEAD * (1 + ke) / np.sqrt(PLATES)


def worst(program, mix):
    out = leave(program, mix, 0.004)
    if out is None:
        return 0.0
    o = np.argsort(out[0])
    at, s = out[0][o], out[1][o]
    return float(np.min(np.diff(at) / (2 * (s[:-1] + s[1:]))))


def one(seed):
    *mix, r = mixture(seed)
    seen = [leave(p, mix) for p in RUNS]
    if any(s is None for s in seen):
        return None
    ask = {"dead_min": DEAD, "dwell_min": DWELL + SLIP, "goal": GOAL, "runs": [{"name": str(i), "program": p} for i, p in enumerate(RUNS)],
           "map": {"minutes": [4, 30], "start": [5, 35], "end": 95},
           "compounds": [{"name": str(c), "at_min": [float(s[0][c] + r.normal(0, 0.002)) for s in seen], "width_half_min": [float(s[1][c] * 2.35482) for s in seen]} for c in range(8)]}
    with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as f:
        json.dump(ask, f)
    try:
        m = json.loads(subprocess.run([TOOL, "plan", f.name, "--json"], capture_output=True, text=True, check=True).stdout)["map"]
    finally:
        os.unlink(f.name)
    n, cells = len(m["minutes"]), []
    for i in range(0, len(m["words"]), 3):  # a third of the map is enough to count
        word = m["words"][i]
        if word in ("safe", "maybe", "no"):
            cells.append((word, worst([[0, m["start"][i // n]], [m["minutes"][i % n], m["end"]]], mix)))
    told = {w: worst(m[w]["program"], mix) for w in ("fastest", "roomiest") if m[w]}
    c = m["fastest"] or m["teaches_most"]
    times = []
    if c:
        real = leave(c["program"], mix)[0]
        times = [100 * abs(p["at_min"] / real[int(p["name"])] - 1) for p in c["peaks"]]
    return cells, told, times


def main():
    given = [a for i, a in enumerate(sys.argv[1:]) if a.isdigit() and sys.argv[i] != "--slip"]
    n, first = [int(a) for a in given + ["120", "0"][len(given):]]
    with ProcessPoolExecutor(8) as pool:
        got = [g for g in pool.map(one, range(first, first + n), chunksize=4) if g]
    say = lambda name, v: print(f"{name:34} {len(v):6}   truly {GOAL} or more {100 * np.mean(np.array(v) >= GOAL):5.1f}%   under 1.2 {100 * np.mean(np.array(v) < 1.2):5.1f}%   lowest {min(v):.2f}") if len(v) else print(f"{name:34}      0")
    print(f"{len(got)} mixtures of 8, {len(RUNS)} scouting runs, compounds that {'hardly bend' if STRAIGHT else 'bend'}{f', dwell time {SLIP:+g} min wrong' if SLIP else ''}")
    by = {w: [t for g in got for v, t in g[0] if v == w] for w in ("safe", "maybe", "no")}
    for w, name in (("safe", "Called safe"), ("maybe", "Called maybe"), ("no", "Called no")):
        say(name, by[w])
    told = {w: [g[1][w] for g in got if w in g[1]] for w in ("fastest", "roomiest")}
    say("Proposed as the fastest", told["fastest"]), say("Proposed as the roomiest", told["roomiest"])
    t = [x for g in got for x in g[2]]
    print(f"Times in the proposal: half within {np.median(t):.2f}%, 95 of 100 within {np.percentile(t, 95):.2f}%")
    if "--check" in sys.argv and (np.mean(np.array(by["safe"]) >= GOAL) < 0.9 or np.mean(np.array(told["roomiest"]) >= GOAL) < 0.93):
        sys.exit("worse than docs/plan.md says")


if __name__ == "__main__":
    main()

"""The cases that go wrong in real laboratories, with known answers.

    blank    Runs with nothing in them. Every peak found is invented.
    end      A last peak that the end of the run cuts off. Its area cannot be right, so it has to
             be marked, or left out with a note.
    steep    Peaks on the rises and falls of a solvent gradient.
    moved    Runs that came early or late, or in which some compounds are missing. Is each name
             on its own peak? Once with time windows that follow the run, once with fixed ones.
    hidden   A second peak in the side of a taller one, often without a top of its own. Is it
             measured, named in a warning, or passed over? And is a single peak ever split?

    python3 scripts/hard.py [blank] [end] [steep] [moved] [hidden] [--check] [--fresh]

Every run goes through the ordinary command line. Needs numpy and scipy. Without a name all five
are run, in about a minute. --fresh uses runs nobody has looked at, --check fails when the engine got
worse. ISOCRATIC chooses another build.
"""
import json, os, subprocess, sys, tempfile
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from scipy.special import erfcx

TOOL = os.environ.get("ISOCRATIC") or Path(__file__).resolve().parent.parent / "target/release/isocratic"
NOISE = 0.02
FIRST = 1_000_000 if "--fresh" in sys.argv else 0
AREA = 60 * np.sqrt(2 * np.pi)


def bell(t, centre, height, sigma):
    return height * np.exp(-0.5 * ((t - centre) / sigma) ** 2)


def ask(command, name, t, y, *options):
    with tempfile.TemporaryDirectory() as d:
        write(Path(d) / name, t, y)
        return json.loads(subprocess.run([TOOL, command, Path(d) / name, "--json", *options], capture_output=True, check=True, text=True).stdout)


def write(path, t, y):
    path.write_text("Time (min),Signal (mAU)\n" + "\n".join(f"{a:.8g},{b:.8g}" for a, b in zip(t, y)))


SHAPES = ["flat", "climb", "fall", "bend", "ramp, then level", "column bleed", "slow wander", "climb and wander"]


def blank(seed):
    r, kind = np.random.default_rng([1, FIRST + seed]), SHAPES[seed % len(SHAPES)]
    n, minutes, size = int(r.choice([1500, 3000, 6000, 12000])), r.uniform(5, 40), NOISE * 10 ** r.uniform(0.5, 3)
    x = np.linspace(0, 1, n)
    y = np.zeros(n)
    if kind in ("climb", "climb and wander"):
        y = size * x
    elif kind == "fall":
        y = -size * x
    elif kind == "bend":
        y = size / (1 + np.exp(-12 * (x - r.uniform(0.3, 0.7))))
    elif kind == "ramp, then level":
        y = size * np.clip((x - r.uniform(0.05, 0.3)) / r.uniform(0.3, 0.6), 0, 1)
    elif kind == "column bleed":
        y = size * np.exp(5 * (x - 1))
    if "wander" in kind:
        keep, v, w = np.exp(-1 / r.uniform(100, 600)), 0.0, np.zeros(n)
        for i, e in enumerate(r.normal(size=n) * np.sqrt(1 - keep**2)):
            w[i] = v = keep * v + e
        y = y + NOISE * r.uniform(0.3, 1.2) * w
    t, front = x * minutes, 0.0
    width = float(r.choice([0.06, 0.12, 0.25, 0.5])) if minutes > 12 else 0.1
    # Half of them with a solvent disturbance, half with the width the other runs would give.
    if seed // 8 % 2:
        at, s = r.uniform(0.05, 0.1) * minutes, width / 4.71
        y = y + NOISE * r.uniform(20, 200) * (bell(t, at, 1, s) - r.uniform(0.5, 1.5) * bell(t, at + 3 * s, 1, s))
        front = at + 8 * s
    found = ask("peaks", "blank.csv", t, y + r.normal(size=n) * NOISE, *(["--width", str(width)] if seed // 16 % 2 else []))
    return kind, [p for p in found["peaks"] if p["retention_min"] > front]


CUTS = [-0.5, 0.0, 0.3, 0.6, 1.0, 1.5, 2.0]


def end(seed):
    r, after, times = np.random.default_rng([2, FIRST + seed]), CUTS[seed % 7], [10, 30, 100, 1000][seed // 7 % 4]
    step, s = 1 / 60 / r.choice([3, 5, 10]), r.uniform(0.04, 0.07)
    t = np.arange(0, 10 + after * s, step)
    y = r.uniform(-3, 3) * t / 10 + r.normal(size=len(t)) * NOISE
    for c, k in [(3, 50), (5, 200), (7, 20), (10, times)]:
        y = y + bell(t, c, k * NOISE, s)
    found = ask("peaks", "end.csv", t, y)
    hit = [p for p in found["peaks"] if p["retention_min"] > 10 - 2 * s]
    marked = any("Cut off" in w for p in hit for w in p["warnings"]) or (not hit and any("cut off" in n for n in found["notes"]))
    return after, times, marked, len(hit)


def steep(seed):
    r, n, kind = np.random.default_rng([3, FIRST + seed]), 6000, seed % 3
    t = np.arange(n) / 300
    rise, mid, w, s = r.choice([5, 15, 40, 100, -30]), r.uniform(5, 15), r.choice([0.15, 0.4, 0.8, 1.5, 3]), r.choice([0.03, 0.05, 0.1])
    if kind == 0:
        y = rise / (1 + np.exp(-(t - mid) / w))
    else:
        u = np.clip((t - mid + 2 * w) / (4 * w), 0, 1)
        y = rise * u * u * (3 - 2 * u)
        if kind == 2:
            q = np.clip((t - 17.5) / 0.8, 0, 1)
            y = y * (1 - q * q * (3 - 2 * q))
    places = np.sort(r.uniform(1, 17, r.choice([1, 1, 3, 8])))
    peaks = [(c, r.choice([5, 20, 80])) for k, c in enumerate(places) if k == 0 or c - places[k - 1] > 10 * s]
    y = y + sum(bell(t, c, h, s) for c, h in peaks) + r.normal(size=n) * NOISE
    left, rows = ask("peaks", "steep.csv", t, y)["peaks"], []
    for c, h in peaks:
        hit = min(left, key=lambda p: abs(p["retention_min"] - c), default=None)
        if hit is None or abs(hit["retention_min"] - c) > s:
            rows.append((None, True))
            continue
        left.remove(hit)
        rows.append((100 * (hit["area"] / (h * s * AREA) - 1), bool(hit["warnings"])))
    return rows, left


MOVES = ["in place", "some missing", "all early or late", "faster or slower flow"]


def moved(seed):
    """One method with 2 to 9 compounds, one standard, and one more run of every kind."""
    r = np.random.default_rng([4, FIRST + seed])
    n, w = r.integers(2, 10), r.uniform(0.08, 0.35)
    window, t, home = 1.5 * w, np.arange(0, 32, w / 12), []
    while len(home) < n:
        x = r.uniform(4, 28)
        if all(abs(x - q) > 1.5 * w for q in home):
            home.append(x)
    home.sort()
    size = NOISE * 10 ** r.uniform(1.3, 4, n)
    runs, truth = [], []
    with tempfile.TemporaryDirectory() as d:
        for k, kind in enumerate(["standard", *MOVES]):
            by = r.choice([-1, 1]) * r.uniform(0.5, 1.7) * window
            move = (lambda x: x + by) if kind == MOVES[2] else (lambda x: x * (1 + by / 20)) if kind == MOVES[3] else (lambda x: x)
            here = [kind != MOVES[1] or r.random() > 0.5 for _ in home]
            at = [move(x) + r.normal() * 0.05 * w for x in home]
            all_at = [a for a, h in zip(at, here) if h]
            y = 0.02 * t + r.normal(size=len(t)) * NOISE + sum(bell(t, a, h, w / 2.355) for a, h, i in zip(at, size, here) if i)
            # Peaks nobody named, as large as any.
            for _ in range(0 if kind == "standard" else r.integers(0, 6)):
                x = move(r.uniform(4, 28))
                if all(abs(x - q) > 1.5 * w for q in all_at):
                    all_at.append(x)
                    y = y + bell(t, x, NOISE * 10 ** r.uniform(1.3, 4), w / 2.355)
            write(Path(d) / f"{k}.csv", t, y)
            runs.append(dict(file=f"{k}.csv", role="standard" if k == 0 else "unknown", amount=1 if k == 0 else None))
            truth.append([a if h else None for a, h in zip(at, here)])
        out = {}
        for fixed in (False, True):
            method = dict(compounds=[dict(name=f"C{i}", retention_min=x, window_min=window) for i, x in enumerate(home)], fixed_windows=fixed)
            (Path(d) / "p.json").write_text(json.dumps(dict(method=method, runs=runs)))
            done = subprocess.run([TOOL, "process", Path(d) / "p.json", "--json"], capture_output=True, text=True)
            # 3 says that a check failed, as it must when a compound is missing.
            if done.returncode not in (0, 3):
                raise RuntimeError(done.stderr)
            got = json.loads(done.stdout)["runs"]
            for kind, run, true in zip(MOVES, got[1:], truth[1:]):
                line = out.setdefault((kind, fixed), dict(right=0, wrong=0, unflagged=0, none=0, of=0, followed=0, runs=1))
                line["followed"] += any("moved along" in m for m in run["notes"])
                for a, x in zip(run["amounts"], true):
                    if x is None and a["peak"] is None:
                        continue
                    line["of"] += x is not None
                    if a["peak"] is None:
                        line["none"] += 1
                    elif x is not None and abs(run["peaks"][a["peak"] - 1]["retention_min"] - x) < 0.4 * w:
                        line["right"] += 1
                    else:
                        line["wrong"] += 1
                        line["unflagged"] += not a["flags"]
    return out


def tailed(t, centre, sigma, tau):
    """A Gaussian with an exponential tail, 1 high."""
    if not tau:
        return bell(t, centre, 1, sigma)
    x, z = (t - centre) / sigma, (sigma / tau - (t - centre) / sigma) / np.sqrt(2)
    # Far down the tail the first form overflows, and the second is exact.
    y = np.where(z > -6, np.exp(-0.5 * x * x) * erfcx(np.maximum(z, -6)), 2 * np.exp(np.minimum(0.5 * (sigma / tau) ** 2 - (t - centre) / tau, 0)))
    return y / y.max()


APART = [0.4, 0.5, 0.6, 0.7, 0.8, 1.0, 1.2, 1.5]
SHARES = [0.01, 0.03, 0.1, 0.2, 0.5]
OUTLINES = ["bell", "short tail", "long tail", "slow start"]


def hidden(seed):
    """Two peaks of one shape, `apart` in units of resolution. Every sixth run has one peak only,
    and half of those have a slow tail that a second peak could be mistaken for."""
    r, s = np.random.default_rng([5, FIRST + seed]), 0.05
    single, slow = seed % 6 == 0, seed % 12 == 0
    apart, share = APART[seed // 6 % 8], SHARES[seed // 48 % 5]
    outline = r.choice(OUTLINES)
    height, side = NOISE * 10 ** r.uniform(2.5, 4.5), r.choice([-1, 1])
    t = np.arange(0, 12, 2.355 * s / r.choice([8, 15, 40]))
    if slow:
        part, times = r.choice([0.02, 0.05, 0.1, 0.2]), r.choice([2, 4, 8])
        def one(c):
            a, b = tailed(t, c, s, 0.5 * s), tailed(t, c, s, times * s)
            y = (1 - part) * a / a.sum() + part * b / b.sum()
            return y / y.max()
    elif outline == "slow start":
        one = lambda c: np.exp(-0.5 * ((t - c) / np.where(t < c, 1.35 * s, s)) ** 2)
    else:
        one = lambda c: tailed(t, c, s, {"bell": 0, "short tail": 0.6 * s, "long tail": 1.8 * s}[outline])
    main = height * one(6)
    width = np.ptp(t[main > main.max() / 2]) + t[1]
    other = 0 * t if single else share * height * one(6 + side * apart * 2 * width / 1.18 + r.uniform(-0.5, 0.5) * t[1])
    y = main + other + height * (0.5 * one(3) + 0.3 * one(9.5) + 0.02 * r.uniform(-0.2, 0.2) * t / 12) + r.normal(size=len(t)) * NOISE
    top, second = t[np.argmax(main)], t[np.argmax(other)]
    near = [p for p in ask("peaks", "hidden.csv", t, y)["peaks"] if 4 < p["retention_min"] < 8.6]
    host = min(near, key=lambda p: abs(p["retention_min"] - top))
    off = 100 * (host["area"] / (main.sum() * t[1] * 60) - 1)
    if single:
        return dict(single=True, slow=slow, how="split" if len(near) > 1 else "named" if host["warnings"] else "clean")
    found = [p for p in near if p is not host and abs(p["retention_min"] - second) < 0.7 * width]
    return dict(single=False, seen=share * height > 10 * NOISE, apart=apart, share=share, off=off, how="found" if found else "named" if host["warnings"] else "silent",
                part=min((abs(100 * (p["area"] / (other.sum() * t[1] * 60) - 1)) for p in found), default=None))


def main():
    named = [a for a in sys.argv[1:] if not a.startswith("--")] or ["blank", "end", "steep", "moved", "hidden"]
    worse = []
    limit = lambda ok, what: None if ok else worse.append(what)
    with ProcessPoolExecutor(max(1, (os.cpu_count() or 4) // 2)) as pool:
        run = lambda f, n: list(pool.map(f, range(n), chunksize=8))
        if "blank" in named:
            done = run(blank, 1280)
            print("Runs with nothing in them            runs   with an invented peak")
            for kind in SHAPES:
                some = [p for k, p in done if k == kind]
                print(f"  {kind:32}{len(some):7}{sum(map(bool, some)):12}")
            limit(not any(p for _, p in done), "a blank run got a peak")
        if "end" in named:
            done = run(end, 840)
            print("\nA last peak cut off by the end of the run. Marked, or left out with a note:")
            print("  end of the run" + "".join(f"{f'{k}x noise':>13}" for k in (10, 30, 100, 1000)))
            for after in CUTS:
                line = [[m for a, k, m, _ in done if a == after and k == times] for times in (10, 30, 100, 1000)]
                print(f"  {f'{abs(after)} sd ' + ('before' if after < 0 else 'after') + ' the top':16}"[:26].ljust(20) + "".join(f"{f'{sum(x)} of {len(x)}':>13}" for x in line).removeprefix("    "))
                limit(all(all(x) for x in line[2:]), f"a tall peak cut off {after} sd after its top went unmarked")
        if "steep" in named:
            done = run(steep, 360)
            rows = [r for some, _ in done for r in some]
            found = [r for r in rows if r[0] is not None]
            silent = sum(abs(a) > 5 and not w for a, w in found)
            extra = [p for _, x in done for p in x]
            quiet = sum(not p["warnings"] for p in extra)
            print(f"\nPeaks on steep rises and falls: {len(rows)}. Found {len(found)}, within 5% of the true area {sum(abs(a) <= 5 for a, _ in found)}, further off without a warning {silent}, invented {len(extra)}, without a warning {quiet}")
            limit(len(found) >= 0.985 * len(rows) and sum(abs(a) <= 5 for a, _ in found) >= 0.88 * len(rows) and silent <= 0.045 * len(rows) and not quiet, "peaks on steep slopes")
        if "moved" in named:
            done, table = run(moved, 400), {}
            for one in done:
                for key, line in one.items():
                    into = table.setdefault(key, dict.fromkeys(line, 0))
                    for k, v in line.items():
                        into[k] += v
            print(f"\n{'Is each name on its own peak?':34}{'windows':>9}{'moved in':>11}{'right':>14}{'wrong':>8}{'no word':>9}{'none':>7}")
            for kind in MOVES:
                for fixed in (True, False):
                    x = table[kind, fixed]
                    moved_in = f"{100 * x['followed'] / x['runs']:.1f}%"
                    right = f"{x['right']} of {x['of']}"
                    print(f"  {kind if fixed else '':32}{'fixed' if fixed else 'follow':>9}{moved_in:>11}{right:>14}{x['wrong']:8}{x['unflagged']:9}{x['none']:7}")
            at_home = table[MOVES[0], False]
            limit(at_home["followed"] <= 0.005 * at_home["runs"], "windows moved in runs that had not")
            for kind in MOVES[2:]:
                limit(table[kind, False]["right"] >= 1.35 * table[kind, True]["right"], f"windows no longer follow: {kind}")
        if "hidden" in named:
            done = run(hidden, 2880)
            pairs = [d for d in done if not d["single"] and d["seen"]]
            print("\nA second peak in the side of a taller one: measured / named in a warning / passed over")
            print("  resolution" + "".join(f"{f'{q:.0%} as tall':>15}" for q in SHARES))
            for apart in APART:
                cells = [[d["how"] for d in pairs if d["apart"] == apart and d["share"] == q] for q in SHARES]
                print(f"  {apart:10}" + "".join(f"{' / '.join(str(c.count(k)) for k in ('found', 'named', 'silent')):>15}" for c in cells))
            how = [d["how"] for d in pairs]
            silent = [d for d in pairs if d["how"] == "silent" and abs(d["off"]) > 2]
            found = [d for d in pairs if d["how"] == "found"]
            print(f"  Of {len(pairs)}: measured {how.count('found')}, named {how.count('named')}, passed over {how.count('silent')}. Passed over with the tall peak off by more than 2%: {len(silent)}, of which {sum(d['apart'] > 0.6 for d in silent)} above resolution 0.6")
            print(f"  Where both are measured, half the small ones are within {np.median([d['part'] for d in found]):.1f}% and half the tall ones within {np.median([abs(d['off']) for d in found]):.2f}%")
            for slow in (False, True):
                how = [d["how"] for d in done if d["single"] and d["slow"] == slow]
                print(f"  {'One peak with a slow tail' if slow else 'One peak alone':26}{len(how):5} runs: split {how.count('split')}, a shoulder named {how.count('named')}")
                limit(how.count("split") <= 0.02 * len(how) and (slow or how.count("named") <= 0.02 * len(how)), "single peaks are split or doubted")
            limit(len(silent) <= 0.25 * len(pairs) and len(found) >= 0.59 * len(pairs), "peaks hidden in the side of another")
    if "--check" in sys.argv:
        sys.exit("\nWorse than it was:\n  " + "\n  ".join(worse) if worse else print("\nAs good as before."))


if __name__ == "__main__":
    main()

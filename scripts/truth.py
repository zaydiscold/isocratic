"""Measures the engine against peaks whose true values are known.

Each run is made here from exponentially modified Gaussian peaks, the usual model of a real,
tailing peak, plus drift and noise. With --other the peaks are log-normal instead (Fraser and
Suzuki, Anal. Chem. 1969, 41, 37), a shape the engine's curve fitting was not built for, so the
fit gets no help from the test. Areas are exact by construction. Width, tailing and
resolution come from solving the noise-free curve with SciPy. The engine only sees the noisy
trace, through the ordinary command line.

    python3 scripts/truth.py [runs] [--fit | --cut] [--other] [--fresh] [--check] [--json out.json]

Merged peaks are handled as the engine sees fit. --fit always fits curves, --cut always cuts at the
valley. Needs numpy and scipy. The engine was tuned on runs 0 to 299. --fresh uses runs it has never
seen, and those are the numbers in docs/accuracy.md. --check fails when the engine got worse.
"""
import json, os, subprocess, sys, tempfile
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from scipy.optimize import brentq, minimize_scalar
from scipy.special import erfcx

TOOL = os.environ.get("ISOCRATIC") or Path(__file__).resolve().parent.parent / "target/release/isocratic"
OPTIONS = ["--overlap", "fit"] if "--fit" in sys.argv else ["--overlap", "drop"] if "--cut" in sys.argv else []
OTHER = "--other" in sys.argv


def shape(t, centre, sigma, tau):
    """A peak of area 1. tau is the length of the tail, zero for a pure Gaussian."""
    z = (t - centre) / sigma
    if OTHER and tau >= 0.02 * sigma:
        a = 0.3 * tau / sigma  # skew, up to a tailing factor near 1.5
        inside = np.maximum(1 + a * z, 1e-300)
        # The integral of this curve is sigma * sqrt(2 pi) * exp(a^2 / 2).
        return np.where(1 + a * z > 0, np.exp(-0.5 * (np.log(inside) / a) ** 2), 0) / (sigma * np.sqrt(2 * np.pi) * np.exp(a**2 / 2))
    if tau < 0.02 * sigma:
        return np.exp(-0.5 * z**2) / (sigma * np.sqrt(2 * np.pi))
    k = sigma / tau
    x = (k - z) / np.sqrt(2)
    # Two forms of the same function; each is used where it cannot overflow.
    left = np.exp(-0.5 * z**2) * erfcx(np.maximum(x, -5)) / (2 * tau)
    right = np.exp(np.minimum(0.5 * k**2 - z * k, 700)) / tau
    return np.where(x > -5, left, right)


def exact(centre, sigma, tau):
    f = lambda t: float(shape(np.array(t), centre, sigma, tau))
    top = minimize_scalar(lambda t: -f(t), bounds=(centre - sigma, centre + 2 * sigma + tau), method="bounded", options={"xatol": 1e-9}).x
    high = f(top)
    side = lambda part: (top - brentq(lambda t: f(t) - part * high, top - 9 * sigma, top), brentq(lambda t: f(t) - part * high, top, top + 9 * sigma + 12 * tau) - top)
    (a, b), (c, d) = side(0.5), side(0.05)
    return dict(top=top, unit_height=high, width=a + b, tailing=(c + d) / (2 * c), plates=5.54 * (top / (a + b)) ** 2)


def make(seed):
    """One random run: its trace, and the truth about every peak in it."""
    r = np.random.default_rng(seed)
    kind = ["flat", "drifting", "crowded"][seed % 3]
    noise = 0.02
    rate = r.choice([5, 10, 20])  # points per second
    length = 20.0
    peaks, t = [], 1.5
    while True:
        sigma = r.uniform(0.022, 0.032) + 0.003 * t
        tau = sigma * r.choice([0, r.uniform(0.2, 1.2)])
        gap = r.uniform(1.0, 2.0) if kind == "crowded" and peaks and r.random() < 0.6 else r.uniform(4, 9)
        # gap is a resolution, so it is turned into minutes using both widths
        last = peaks[-1]["sigma"] + peaks[-1]["tau"] * 0.5 if peaks else sigma
        t += gap * 2 * (last + sigma) if peaks else 0
        if t > length - 1.5:
            break
        x = exact(t, sigma, tau)
        high = noise * 10 ** r.uniform(np.log10(12), 4.3)
        peaks.append(dict(centre=t, sigma=sigma, tau=tau, height=high, area=high / x["unit_height"] * 60, **x))
    time = np.arange(0, length, 1 / rate / 60)
    y = sum(p["height"] / p["unit_height"] * shape(time, p["centre"], p["sigma"], p["tau"]) for p in peaks)
    if kind != "flat":
        y = y + r.uniform(-1, 1) * 2 * time / length + r.uniform(0, 1) * np.sin(2 * np.pi * (time / r.uniform(18, 40) + r.random()))
    return kind, time, y + r.normal(0, noise, len(time)), peaks, noise


def one(seed):
    kind, time, y, peaks, noise = make(seed)
    f = tempfile.NamedTemporaryFile("w", suffix=".csv", delete=False)
    f.write("Time (min),Signal (mAU)\n" + "\n".join(f"{a:.9g},{b:.9g}" for a, b in zip(time, y)))
    f.close()
    try:
        found = json.loads(subprocess.run([TOOL, "peaks", f.name, "--json", *OPTIONS], capture_output=True, check=True, text=True).stdout)
    finally:
        os.unlink(f.name)
    found = found if isinstance(found, list) else found["peaks"]
    left, rows = list(found), []
    for k, p in enumerate(peaks):
        near = min(left, key=lambda q: abs(q["retention_min"] - p["top"]), default=None)
        hit = near if near and abs(near["retention_min"] - p["top"]) < p["width"] / 2 else None
        if hit:
            left.remove(hit)
        gaps = [1.18 * abs(p["top"] - q["top"]) / (p["width"] + q["width"]) for q in peaks[max(0, k - 1) : k + 2] if q is not p]
        biggest = max([q["height"] / p["height"] for q in peaks[max(0, k - 1) : k + 2] if q is not p], default=0)
        rows.append(dict(seed=seed, kind=kind, at=p["top"], ratio=p["height"] / noise, apart=min(gaps, default=99), neighbour=biggest, tau=p["tau"] / p["sigma"], truth=p, hit=hit, resolution=gaps[0] if k else None))
    return rows, [dict(seed=seed, kind=kind, ratio=q["height"] / noise, at=q["retention_min"], sn=q["signal_to_noise"], warnings=q["warnings"]) for q in left]


def main():
    runs = int(sys.argv[1]) if len(sys.argv) > 1 and sys.argv[1].isdigit() else 600
    first = 1_000_000 if "--fresh" in sys.argv else 0
    with ProcessPoolExecutor(max_workers=max(1, (os.cpu_count() or 4) // 2)) as pool:
        done = list(pool.map(one, range(first, first + runs), chunksize=8))
    rows, extra = [r for d in done for r in d[0]], [e for d in done for e in d[1]]
    off = lambda r, key, true: 100 * (r["hit"][key] / r["truth"][true] - 1)
    table = []
    groups = [("Separate peaks, flat baseline", lambda r: r["kind"] == "flat"), ("Separate peaks, drifting baseline", lambda r: r["kind"] == "drifting" or (r["kind"] == "crowded" and r["apart"] >= 3)), ("Partly merged, resolution 1.5 to 3", lambda r: 1.5 <= r["apart"] < 3), ("Merged, resolution under 1.5", lambda r: r["apart"] < 1.5)]
    print(f"runs {first} to {first + runs - 1}: {len(rows)} true peaks, {len(extra)} peaks reported that are not there\n")
    print(f"{'':38}{'height / noise':>16}{'peaks':>7}{'found':>8}{'area error, median':>20}{'95% within':>12}{'bias':>8}{'width 95%':>11}{'tailing 95%':>12}")
    for name, belongs in groups:
        for lo, hi in [(10, 30), (30, 100), (100, 1000), (1000, 1e9)]:
            some = [r for r in rows if belongs(r) and lo <= r["ratio"] < hi]
            hits = [r for r in some if r["hit"]]
            if not hits:
                continue
            area = np.array([off(r, "area", "area") for r in hits])
            q = lambda key, true: np.percentile([abs(off(r, key, true)) for r in hits if r["hit"][key]], 95)
            line = dict(group=name, low=lo, high=hi if hi < 1e8 else None, peaks=len(some), found=len(hits), area_median=float(np.median(abs(area))), area_95=float(np.percentile(abs(area), 95)), bias=float(np.median(area)), width_95=float(q("width_half_min", "width")), tailing_95=float(q("tailing", "tailing")))
            table.append(line)
            print(f"{name:38}{f'{lo} to {hi:.0f}' if hi < 1e8 else f'over {lo}':>16}{len(some):7}{100 * len(hits) / len(some):7.1f}%{line['area_median']:19.2f}%{line['area_95']:11.2f}%{line['bias']:+7.2f}%{line['width_95']:10.1f}%{line['tailing_95']:11.1f}%")
    if "--json" in sys.argv:
        Path(sys.argv[sys.argv.index("--json") + 1]).write_text(json.dumps(dict(runs=runs, peaks=len(rows), extra=len(extra), table=table), indent=1))
    if "--check" in sys.argv:
        # About twice the measured error, so chance does not trip it and a real step back does.
        most = {("Separate peaks, flat baseline", 30): 1.6, ("Separate peaks, flat baseline", 100): 0.4, ("Separate peaks, drifting baseline", 30): 1.7, ("Separate peaks, drifting baseline", 100): 0.4, ("Merged, resolution under 1.5", 100): 0.3 if "--fit" in sys.argv else 3.0}
        worse = [f"{g}, over {lo} times the noise: {l['area_median']:.2f}%, allowed {most[g, lo]}%" for l in table for g, lo in [(l["group"], l["low"])] if l["area_median"] > most.get((g, lo), 1e9)]
        worse += [f"{l['group']}, over {l['low']} times the noise: found {l['found']} of {l['peaks']}" for l in table if l["group"].startswith("Separate") and l["low"] >= 100 and l["found"] < l["peaks"]]
        worse += [f"{len(extra)} peaks reported that are not there"] * (len(extra) > 0)
        sys.exit("\nWorse than it was:\n  " + "\n  ".join(worse) if worse else print("\nAs accurate as before."))
    if "--worst" in sys.argv:
        for r in sorted((r for r in rows if r["hit"] and r["apart"] > 3 and r["ratio"] > 100), key=lambda r: -abs(off(r, "area", "area")))[:12]:
            h = r["hit"]; print(f"  run {r['seed']} at {r['at']:.2f}: {off(r, 'area', 'area'):+.1f}% height/noise {r['ratio']:.0f} apart {r['apart']:.1f} neighbour x{r['neighbour']:.1f} tail {r['tau']:.1f} {h['kind']} {h['start_min']:.2f}..{h['end_min']:.2f} width {r['truth']['width']:.3f} {h['warnings']}")
        for r in [r for r in rows if not r["hit"] and r["apart"] > 1.5][:12]:
            print(f"  missed: run {r['seed']} {r['kind']} at {r['at']:.2f} height/noise {r['ratio']:.0f} apart {r['apart']:.1f} neighbour x{r['neighbour']:.1f}")
        for e in extra[:12]:
            print("  not there:", e)


if __name__ == "__main__":
    main()

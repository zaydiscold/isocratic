#!/usr/bin/env python3
"""Broad peaks in a noisy trace, as size exclusion and protein runs give them, and runs without any peak.

    python3 scripts/broad.py [path to isocratic] [--check]

Half widths of half a minute to two minutes, 12 to 60 times the noise, one to five points a second, on
a ground that drifts and wanders. Every true area is known. --check ends with 1 when it got worse."""
import json, math, os, random, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor

words = [a for a in sys.argv[1:] if not a.startswith("--")]
program = words[0] if words else os.path.join(os.path.dirname(__file__), "..", "target", "release", "isocratic")
random.seed(5)
runs = []
for i in range(300):
    hz, minutes, noise = random.choice([1, 2, 5]), random.choice([20, 30, 60]), random.choice([0.05, 0.5, 2.5])
    sigma, at = random.uniform(0.2, 0.8), random.uniform(0.3, 0.7) * minutes
    high = noise * random.uniform(12, 60) if i >= 200 else 0.0
    drift, walk, lines = random.uniform(-10, 10) * noise, 0.0, ["min,mAU"]
    for k in range(minutes * 60 * hz):
        t = k / hz / 60
        walk = 0.999 * walk + random.gauss(0, 0.03 * noise)
        y = 20 + drift * t / minutes + walk + high * math.exp(-0.5 * ((t - at) / sigma) ** 2)
        lines.append(f"{t:.5f},{y + random.gauss(0, noise):.4f}")
    runs.append((high > 0, at, high * sigma * 60 * math.sqrt(2 * math.pi), "\n".join(lines)))

with tempfile.TemporaryDirectory() as folder:
    def measured(job):
        i, run = job
        path = os.path.join(folder, f"{i}.csv")
        with open(path, "w") as f:
            f.write(run[3])
        out = json.loads(subprocess.run([program, "peaks", path, "--json"], capture_output=True, text=True).stdout)
        return out["peaks"]
    with ThreadPoolExecutor(6) as hands:
        found = list(hands.map(measured, enumerate(runs)))

made_up, missed, errors = 0, 0, []
for (real, at, area, _), peaks in zip(runs, found):
    near = [p for p in peaks if real and abs(p["retention_min"] - at) < 0.5]
    made_up += len(peaks) - len(near[:1])
    if real and not near:
        missed += 1
    errors += [abs(near[0]["area"] / area - 1) * 100] if near else []
errors.sort()
print(f"200 runs without a peak and 100 with one broad peak: {missed} missed, {made_up} made up")
print(f"area off by {errors[len(errors) // 2]:.1f}% in the middle, {errors[int(0.95 * len(errors))]:.1f}% at the 95th percentile")
if "--check" in sys.argv:
    sys.exit(missed > 5 or made_up > 2 or errors[len(errors) // 2] > 4)

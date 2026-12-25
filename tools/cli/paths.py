#!/usr/bin/env python3
"""Names of files as this system writes them: whole paths, folders, spaces and letters with marks, links and ways out.
    python3 tools/cli/paths.py --program bin/isocratic"""
import json, os, shutil, subprocess, sys, tempfile
from pathlib import Path

program = Path(sys.argv[sys.argv.index("--program") + 1]).resolve()
fixture = sorted((Path(__file__).resolve().parents[2] / "tests/fixtures").rglob("*.cdf"))[0]
done = bad = 0


def run(*words, cwd=None):
    return subprocess.run([str(program), *map(str, words)], cwd=cwd, capture_output=True, text=True, encoding="utf-8")


def hold(what, true, r):
    global done, bad
    done += 1
    if not true:
        bad += 1
        print(f"  {what}: exit {r.returncode}\n    {r.stdout[:300]}\n    {r.stderr[-600:]}")


with tempfile.TemporaryDirectory() as t:
    base = Path(t).resolve() / "Müller lab" / "day 1"
    base.mkdir(parents=True)
    shutil.copy(fixture, base / "run 1.cdf"); shutil.copy(fixture, base.parent / "secret.cdf"); (base / "in").mkdir(); shutil.copy(fixture, base / "in" / "run 2.cdf")
    here = os.path.join("day 1", "run 1.cdf")

    whole = run("peaks", base / "run 1.cdf", "--json")
    hold("a whole path", whole.returncode == 0 and json.loads(whole.stdout), whole)
    r = run("peaks", here, "--json", cwd=base.parent); hold("a path from here", r.returncode == 0, r)
    r = run("peaks", base, "--csv"); hold("a folder", r.returncode == 0 and "run 1" in r.stdout, r)
    r = run("peaks", base / "run 1", "--json"); hold("the ending left off", r.returncode != 0 and 'Did you mean "run 1.cdf"?' in r.stderr + r.stdout, r)
    r = run("peaks", base / "none" / "x.cdf"); hold("no such folder", r.returncode != 0 and f"there is no folder {base / 'none'}" in r.stderr + r.stdout, r)

    kept = base / "kept.isocratic"
    r = run("save", "demo", kept); hold("saved to a whole path", r.returncode == 0 and kept.is_file(), r)
    r = run("save", "demo", kept); hold("never over another", r.returncode != 0 and "already exists" in r.stderr + r.stdout, r)
    r = run("verify", kept); hold("vouched for", r.returncode == 0, r)
    r = run("export", kept, base / "in" / "out.xlsx"); hold("Excel beside it", r.returncode == 0 and (base / "in" / "out.xlsx").is_file(), r)
    r = run("export", os.path.join("day 1", "kept.isocratic"), os.path.join("day 1", "out.csv"), cwd=base.parent); hold("a table, from here", r.returncode == 0 and (base / "out.csv").is_file(), r)
    r = run("save", "demo", base / "gone" / "x.isocratic"); hold("no folder to save in", r.returncode != 0 and "Make it first" in r.stderr + r.stdout, r)
    hold("nothing left lying about", not [p for p in base.rglob("*.tmp")], r)

    def project(name):
        p = base / "p.json"
        p.write_text(json.dumps({"method": {}, "runs": [{"file": "a.cdf", "path": name, "sample": "a", "role": "sample"}]}), encoding="utf-8")
        (base / "ask.json").write_text(json.dumps({"project_file": str(p)}), encoding="utf-8")
        return run("call", "process_sequence", base / "ask.json")

    r = project("run 1.cdf"); hold("a project opens the file beside it", r.returncode == 0, r)
    r = project(os.path.join("in", "run 2.cdf")); hold("and one in a folder below", r.returncode == 0, r)
    r = run("process", base / "p.json", "--json"); hold("the person's own command", r.returncode == 0, r)
    outside = [os.path.join("..", "secret.cdf"), os.path.join("in", "..", "..", "secret.cdf"), str(base.parent / "secret.cdf")]
    if os.name == "nt":
        drive = str(base)[:2]
        outside += ["../secret.cdf", "in/..\\../secret.cdf", str(base.parent / "secret.cdf").replace("\\", "/"), str(base.parent / "secret.cdf")[2:], drive + "secret.cdf", "\\\\localhost\\c$\\secret.cdf", "//localhost/c$/secret.cdf"]
    for name in outside:
        r = project(name); hold(f"the way out {name}", r.returncode != 0 and "outside its own folder" in r.stderr + r.stdout, r)
    try:
        (base / "link.cdf").symlink_to(base.parent / "secret.cdf")
    except OSError:
        print("  this account may not make links, so that way out was not tried")
    else:
        r = project("link.cdf"); hold("a link that leads out", r.returncode != 0 and "outside its own folder" in r.stderr + r.stdout, r)

print(f"{done - bad} of {done} as written down")
sys.exit(bad > 0)

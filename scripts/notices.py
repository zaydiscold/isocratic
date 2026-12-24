#!/usr/bin/env python3
"""Prints the licence text of every library built into the page, the command line and the desktop app.

    python3 scripts/notices.py > licences.txt

It asks cargo which ones those are, so the list cannot go stale. Text that several share is printed once.
A few libraries ship no licence file. They are listed with the licence they name.
"""
import json, os, pathlib, subprocess, sys
from collections import defaultdict

ROOT = pathlib.Path(__file__).resolve().parent.parent
# Copyleft that would bind the whole program. A choice between it and a free licence is fine.
BINDING = ("GPL", "AGPL", "SSPL")


def crates():
    found = {}
    for where in (ROOT, ROOT / "apps/desktop"):
        out = subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked"], cwd=where, capture_output=True, text=True, check=True).stdout
        for p in json.loads(out)["packages"]:
            if p["source"]:
                found[p["name"], p["version"]] = p
    return [found[k] for k in sorted(found)]


def main():
    texts, bare, bound = defaultdict(list), [], []
    for p in crates():
        name, licence, folder = f"{p['name']} {p['version']}", p["license"] or "none named", pathlib.Path(p["manifest_path"]).parent
        choices = [c for c in licence.replace("/", " OR ").split(" OR ") if not any(b in c for b in BINDING)]
        if not choices:
            bound.append(f"{name}: {licence}")
        files = [f for f in sorted(os.listdir(folder)) if f.upper().startswith(("LICEN", "COPYING", "NOTICE", "UNLICEN")) and (folder / f).is_file()]
        for f in files:
            text = (folder / f).read_text(encoding="utf-8", errors="replace").strip()
            texts["\n".join(line.rstrip() for line in text.splitlines())].append(name)
        if not files:
            bare.append(f"{name}: {licence}. {p['repository'] or ''}")
    if bound:
        sys.exit("These would bind the whole program:\n" + "\n".join(bound))
    print("Isocratic is copyright 2026 Zayd Khan and free under the GNU General Public License, version 3 or later. Its source is at https://github.com/zaydiscold/isocratic. It is built with the libraries below.\n")
    if bare:
        print("Without a licence file of their own:\n" + "\n".join(f"  {b}" for b in bare))
    for text, names in sorted(texts.items(), key=lambda t: (-len(set(t[1])), t[1])):
        print("\n" + "=" * 100 + "\n" + ", ".join(sorted(set(names))) + "\n" + "-" * 100 + "\n" + text)


main()

#!/usr/bin/env python3
"""Holds `isocratic calculate` to the operations of the engine: none may be out of reach.

    python3 tools/cli/operations.py --program bin/isocratic

Three things, in about fifteen seconds:

1. The source. Every name that `call` in engine/all/all.blood sends somewhere, and every name the parts it hands a
   whole family to (plan, sep, windows, numbers, traces) tell apart, stands in the list in engine/all/operations.blood,
   and every name in the list is sent somewhere. An operation added to the engine and not to the list fails here.
2. The program. Every operation in the list that is no command of its own is offered by `calculate`: in its help, with
   `--about`, as `isocratic schema calculate:<name>`, and in the tool `calculate` of the server.
3. The examples. The request each row gives as its example is sent through the program and must be answered. One that
   needs runs or a file gets them made up here: the sequence that comes with the program, small made-up traces, and
   diode array runs with two compounds whose spectra are known.
"""
import argparse, glob, json, math, os, re, subprocess, sys, tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def source_names():
    """(names `call` and its parts tell apart, names in the list, names of the list that are wire)."""
    text = open(os.path.join(ROOT, "engine/all/all.blood")).read()
    body = text[text.index("pub fn call(mut e"):text.index("pub fn ask(")]
    sent = set(re.findall(r'op == "([a-z_0-9]+)"', body))
    for part in ["plan", "sep", "windows", "numbers", "traces"]:
        for path in glob.glob(os.path.join(ROOT, "engine", part, "*.blood")):
            if path.endswith("_tests.blood"):
                continue
            t = open(path).read()
            for m in re.finditer(r"pub fn call\(", t):
                end = t.find("\n}\n", m.start())
                piece = t[m.start():end if end > 0 else len(t)]
                sent |= set(re.findall(r'op == "([a-z_0-9]+)"', piece))
                for arm in re.findall(r'^\s*((?:"[a-z_0-9]+"\s*\|?\s*)+)=>', piece, re.M):
                    sent |= set(re.findall(r'"([a-z_0-9]+)"', arm))
    listed = open(os.path.join(ROOT, "engine/all/operations.blood")).read()
    wire = set(re.findall(r'"([a-z_0-9]+)"', listed[listed.index("priv const WIRE"):listed.index("priv const ROWS")].split("=", 1)[1]))
    rows = re.findall(r'^    \["([a-z_0-9]+)", "([a-z]+)", "([a-z ]*)", "([a-z.]*)", "([^"]*)", "((?:[^"\\]|\\.)*)", "((?:[^"\\]|\\.)*)", "((?:[^"\\]|\\.)*)"\],$', listed, re.M)
    return sent, rows, wire


def peak(t, at, height, width):
    return height * math.exp(-(((t - at) / width) ** 2) / 2)


def plain_run(home, name, peaks, columns=("signal (mAU)",), until=6.0):
    with open(os.path.join(home, name), "w") as f:
        f.write("time (min)," + ",".join(columns) + "\n")
        for i in range(int(until * 100) + 1):
            t = i / 100
            f.write("%.2f" % t + "".join(",%.5f" % (scale * sum(peak(t, at, h, w) for at, h, w in peaks)) for scale in [1.0, 0.4][:len(columns)]) + "\n")


NM = [200 + 5 * k for k in range(31)]


def spectrum(top, wide):
    return [math.exp(-(((nm - top) / wide) ** 2) / 2) for nm in NM]


def diode_run(home, name, parts, until=1.0, step=0.005):
    """A diode array run as text: one column for each wavelength. `parts` are (time, height, spectrum)."""
    with open(os.path.join(home, name), "w") as f:
        f.write("Time (min)," + ",".join("%.1f" % nm for nm in NM) + "\n")
        for i in range(int(until / step) + 1):
            t = i * step
            f.write("%.3f" % t + "".join(",%.5f" % sum(peak(t, at, h, 0.04) * s[k] for at, h, s in parts) for k in range(len(NM))) + "\n")


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--program", required=True)
    program = os.path.abspath(p.parse_args().program)
    bad = []
    count = 0

    def hold(what, got, want):
        nonlocal count
        count += 1
        if got != want:
            bad.append(f"{what}\n  got    {got!r}\n  wanted {want!r}")

    sent, rows, wire = source_names()
    names = [r[0] for r in rows]
    hold("the list was read", (len(rows) >= 50, len(wire) >= 30), (True, True))
    hold("every operation the engine sends somewhere stands in the list", sorted(sent - set(names) - wire), [])
    hold("every operation in the list is sent somewhere", sorted(set(names) - sent), [])

    with tempfile.TemporaryDirectory() as home:
        def run(words, given=None):
            r = subprocess.run([program] + words, input=given, capture_output=True, text=True, cwd=home, timeout=120)
            return r.returncode, r.stdout, r.stderr

        # The program offers them all.
        described = json.loads(run(["schema", "calculate"])[1])
        hold("calculate knows every operation that is no command of its own, in the order of the list", described.get("calculations"), names)
        text = run(["help", "calculate"])[1]
        hold("its help has a line for each", [n for n, _, _, _, _, about, _, _ in rows if f"  {n:<20} {json.loads(chr(34) + about + chr(34))}\n" not in text], [])
        asks = [
            {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "operations", "version": "1"}}},
            {"jsonrpc": "2.0", "method": "notifications/initialized"},
            {"jsonrpc": "2.0", "id": 2, "method": "tools/list"},
            {"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "calculate", "arguments": {"calculation": "interval", "about": True}}},
            {"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "calculate", "arguments": {"calculation": "intervals", "project_file": "demo"}}},
            {"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {"name": "calculate", "arguments": {"calculation": "chiral", "request": {"first": {"name": "R", "area": 75}, "second": {"name": "S", "area": 25}}}}},
            {"jsonrpc": "2.0", "id": 6, "method": "tools/call", "params": {"name": "calculate", "arguments": {"calculation": "process"}}},
        ]
        code, out, err = run(["mcp"], "".join(json.dumps(a) + "\n" for a in asks))
        answers = {a["id"]: a["result"] for a in map(json.loads, out.splitlines()) if "result" in a}
        tool = [t for t in answers[2]["tools"] if t["name"] == "calculate"][0]
        hold("the tool of the server offers each by name", tool["inputSchema"]["properties"]["calculation"]["enum"], names)
        hold("and says a line about each", [n for n in names if f" {n}: " not in tool["description"]], [])
        hold("the server describes one", (answers[3]["isError"], answers[3]["structuredContent"].get("doc")), (False, "docs/inside/numbers.md"))
        hold("the server opens the runs of a project for one", (answers[4]["isError"], len(answers[4]["structuredContent"].get("runs", []))), (False, 14))
        hold("the server answers one from numbers alone", (answers[5]["isError"], answers[5]["structuredContent"].get("minor_percent")), (False, 25.0))
        hold("the server keeps what has a tool of its own out of it", answers[6]["isError"], True)

        # What the examples are about.
        with open(os.path.join(home, "compounds.csv"), "w") as f:
            f.write("name,time,window,level,amount,unit\nA,1.5,0.2,1,10,ppm\n")
        with open(os.path.join(home, "REPORT01.CSV"), "w") as f:
            f.write('1,1.5,"BV",0.1,3,4,100\n')
        plain_run(home, "one.csv", [(1.5, 30, 0.1)])
        plain_run(home, "pair.csv", [(1.9, 100, 0.1), (2.4, 20, 0.1)])
        for name in ["q1.csv", "q2.csv", "q3.csv"]:
            plain_run(home, name, [(1.5, 50, 0.05)], columns=("A", "B"))
        first, second = spectrum(240, 18), spectrum(285, 22)
        diode_run(home, "pure_a.csv", [(0.45, 100, first)])
        diode_run(home, "pure_b.csv", [(0.55, 80, second)])
        diode_run(home, "mixture.csv", [(0.45, 60, first), (0.55, 70, second)])
        runs_for = {
            "intervals": "demo",
            "vendor_beside": {"runs": [{"file": "one.csv"}]},
            "propose_import": {"runs": [{"file": "one.csv"}]},
            "peak_choices": {"runs": [{"file": "pair.csv"}]},
            "suitability": {"runs": [{"file": "pair.csv"}]},
            "qualify": {"runs": [{"file": "q1.csv"}, {"file": "q2.csv"}, {"file": "q3.csv"}]},
            "reference_spectrum": {"runs": [{"file": "pure_a.csv"}]},
            "spectrum_match": {"runs": [{"file": "pure_a.csv"}]},
            "spectrum_overlay": {"runs": [{"file": "pure_a.csv"}]},
            "standard_areas": {"runs": [{"file": "pure_a.csv"}, {"file": "pure_b.csv"}, {"file": "mixture.csv"}]},
        }
        files_for = {"read_compounds": "compounds.csv", "read_vendor": "REPORT01.CSV"}
        # The examples of the diode array runs name the stretch of a real recording. Here the peak lies elsewhere.
        stretch = {"start_min": 0.3, "end_min": 0.6}

        def moved(v):
            if isinstance(v, dict):
                return {k: (stretch[k] if k in stretch and v.get("start_min") == 14.8 else moved(x)) for k, x in v.items()}
            if isinstance(v, list):
                return [moved(x) for x in v]
            return v

        answered, reached = [], []
        for name, part, needs, batch_at, doc, about, example, ready in rows:
            request = json.loads(json.loads('"' + example + '"'))
            hold(f"{name}: the doc is there", os.path.exists(os.path.join(ROOT, doc)), True)
            code, out, err = run(["calculate", name, "--about", "--json"])
            hold(f"{name} --about", (code, json.loads(out).get("example") if code == 0 else err), (0, request))
            code, out, err = run(["schema", f"calculate:{name}"])
            hold(f"schema calculate:{name}", (code, json.loads(out).get("name") if code == 0 else err), (0, name))
            if name == "peak_choices":
                # Its example parts two peaks of a real run at 2.14 min. The made-up pair parts where it is lowest.
                request = dict(request, valley_min=min(range(190, 241), key=lambda i: peak(i / 100, 1.9, 100, 0.1) + peak(i / 100, 2.4, 20, 0.1)) / 100)
            words = ["calculate", name, json.dumps(moved(request)), "--json"]
            if name in runs_for:
                words += ["--project", runs_for[name] if isinstance(runs_for[name], str) else json.dumps(runs_for[name])]
            if name in files_for:
                words += ["--file", files_for[name]]
            code, out, err = run(words)
            if code == 0 and out.strip().startswith("{"):
                answered.append(name)
            else:
                reached.append((name, err.strip()[:160]))
            if needs == "":
                hold(f"{name}: its example is answered from the request alone", (code, err), (0, ""))
            else:
                hold(f"{name}: it is reached", "there is no calculation" in err or "unknown" in err.lower(), False)
        # The ones that need a file no test can make up: said by name, so that a new one is not passed over.
        hold("the examples that are not answered here", sorted(n for n, _ in reached), ["read_cmbx"])
        for name, why in reached:
            print(f"  not answered here: {name}: {why}")
        print(f"  {len(answered)} of {len(rows)} examples answered")

    for b in bad:
        print(b)
    print(f"{count - len(bad)} of {count} as written down")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()

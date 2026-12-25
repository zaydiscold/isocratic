#!/usr/bin/env python3
"""Holds the settings of a project that are new in this version to what they must do.

    python3 tools/cli/settings.py --program bin/isocratic [--old target/cli-rust/target/release/isocratic.real]

A project may say method.blank, method.rules, four more curves, method.limits.max_factor_rsd_percent, a blank for one
run, rules beside method and runs, and the hand edit integrate. 1.0 knows none of these, so no tape can speak for them: this does, from the
command line, through every tool that takes a project, and through a saved file that is checked, opened and saved again.
The sequence is made up here, with peaks whose places and sizes are known, so that what a setting must do is known too.
With --old, 1.0 itself is asked whether it finds the saved files whole, and a project it saved is opened here.
About ten seconds.
"""
import argparse, copy, json, math, os, re, subprocess, sys, tempfile

AMOUNTS = [5, 10, 20, 40, 80]
CURVES = ["linear", "linear_zero", "quadratic", "cubic", "power", "point_to_point", "average_factor"]
METHOD_RULES = [{"kind": "leave_out", "stretches": [[0, 1.5]]}, {"kind": "smallest_share", "percent": 1.0}]
OLD_ACTIONS = ["Open file", "Open project", "Save project"]
NEW_HELP = [
    "  method.calibration   curve can also be cubic, power, point_to_point or average_factor\n",
    "  method.limits        max_factor_rsd_percent: the widest spread of the factors of an\n",
    "  method.blank         latest takes the blank listed last before a run off its trace before\n",
    "  method.rules         for every run, after the edits: { kind: leave_out, stretches: [[0,\n",
    "  rules                beside method and runs: changes by rule in every run. { kind: set,\n",
    "                       blank: the number of the run to take off this one, from 1. 0 for none\n",
    "                       or { kind: integrate, method: drop, tangent, exponential, valley or\n",
]


ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
TYPES = ["Batch", "Method", "Settings", "Compound", "Calibration", "Limits", "Related", "Reference", "Uniformity", "Plan", "Scout", "Seen", "Item", "Prep"]


def fields_not_held():
    """The fields of the engine's types for a project that the test of the schema does not name.

    apps/cli/drift_tests.blood builds a project with every field set and holds what the engine writes for it to the
    schema. A field that the type declares with a value of its own can be left out of that project without a word
    from the compiler, and the schema would fall behind unseen: so the two sources are read here."""
    types = ""
    for name in ["types.blood", "method.blood", "edit.blood", "cuts.blood"]:
        path = os.path.join(ROOT, "engine/model", name)
        if os.path.exists(path):
            types += open(path).read()
    test = open(os.path.join(ROOT, "apps/cli/drift_tests.blood")).read()
    test = test[test.index("priv fn full_batch"):test.index("// Every kind there is of each choice")]
    missing = []
    for t in TYPES:
        m = re.search(r"^pub struct %s \{\n(.*?)^\}" % t, types, re.S | re.M)
        if not m:
            missing.append(f"{t}: the type was not found")
            continue
        declared = re.findall(r"^\s+(?:pub )?([a-z_0-9]+): ", m.group(1), re.M)
        named = set()
        for start in re.finditer(r"iso\.model\.%s \{" % t, test):
            depth, i, top = 1, start.end(), ""
            while depth > 0 and i < len(test):
                c = test[i]
                depth += c in "{[(" 
                depth -= c in "}])"
                if depth == 1 and c not in "}])":
                    top += c
                elif depth > 1 and c in "{[(":
                    top += " "
                i += 1
            named |= set(re.findall(r"(?:^|[,{\s])([a-z_0-9]+):", top))
        if not named:
            missing.append(f"{t}: full_batch builds none")
        missing += [f"{t}.{f}" for f in declared if f not in named]
    return missing


def peak(t, at, height, width):
    return height * math.exp(-(((t - at) / width) ** 2) / 2)


def trace(home, name, amount, more=()):
    """What the solvent alone gives is a drift and a ghost at 5.5 min. A run with something in it has a front at
    1.0 min, compound A at 4.0 and B at 7.0, each as high as the amount says."""
    with open(os.path.join(home, name), "w") as f:
        f.write("time (min),signal (mAU)\n")
        for i in range(1201):
            t = i / 100
            y = 0.2 * t + peak(t, 5.5, 3, 0.06)
            if amount > 0:
                y += peak(t, 1.0, 30, 0.04) + peak(t, 4.0, 10 * amount, 0.05) + peak(t, 7.0, 6 * amount, 0.07)
            for at, height, width in more:
                y += peak(t, at, height, width)
            f.write("%.2f,%.5f\n" % (t, y))


def project(curve="linear", standards=AMOUNTS, **method):
    """A blank, the standards and a sample of 15 that also has a peak at 9.0 and a very small one at 10.5."""
    runs = [{"file": "blank.csv", "role": "blank"}]
    runs += [{"file": "std%d.csv" % (AMOUNTS.index(a) + 1), "role": "standard", "amount": a} for a in standards]
    runs += [{"file": "sample.csv"}]
    p = {"method": {"compounds": [{"name": "A", "retention_min": 4.0}, {"name": "B", "retention_min": 7.0}], "calibration": {"unit": "mg/L", "curve": curve}}, "runs": runs}
    p["method"].update(method)
    return p


def places(run):
    return [round(p["retention_min"], 1) for p in run["peaks"]]


def amounts(run):
    return {a["compound"]: a.get("amount") for a in run["amounts"]}


def taken_off(answer):
    """Each run that is no blank, with the place and the file of the blank taken off it."""
    return [(r["run"], r.get("blank"), r.get("blank_file")) for r in answer.get("blank", {}).get("runs", [])]


def trail(saved):
    return [e["entry"] for e in saved["trail"]]


def near(got, want, within):
    return got is not None and abs(got - want) <= within


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--program", required=True)
    p.add_argument("--old")
    args = p.parse_args()
    program = os.path.abspath(args.program)
    old = os.path.abspath(args.old) if args.old else None
    bad = []
    count = 0

    def run(words, given=None, by=None):
        r = subprocess.run([by or program] + words, input=given, capture_output=True, text=True, cwd=home, timeout=120)
        return r.returncode, r.stdout, r.stderr

    def hold(what, got, want):
        nonlocal count
        count += 1
        if got != want:
            bad.append(f"{what}\n  got    {got!r}\n  wanted {want!r}")

    def write(name, value):
        with open(os.path.join(home, name), "w") as f:
            json.dump(value, f)
        return name

    def read(name):
        with open(os.path.join(home, name)) as f:
            return json.load(f)

    def processed(name, by=None):
        code, out, err = run(["process", name, "--json"], by=by)
        if code not in (0, 3):  # 3: it ran, and a check failed
            return {"refused": err.strip(), "runs": []}
        return json.loads(out)

    def refusal(value):
        code, out, err = run(["process", write("slip.json", value)])
        return code, err

    def call(tool, request):
        code, out, err = run(["call", tool, "-"], json.dumps(request))
        try:
            return code, json.loads(out)
        except ValueError:
            return code, out

    hold("every field of the engine's types for a project is named in the test of the schema", fields_not_held(), [])

    with tempfile.TemporaryDirectory() as home:
        trace(home, "blank.csv", 0)
        for n, a in enumerate(AMOUNTS, 1):
            trace(home, "std%d.csv" % n, a)
        trace(home, "sample.csv", 15, [(9.0, 40, 0.06), (10.5, 0.4, 0.05)])

        # Nothing new asked for: nothing new answered.
        plain = processed(write("plain.json", project()))
        hold("a project of 1.0 gets no record of blanks or rules", sorted(k for k in plain if k in ("blank", "rules")), [])
        hold("every peak of the sample, as it is", places(plain["runs"][-1]), [1.0, 4.0, 5.5, 7.0, 9.0, 10.5])

        # method.blank and method.rules.
        full_project = project("cubic", blank="latest", rules=METHOD_RULES, limits={"max_factor_rsd_percent": 20})
        full = processed(write("full.json", full_project))
        hold("the blank takes the ghost off, the rules the front and the smallest peak", places(full["runs"][-1]), [4.0, 7.0, 9.0])
        hold("what the blank did, in words", full.get("blank", {}).get("in_words"), "The blank was taken off 6 traces before the search")
        hold("every run but the blank names it, by its place and its file", taken_off(full), [(n, 1, "blank.csv") for n in range(2, 8)])
        hold("what the rules did, in words", full.get("rules", {}).get("in_words"), "2 rules of the method left out 7 peaks and held the baseline of 0 flat, in 6 of 7 runs")
        hold("the rules name the runs by their place", [r["run"] for r in full.get("rules", {}).get("runs", [])], [1, 2, 3, 4, 5, 6, 7])
        got = amounts(full["runs"][-1]) if full["runs"] else {}
        hold("the sample holds 15 of each", (near(got.get("A"), 15, 0.01), near(got.get("B"), 15, 0.01)), (True, True))

        # Every curve the engine knows, on standards that lie on a line: each must find the 15.
        for curve in CURVES + ["one_point"]:
            answer = processed(write("curve.json", project(curve, standards=[20] if curve == "one_point" else AMOUNTS, blank="latest")))
            got = amounts(answer["runs"][-1]) if answer["runs"] else answer
            hold(f"curve {curve}", (near(got.get("A"), 15, 0.05), near(got.get("B"), 15, 0.05)), (True, True))
        # The limit on the spread of the factors is taken, and a check is made of it.
        loose = processed(write("factor.json", project("average_factor", blank="latest", limits={"max_factor_rsd_percent": 20})))
        tight = project("average_factor", limits={"max_factor_rsd_percent": 1e-9})
        hold("a spread of the factors within the limit fails no check", loose.get("failed"), 0)
        hold("a limit no spread can meet fails one check for each compound", processed(write("tight.json", tight)).get("failed"), 2)

        # A blank for one run, by its number in the project.
        one = project()
        one["runs"][-1]["blank"] = 1
        answer = processed(write("one.json", one))
        hold("a run that names its blank loses the ghost, and no other run does", [5.5 in places(r) for r in answer["runs"]], [True] * 6 + [False])
        hold("the record names its blank and says that the others have none", taken_off(answer), [(n, None, None) for n in range(2, 7)] + [(7, 1, "blank.csv")])
        none = project(blank="latest")
        none["runs"][-1]["blank"] = 0
        answer = processed(write("none.json", none))
        hold("0 takes nothing off a run, whatever the method says", [5.5 in places(r) for r in answer["runs"]], [True] + [False] * 5 + [True])
        turned = project()
        turned["runs"].reverse()
        turned["runs"][0]["blank"] = 7
        answer = processed(write("turned.json", turned))
        hold("the number is the place in the project, also of a later run", taken_off(answer), [(1, 7, "blank.csv")] + [(n, None, None) for n in range(2, 7)])
        far = project()
        far["runs"][-1]["blank"] = 9
        hold("a blank that is no run", refusal(far), (1, "isocratic: run 7 names run 9 as its blank, and the project has 7 runs\n"))
        far["runs"][-1]["blank"] = 7
        hold("a run is not its own blank", refusal(far), (1, "isocratic: run 7 cannot be its own blank\n"))

        # Rules beside method and runs.
        both_project = copy.deepcopy(turned)
        both_project["method"]["rules"] = METHOD_RULES
        both_project["method"]["calibration"]["curve"] = "power"
        both_project["rules"] = [{"kind": "remove", "start_min": 8.5, "end_min": 9.5}]
        both = processed(write("both.json", both_project))
        hold("a rule takes out the peak at 9, the method the front and the smallest, the blank the ghost", places(both["runs"][0]) if both["runs"] else both, [4.0, 7.0])
        hold("both kinds of rule leave their record", (isinstance(both.get("rules", {}).get("in_words"), str), isinstance(both.get("rules", {}).get("method", {}).get("in_words"), str)), (True, True))
        got = amounts(both["runs"][0]) if both["runs"] else {}
        hold("and the sample still holds 15", (near(got.get("A"), 15, 0.05), near(got.get("B"), 15, 0.05)), (True, True))

        # A slip is named with what the place takes.
        slip = project(blanks="latest")
        hold("a setting that is no setting", refusal(slip)[1].startswith('isocratic: project.method has no option "blanks". Did you mean "blank"? It takes: '), True)
        hold("another blank than the latest", refusal(project(blank="first")), (1, 'isocratic: project.method.blank can be latest, not the text "first"\n'))
        hold("a curve there is not", refusal(project("spline")), (1, 'isocratic: project.method.calibration.curve can be linear, linear_zero, quadratic, one_point, cubic, power, point_to_point, average_factor, not the text "spline"\n'))
        hold("a rule there is not", refusal(project(rules=[{"kind": "shave"}])), (1, 'isocratic: project.method.rules[0].kind can be leave_out, smallest_area, smallest_share, flat, not the text "shave"\n'))
        hold("a rule with a setting of another rule", refusal(project(rules=[{"kind": "flat", "area": 1}])), (1, 'isocratic: rule 1 of the method: a flat rule has no setting called "area"\n'))
        hold("too many rules", refusal(project(rules=[{"kind": "smallest_area", "area": 1}] * 129))[0], 1)

        # The help and the schema say so.
        text = run(["help", "project"])[2]  # the example goes to standard output, to be kept as a file, and the words beside it
        hold("help project names every new setting", [line for line in NEW_HELP if line not in text], [])
        schema = json.loads(run(["schema", "tool:process_sequence"])[1])
        shown = json.dumps(schema)
        hold("the schema names them too", [w for w in ['"max_factor_rsd_percent"', '"point_to_point"', '"average_factor"', '"smallest_share"', '"latest"'] if w not in shown], [])

        # Saved, checked, opened and saved again.
        hold("save", run(["save", "full.json", "full.isocratic"])[0], 0)
        hold("the saved file is whole", run(["verify", "full.isocratic"])[0], 0)
        saved = read("full.isocratic")
        hold("the method is saved as it was given", (saved["method"].get("blank"), saved["method"].get("rules"), saved["method"]["calibration"]["curve"], saved["method"]["limits"].get("max_factor_rsd_percent")), ("latest", METHOD_RULES, "cubic", 20))
        actions = [e["action"] for e in trail(saved)]
        hold("the trail says what the blank and the rules did, before the save", actions[-3:], ["Take off blank", "Apply rules of the method", "Save project"])
        said = {e["action"]: e.get("detail") for e in trail(saved)}
        hold("in the words of the answer", (said.get("Take off blank"), said.get("Apply rules of the method")), (full["blank"]["in_words"], full["rules"]["in_words"]))
        again = processed("full.isocratic")
        hold("the saved file gives the numbers of the project it was saved from", (again.get("runs") == full["runs"], again.get("curves") == full["curves"], again.get("blank") == full["blank"], again.get("rules") == full["rules"]), (True, True, True, True))
        hold("save the saved file", run(["save", "full.isocratic", "again.isocratic"])[0], 0)
        hold("and that is whole too", run(["verify", "again.isocratic"])[0], 0)
        second = read("again.isocratic")
        text = lambda v: json.dumps(v, separators=(",", ":"), ensure_ascii=False)
        hold("method and runs come back letter for letter", (text(second["method"]) == text(saved["method"]), text(second["runs"]) == text(saved["runs"])), (True, True))
        hold("the trail of the first file is the start of the second", second["trail"][:len(saved["trail"])] == saved["trail"], True)

        hold("save a project with rules beside its runs", run(["save", "both.json", "both.isocratic"])[0], 0)
        hold("it is whole", run(["verify", "both.isocratic"])[0], 0)
        saved = read("both.isocratic")
        hold("the rule is written into the run as the change it made", ("rules" in saved, saved["runs"][0].get("edits")), (False, [{"kind": "remove", "start_min": 8.5, "end_min": 9.5}]))
        hold("the run keeps its blank by number", saved["runs"][0].get("blank"), 7)
        hold("the trail has all three", [e["action"] for e in trail(saved) if e["action"] not in OLD_ACTIONS], ["Take off blank", "Apply rules of the method", "Apply rules"])
        again = processed("both.isocratic")
        hold("and it gives the same peaks and amounts", ([places(r) for r in again["runs"]], [amounts(r) for r in again["runs"]]), ([places(r) for r in both["runs"]], [amounts(r) for r in both["runs"]]))

        hold("save a project of 1.0", run(["save", "plain.json", "plain.isocratic"])[0], 0)
        saved = read("plain.isocratic")
        hold("nothing new is written into it", (sorted(k for k in saved["method"] if k in ("blank", "rules")), [e["action"] for e in trail(saved) if e["action"] not in OLD_ACTIONS], [r.get("blank") for r in saved["runs"]]), ([], [], [None] * 7))

        if old:
            # 1.0 does not know the settings, yet finds the seal whole: the file is written the way it writes.
            for name in ["full.isocratic", "both.isocratic", "plain.isocratic"]:
                hold(f"1.0 finds {name} whole", run(["verify", name], by=old)[0], 0)
            hold("1.0 saves a project", run(["save", "plain.json", "old.isocratic"], by=old)[0], 0)
            hold("it is whole here", run(["verify", "old.isocratic"])[0], 0)
            theirs = processed("old.isocratic", by=old)
            ours = processed("old.isocratic")
            hold("and gives the peaks and amounts 1.0 gives", ([places(r) for r in ours["runs"]], [amounts(r) for r in ours["runs"]]), ([places(r) for r in theirs["runs"]], [amounts(r) for r in theirs["runs"]]))
            hold("saved again here", run(["save", "old.isocratic", "old-again.isocratic"])[0], 0)
            first, second = read("old.isocratic"), read("old-again.isocratic")
            hold("its method and runs are unchanged, letter for letter", (text(second["method"]) == text(first["method"]), text(second["runs"]) == text(first["runs"])), (True, True))
            hold("1.0 finds that whole as well", run(["verify", "old-again.isocratic"], by=old)[0], 0)

        # What a method may hold since the calculations moved into it (docs/inside/method-fields.md): its own tests and
        # columns, a compound read on the curve of another, a group of peaks, and standards fitted by their means.
        kept = project()
        kept["method"]["tests"] = [{"name": "Tailing of A", "peak": "A", "metric": "tailing", "statistic": "value", "max": 2}]
        kept["method"]["columns"] = [{"name": "Twice A", "formula": "peak.A.amount * 2", "unit": "mg/L"}]
        more = [{"name": "C", "retention_min": 9.0, "curve": "A", "factor": 2}, {"name": "both", "group": {"members": ["A", "B"]}, "curve": "A", "factor": 1}]
        kept["method"]["compounds"] += more
        kept["method"]["calibration"]["replicates"] = "means"
        write("kept.json", kept)
        first = processed("kept.json")
        record = first.get("method_record", {})
        words = record.get("in_words", "")
        hold("a method with its own tests, columns, a borrowed curve, a group and means is processed", first.get("refused"), None)
        hold("the answer says in words what each of them did", [w for w in ["Check Tailing of A", "Calculate Twice A", "Fit means", "Read C on A", "Count each peak once in both"] if w not in words], [])
        last = first["runs"][-1] if first["runs"] else {}
        hold("the sample is read on the borrowed curve and in the group", sorted(amounts(last)), ["A", "B", "C", "both"])
        twice = [c.get("value") for c in last.get("columns", []) if c.get("name") == "Twice A"]
        hold("the column of the method is worked out", near(twice[0] if twice else 0, 2 * amounts(last).get("A", 0), 1e-9), True)
        hold("save it", run(["save", "kept.json", "kept.isocratic"])[0], 0)
        hold("it is whole", run(["verify", "kept.isocratic"])[0], 0)
        saved = read("kept.isocratic")
        hold("the method is saved as it was given", (saved["method"].get("tests"), saved["method"].get("columns"), saved["method"]["compounds"][2:], saved["method"]["calibration"].get("replicates")), (kept["method"]["tests"], kept["method"]["columns"], more, "means"))
        hold("the trail says what the method worked out, before the save", [(e["action"], e.get("detail")) for e in trail(saved)][-2:-1], [("Apply calculations of the method", words)])
        again = processed("kept.isocratic")
        hold("the saved file gives the same answer", (again.get("runs") == first["runs"], again.get("curves") == first.get("curves"), again.get("method_record") == record), (True, True, True))
        hold("save the saved file", run(["save", "kept.isocratic", "kept-again.isocratic"])[0], 0)
        hold("that is whole", run(["verify", "kept-again.isocratic"])[0], 0)
        second = read("kept-again.isocratic")
        hold("method and runs come back letter for letter", (text(second["method"]) == text(saved["method"]), text(second["runs"]) == text(saved["runs"])), (True, True))
        if old:
            hold("1.0 finds both whole", (run(["verify", "kept.isocratic"], by=old)[0], run(["verify", "kept-again.isocratic"], by=old)[0]), (0, 0))
        for tool, request in [("process_sequence", {"project": kept}), ("process_sequence", {"project_file": "kept.isocratic"})]:
            code, answer = call(tool, request)
            hold(f"a tool takes it and says what the method did ({list(request)[0]})", (code, answer.get("applied") if isinstance(answer, dict) else answer), (0, [words]))
        code, answer = call("process_sequence", {"project_file": "full.isocratic"})
        hold("and what the blank and the rules did", (code, answer.get("applied") if isinstance(answer, dict) else answer), (0, [full["blank"]["in_words"], full["rules"]["in_words"]]))
        flat = lambda t: " ".join(t.split())
        said = flat(run(["process", "full.json"])[1])
        hold("the answer for people says it too", [w for w in ["Done to the runs - " + flat(full["blank"]["in_words"]), "- " + flat(full["rules"]["in_words"])] if w not in said], [])
        hold("and says nothing of it for a project of 1.0", "Done to the runs" in run(["process", "plain.json"])[1], False)
        code, answer = call("process_sequence", {"project_file": "plain.isocratic"})
        hold("and nothing of the kind for a project of 1.0", (code, "applied" in answer if isinstance(answer, dict) else answer), (0, False))
        lone = project()
        lone["method"]["compounds"] += [{"name": "C"}]
        hold("a compound with no time is refused as 1.0 refuses it", refusal(lone), (1, 'isocratic: project.method.compounds[2] needs "retention_min"\n'))
        lone["method"]["compounds"] += [{"name": "both", "group": {"members": ["A", "B"]}}]
        hold("and the same beside a group, which needs none", refusal(lone), (1, 'isocratic: project.method.compounds[2] needs "retention_min"\n'))
        slip = project()
        slip["method"]["calibration"]["replicates"] = "mean"
        hold("a way to fit replicates there is not", refusal(slip), (1, 'isocratic: project.method.calibration.replicates can be injections, means, not the text "mean"\n'))
        slip = project()
        slip["method"]["tests"] = [{"name": "x", "peak": "A", "metric": "tailing", "statistic": "value", "maxx": 2}]
        hold("a test with a setting it does not have", refusal(slip)[0], 1)

        # The hand edit that measures touching peaks again: a large peak at 3.0 with a small one on its tail at 3.3.
        with open(os.path.join(home, "pair.csv"), "w") as f:
            f.write("time (min),signal (mAU)\n")
            for i in range(601):
                f.write("%.2f,%.5f\n" % (i / 100, peak(i / 100, 3.0, 100, 0.08) + peak(i / 100, 3.3, 20, 0.08)))
        areas = {}
        for way in [None, "drop", "tangent", "exponential", "valley", "fit"]:
            edit = {"kind": "integrate", "method": way, "start_min": 2.5, "end_min": 4.0, "valley_min": 3.2}
            answer = processed(write("pair.json", {"runs": [{"file": "pair.csv", "edits": [edit] if way else []}]}))
            areas[way] = [round(p["area"], 1) for p in answer["runs"][0]["peaks"]] if answer["runs"] else answer
        hold("every way of measuring the pair is taken, and each gives two peaks", [len(a) for a in areas.values()], [2] * 6)
        total = sum(areas[None])
        hold("no way loses area", [abs(sum(a) - total) < 0.2 for a in areas.values()], [True] * 6)
        hold("a tangent gives the small peak less than a drop line, an exponential in between", areas["tangent"][1] < areas["exponential"][1] < areas["drop"][1], True)
        hold("a way there is not", refusal({"runs": [{"file": "pair.csv", "edits": [{"kind": "integrate", "method": "cut", "start_min": 2.5, "end_min": 4.0}]}]}),
             (1, 'isocratic: project.runs[0].edits[0].method can be drop, tangent, exponential, valley, fit, not the text "cut"\n'))
        hold("a setting it has not", refusal({"runs": [{"file": "pair.csv", "edits": [{"kind": "integrate", "method": "drop", "start_min": 2.5, "end_min": 4.0, "at_min": 3}]}]}),
             (1, 'isocratic: project.runs[0].edits[0] has no option "at_min". It takes: end_min, kind, method, start_min, valley_min\n'))
        tangent = {"kind": "integrate", "method": "tangent", "start_min": 2.5, "end_min": 4.0, "valley_min": 3.2}
        write("pair.json", {"runs": [{"file": "pair.csv", "edits": [tangent]}]})
        first = processed("pair.json")
        hold("save a run with the edit", run(["save", "pair.json", "pair.isocratic"])[0], 0)
        hold("it is whole", run(["verify", "pair.isocratic"])[0], 0)
        saved = read("pair.isocratic")
        hold("the edit is saved as it was given", saved["runs"][0].get("edits"), [tangent])
        hold("the saved file gives the same peaks", processed("pair.isocratic").get("runs") == first["runs"], True)
        hold("save it again", run(["save", "pair.isocratic", "pair-again.isocratic"])[0], 0)
        second = read("pair-again.isocratic")
        hold("method and runs come back letter for letter", (text(second["method"]) == text(saved["method"]), text(second["runs"]) == text(saved["runs"]), run(["verify", "pair-again.isocratic"])[0]), (True, True, 0))

        # Why a change was made by hand (docs/inside/reasons.md): reached by name, reading the saved file as it stands.
        code, out, err = run(["calculate", "hand_changes", "--project", "pair.isocratic", "--json"])
        listed = json.loads(out) if code == 0 else {"refused": err}
        hold("the changes by hand of a saved project", (listed.get("by_hand"), listed.get("missing"), [c.get("change") for c in listed.get("changes", [])]), (1, 1, [tangent]))
        code, out, err = run(["calculate", "give_reasons", json.dumps({"reasons": [{"run": 1, "change": 1, "reason": "The small peak rides on the tail"}]}), "--project", "pair.isocratic", "--json"])
        entry = json.loads(out).get("entry", {}) if code == 0 else {"refused": err}
        hold("a reason for one of them, as an entry for the trail", (entry.get("action"), [r.get("reason") for r in entry.get("reasons", [])], [r.get("trace", {}).get("sha256") for r in entry.get("reasons", [])]), ("Give reason", ["The small peak rides on the tail"], [saved["runs"][0].get("sha256")]))
        code, out, err = run(["calculate", "review_project", json.dumps({"note": "seen"}), "--project", "pair.isocratic"])
        hold("no review while a change has no reason", (code, err[:51]), (1, "isocratic: 1 change made by hand without a reason. "))
        code, answer = call("calculate", {"calculation": "hand_changes", "project_file": "pair.isocratic"})
        hold("the same for an agent", (code, answer.get("missing") if isinstance(answer, dict) else answer), (0, 1))
        if old:
            hold("1.0 finds pair.isocratic whole", run(["verify", "pair.isocratic"], by=old)[0], 0)
        code, answer = call("try_changes", {"project": {"runs": [{"file": "pair.csv"}]}, "changes": [{"run": 1, "edit": tangent}]})
        hold("the edit as a change that is tried", (code, answer.get("tried"), answer.get("edits", [{}])[0].get("did")) if isinstance(answer, dict) else answer,
             (0, ["Run 1: peaks from 2.5 to 4 min measured again by tangent"], "measured the peaks at 3.000 and 3.313 min again by tangent"))
        code, answer = call("find_peaks", {"file": "pair.csv", "edits": [tangent]})
        hold("the edit on one file", (code, [round(row[3], 1) for row in answer.get("rows", [])]) if isinstance(answer, dict) else answer, (0, areas["tangent"]))
        code, answer = call("find_peaks", {"file": "pair.csv", "edits": [{"kind": "integrate"}]})
        hold("the edit without its method", (code, answer.get("error", "")[:23]) if isinstance(answer, dict) else answer, (1, 'edits[0] needs "method"'))

        # Every tool that takes a project: the project itself, then the saved file.
        ways = [
            ("process_sequence", {}),
            ("process_sequence", {"detail": "run", "run": 1}),
            ("try_changes", {"changes": [{"setting": "curve", "value": "point_to_point"}]}),
            ("look", {"run": 1}),
            ("export_table", {"what": "amounts"}),
            ("export_report", {"save_as": "report-%s.html"}),
            ("print_report", {"save_as": "print-%s.html"}),
            ("save_project", {"save_as": "tool-%s.isocratic"}),
            ("explain_result", {"run": 1, "compound": "A"}),
        ]
        for tool, more in ways:
            for how, given in [("project", {"project": both_project}), ("file", {"project_file": "both.isocratic"})]:
                request = dict(given)
                request.update({k: (v % how if isinstance(v, str) and "%s" in v else v) for k, v in more.items()})
                code, answer = call(tool, request)
                hold(f"tool {tool} with the {how}{' ' + json.dumps(more) if more and tool == 'process_sequence' else ''}", (code, answer.get("error") if isinstance(answer, dict) else answer), (0, None))
        for name in ["tool-project.isocratic", "tool-file.isocratic"]:
            hold(f"{name} is whole", run(["verify", name])[0], 0)
        saved = read("tool-project.isocratic")
        hold("a tool saves the settings as the command does", (saved["method"].get("rules"), saved["runs"][0].get("blank"), saved["runs"][0].get("edits")), (METHOD_RULES, 7, [{"kind": "remove", "start_min": 8.5, "end_min": 9.5}]))
        code, answer = call("process_sequence", {"project": both_project, "detail": "run", "run": 1})
        hold("a tool gives the peaks the command gives", [round(row[3], 1) for row in answer.get("rows", [])] if isinstance(answer, dict) else answer, [4.0, 7.0])
        code, answer = call("export_table", {"project": both_project, "what": "peaks", "most": 100})
        rows = answer.get("rows", []) if isinstance(answer, dict) else []
        hold("the table of peaks holds the peaks the command finds, and no more", (len(rows), len(rows) < sum(len(r["peaks"]) for r in plain["runs"])), (sum(len(r["peaks"]) for r in both["runs"]), True))
        for curve in ["cubic", "power", "point_to_point", "average_factor"]:
            code, answer = call("try_changes", {"project": project(blank="latest"), "changes": [{"setting": "curve", "value": curve}]})
            hold(f"a change to curve {curve}", (code, answer.get("error") if isinstance(answer, dict) else answer), (0, None))
        code, answer = call("read_project", {"project_file": "both.isocratic"})
        hold("read_project shows the rules of the method", "smallest_share" in json.dumps(answer), True)
        code, answer = call("process_sequence", {"project": project(blank="first")})
        hold("a tool names a slip as the command does", (code, answer.get("error", "")[:57]), (1, 'project.method.blank can be latest, not the text "first".'))

        # The same through the server.
        asks = [
            {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "settings", "version": "1"}}},
            {"jsonrpc": "2.0", "method": "notifications/initialized"},
            {"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "process_sequence", "arguments": {"project": both_project, "detail": "run", "run": 1}}},
            {"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "save_project", "arguments": {"project": full_project, "save_as": "served.isocratic"}}},
            {"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "process_sequence", "arguments": {"project_file": "served.isocratic"}}},
            {"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {"name": "verify_project", "arguments": {"project_file": "served.isocratic"}}},
            {"jsonrpc": "2.0", "id": 6, "method": "tools/call", "params": {"name": "process_sequence", "arguments": {"project": project("spline")}}},
        ]
        code, out, err = run(["mcp"], "".join(json.dumps(a) + "\n" for a in asks))
        answers = {a["id"]: a["result"] for a in map(json.loads, out.splitlines()) if "result" in a}
        hold("the server ends well", (code, err), (0, ""))
        hold("the server measures with the settings", [round(row[3], 1) for row in answers.get(2, {}).get("structuredContent", {}).get("rows", [])], [4.0, 7.0])
        hold("the server saves, opens and checks them", [answers.get(n, {}).get("isError") for n in (3, 4, 5)], [False, False, False])
        hold("the server names a slip", (answers.get(6, {}).get("isError"), "curve can be linear, linear_zero, quadratic, one_point, cubic, power, point_to_point, average_factor" in json.dumps(answers.get(6, {}))), (True, True))

    for b in bad:
        print(b)
    print(f"{count - len(bad)} of {count} as written down")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Holds reasons for changes made by hand, and reviews, to what they must do (docs/inside/reasons.md).

    python3 tools/cli/reasons.py --program bin/isocratic [--old target/cli-rust/target/release/isocratic.real]

1.0 has no reasons, so no tape can speak for them. This does: a reason and a review are given with `save` and with the
tool `save_project`, the file is checked, opened and saved again, and `process`, `verify`, the short answers and the
command `reasons` are held to what they must say. A reason must survive sorting of the runs and be lost by an edit that
was altered, an agent must show as an agent, and text made to hurt (line breaks, control characters, quotes, marks
that turn the reading direction, a formula, a script) must be kept in the file and shown safely as text, CSV and HTML.
With --old, 1.0 itself is asked whether it finds the saved files whole. About ten seconds.
"""
import argparse, csv, io, json, os, subprocess, sys, tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import settings as made_up

HOSTILE = 'line one\nline two\t"quoted", it\'s; \x1b[31mred\x07 \u202egnp.exe\u200f <script>alert(1)</script> &amp; '
FORMULA = '=HYPERLINK("http://example.invalid","click")'
STEERS = ["\x1b", "\x07", "\u202e", "\u200f"]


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

    def there(name):
        return os.path.exists(os.path.join(home, name))

    def listed(name):
        code, out, err = run(["reasons", name, "--json"])
        return json.loads(out) if code == 0 else {"refused": err, "changes": []}

    def trail(saved):
        return [t["entry"] for t in saved["trail"]]

    text = lambda v: json.dumps(v, separators=(",", ":"), ensure_ascii=False)
    flat = lambda t: " ".join(t.split())

    with tempfile.TemporaryDirectory() as home:
        made_up.trace(home, "blank.csv", 0)
        for n, amount in enumerate(made_up.AMOUNTS, 1):
            made_up.trace(home, f"std{n}.csv", amount)
        made_up.trace(home, "sample.csv", 15, [(9.0, 40, 0.06), (10.5, 0.4, 0.05)])
        ghost = {"kind": "remove", "start_min": 8.5, "end_min": 9.5}
        noise = {"kind": "remove", "start_min": 10.2, "end_min": 10.8}
        plain = made_up.project()
        edited = made_up.project()
        edited["runs"][6]["edits"] = [ghost, noise]
        edited["runs"][6]["skip"] = ["B"]
        write("plain.json", plain)
        write("edited.json", edited)

        # Before any reason: the answers count the changes, and a project without any says nothing new.
        code, out, err = run(["process", "edited.json"])
        hold("process counts the changes made by hand", ("\nChanges by hand\n  - 3 changes by hand, 3 without a reason\n" in out, "Reasons:       isocratic reasons edited.json\n" in out), (True, True))
        whole = json.loads(run(["process", "edited.json", "--json"])[1])
        hold("and for a program", whole.get("hand_changes"), {"by_hand": 3, "missing": 3, "review": None, "in_words": "3 changes by hand, 3 without a reason"})
        short = json.loads(run(["process", "edited.json", "--summary"])[1])
        hold("and in the short answer", (short.get("hand_changes") or {}).get("in_words"), "3 changes by hand, 3 without a reason")
        code, out, err = run(["process", "plain.json"])
        hold("a project with no change by hand says nothing of it", ("by hand" in out, "isocratic reasons" in out, "hand_changes" in run(["process", "plain.json", "--json"])[1], "hand_changes" in run(["process", "plain.json", "--summary"])[1]), (False, False, False, False))
        code, out, err = run(["reasons", "edited.json"])
        hold("reasons lists each change and how to give one", (code, out.count("No reason yet"), 'To give one:   isocratic save edited.json new.isocratic --reason "7.1: why"' in out), (0, 3, True))

        # What cannot be kept is refused in the engine's words, and nothing is written.
        slips = [
            (["--reason", "7.1: ghost of the wash", "--review", "seen"], "isocratic: 2 changes made by hand without a reason. First: run 7, no peak from 10.2 to 10.8 min.\n"),
            (["--reason", "7.9: there is none"], "isocratic: Run 7 has no change 9 made by hand.\n"),
            (["--reason", "9.1: there is none"], "isocratic: Run 9 has no change 1 made by hand.\n"),
            (["--reason", "7.1:   "], "isocratic: Run 7, change 1: write the reason in words.\n"),
            (["--reason", "7.1: once", "--reason", "7.1: twice"], "isocratic: Run 7, change 1 has two reasons here. Give one.\n"),
            (["--reason", "7.1: " + "x" * 2001], "isocratic: Run 7, change 1: a reason has at most 2000 bytes.\n"),
            (["--reason", "the ghost"], 'isocratic: --reason is written run.change: why, as in --reason "2.1: carryover from the wash"\n'),
            (["--reason", "0.1: nothing"], 'isocratic: --reason is written run.change: why, as in --reason "2.1: carryover from the wash". Runs and changes count from 1\n'),
        ]
        for words, why in slips:
            hold(f"refused: {' '.join(words)[:40]}", (run(["save", "edited.json", "no.isocratic"] + words)[1:], there("no.isocratic")), (("", why), False))
        write("slip.json", [{"run": 7, "change": 1, "reason": "why", "by": "me"}])
        hold("a list of reasons with a word it does not take", run(["save", "edited.json", "no.isocratic", "--reasons", "slip.json"])[2], 'isocratic: reasons[0] has no option "by". It takes: change, reason, run\n')

        # Kept: two by the short form, one from a list, and a review after them.
        write("more.json", [{"run": 7, "change": 3, "reason": "B is not in this sample"}])
        code, out, err = run(["save", "edited.json", "kept.isocratic", "--reason", "7.1: ghost of the wash", "--reason", "7.2: noise", "--reasons", "more.json", "--review", "all runs seen"])
        hold("save with reasons and a review", (code, err, out.split("\n")[2:]), (0, "", ["Reasons kept: 3", "Review recorded. This records a name that somebody typed. It is not an electronic signature.", "3 changes by hand, each with a reason", ""]))
        saved = read("kept.isocratic")
        hold("the trail holds them before the save", [e["action"] for e in trail(saved)][-3:], ["Give reason", "Review", "Save project"])
        hold("the review holds the seal of what was written", trail(saved)[-2].get("reviewed"), trail(saved)[-1].get("contents"))
        code, out, err = run(["verify", "kept.isocratic"])
        hold("verify finds it whole and says so", (code, flat(out).startswith("entries: 10 files: 7 intact: yes by hand: 3 changes by hand, each with a reason. Reviewed by command line on "), out.rstrip().endswith("and nothing was changed since")), (0, True, True))
        now = listed("kept.isocratic")
        hold("each change has its reason", [(c["run"], c["reason"], c["who"], c["by_agent"], c["entry"]) for c in now["changes"]], [(7, "ghost of the wash", "command line", False, 8), (7, "noise", "command line", False, 8), (7, "B is not in this sample", "command line", False, 8)])
        hold("the review stands after reopening", (now.get("missing"), (now.get("review") or {}).get("current"), (now.get("review") or {}).get("by_agent"), (now.get("review") or {}).get("detail")), (0, True, False, "all runs seen"))
        code, out, err = run(["process", "kept.isocratic"])
        hold("process says so too", "each with a reason. Reviewed by command line on" in flat(out) and "and nothing was changed since" in flat(out), True)

        # Opened and saved again: letter for letter, and the reasons and the review are still there.
        hold("save the saved file", run(["save", "kept.isocratic", "again.isocratic"])[0], 0)
        second = read("again.isocratic")
        hold("method and runs come back letter for letter", (text(second["method"]) == text(saved["method"]), text(second["runs"]) == text(saved["runs"]), second["trail"][:len(saved["trail"])] == saved["trail"]), (True, True, True))
        after = listed("again.isocratic")
        hold("reasons and review after the second save", ([c["reason"] for c in after["changes"]], (after.get("review") or {}).get("current"), run(["verify", "again.isocratic"])[0]), (["ghost of the wash", "noise", "B is not in this sample"], True, 0))
        # A newer reason stands in place of the older one, and both stay in the trail.
        hold("a newer reason", run(["save", "again.isocratic", "newer.isocratic", "--reason", "7.2: baseline noise, seen in the blank too"])[0], 0)
        newer = listed("newer.isocratic")
        hold("stands in place of the older", ([c["reason"] for c in newer["changes"]], sum(1 for e in trail(read("newer.isocratic")) if e["action"] == "Give reason"), (newer.get("review") or {}).get("current")), (["ghost of the wash", "baseline noise, seen in the blank too", "B is not in this sample"], 2, True))

        # A reason belongs to the trace and the change: sorting keeps it, altering the edit loses it.
        light = [{k: v for k, v in r.items() if k not in ("data", "also")} for r in saved["runs"]]
        ask = lambda runs: json.loads(run(["calculate", "hand_changes", json.dumps({"method": saved["method"], "runs": runs, "trail": saved["trail"]}), "--json"])[1])
        turned = ask(list(reversed(light)))
        hold("the runs sorted the other way keep every reason", ([(c["run"], c["reason"]) for c in turned["changes"]], turned["missing"]), ([(1, "ghost of the wash"), (1, "noise"), (1, "B is not in this sample")], 0))
        hold("and the review no longer stands, since the runs changed", turned["review"]["current"], False)
        altered = json.loads(json.dumps(light))
        altered[6]["edits"][0]["end_min"] = 9.6
        hold("an edit that was altered has no reason, the others keep theirs", [c["reason"] for c in ask(altered)["changes"]], [None, "noise", "B is not in this sample"])

        # Save itself changes what is written: rules beside the runs put their edits first.
        ruled = made_up.project(blank="latest", rules=[{"kind": "smallest_area", "area": 0.5}])
        ruled["rules"] = [dict(ghost)]
        ruled["runs"][6]["edits"] = [noise]
        write("ruled.json", ruled)
        code, out, err = run(["save", "ruled.json", "ruled.isocratic", "--reason", "7.1: noise", "--review", "seen with its rules"])
        hold("a reason and a review with a blank, rules of the method and rules beside the runs", (code, err), (0, ""))
        now = listed("ruled.isocratic")
        mine = [c for c in now["changes"] if c["run"] == 7]
        hold("the reason is on the change made by hand, which the rules moved one on", [(c["change"], c["rule"], c["reason"]) for c in mine], [(ghost, 1, None), (noise, None, "noise")])
        hold("nothing is missing and the review stands after reopening", (now.get("missing"), (now.get("review") or {}).get("current"), run(["verify", "ruled.isocratic"])[0]), (0, True, 0))
        hold("a count past the changes of the project is refused in the count that was given", run(["save", "ruled.json", "no.isocratic", "--reason", "7.2: no such"])[2], "isocratic: Run 7 has no change 2 made by hand.\n")

        # Text made to hurt: kept as it is, shown safely.
        long = HOSTILE + "z" * (2000 - len(HOSTILE.encode()))
        write("hurt.json", [{"run": 7, "change": 1, "reason": long}, {"run": 7, "change": 2, "reason": FORMULA}, {"run": 7, "change": 3, "reason": "plain"}])
        hold("2000 bytes of it are kept", (len(long.encode()), run(["save", "edited.json", "hurt.isocratic", "--reasons", "hurt.json", "--review", "<b>seen</b>"])[0], run(["verify", "hurt.isocratic"])[0]), (2000, 0, 0))
        given = [e for e in trail(read("hurt.isocratic")) if e["action"] == "Give reason"][0]
        hold("the file holds every character", [r["reason"] for r in given["reasons"]], [long, FORMULA, "plain"])
        for words in (["reasons", "hurt.isocratic"], ["reasons", "hurt.isocratic", "--csv"], ["reasons", "hurt.isocratic", "--json"], ["process", "hurt.isocratic"], ["verify", "hurt.isocratic"]):
            out = run(words)[1]
            hold(f"nothing steers a terminal: {' '.join(words)}", ([s for s in STEERS if s in out], [c for c in out if ord(c) < 32 and c not in "\n"]), ([], []))
        out = run(["reasons", "hurt.isocratic"])[1]
        hold("as text it reads on, in lines that fit", ("Reason: line one line two" in out and "Note of the review: <b>seen</b>" in out, max(len(l) for l in out.split("\n")) <= 2000, "<script>alert(1)</script>" in out), (True, True, True))
        hold("as JSON every character comes back", [c["reason"] for c in listed("hurt.isocratic")["changes"]], [long, FORMULA, "plain"])
        hold("a table in a new file", run(["reasons", "hurt.isocratic", "hurt.csv"])[1], "Saved hurt.csv with 3 rows\n")
        with open(os.path.join(home, "hurt.csv"), newline="", encoding="utf-8-sig") as f:
            rows = list(csv.reader(f))
        hold("as CSV it is three rows of ten cells, the text in one cell", ([len(r) for r in rows], rows[0][5], rows[1][5] == long, rows[3][5]), ([10] * 4, "reason", True, "plain"))
        hold("and a text that a spreadsheet would run has a quote in front", rows[2][5], "'" + FORMULA)
        printed = list(csv.reader(io.StringIO(run(["reasons", "hurt.isocratic", "--csv"])[1])))
        hold("printed CSV parts the same way", ([len(r) for r in printed], printed[2][5]), ([10] * 4, "'" + FORMULA))
        hold("a file is never replaced", run(["reasons", "hurt.isocratic", "hurt.csv"])[0], 1)
        hold("a page in a new file", run(["reasons", "hurt.isocratic", "hurt.html"])[1], "Saved hurt.html with 3 rows\n")
        with open(os.path.join(home, "hurt.html"), encoding="utf-8") as f:
            page = f.read()
        hold("as HTML the text is text: no tag of its own, no steering character, its lines kept", ("<script" in page, "<b>" in page, [s for s in STEERS if s in page], [c for c in page if ord(c) < 32 and c != "\n"]), (False, False, [], []))
        hold("and all of it is there", ("line one<br>line two &quot;quoted&quot;, it&#39;s; " in page, "&lt;script&gt;alert(1)&lt;/script&gt; &amp;amp; " + "z" * 50 in page, "=HYPERLINK(&quot;http://example.invalid&quot;,&quot;click&quot;)" in page, "Note of the review: &lt;b&gt;seen&lt;/b&gt;" in page, "default-src 'none'" in page), (True, True, True, True, True))
        # The report is 1.0's and shows no reasons. The page to print is the engine's and shows them, as text alone.
        for words, name in ((["report", "hurt.isocratic", "report.html"], "report.html"), (["printout", "hurt.isocratic", "print.html"], "print.html")):
            hold(f"{words[0]} of it", run(words)[0], 0)
            with open(os.path.join(home, name), encoding="utf-8") as f:
                other = f.read()
            hold(f"{words[0]}: no tag of the text in it", ("<script>alert" in other, "&lt;script&gt;alert(1)" in other, [s for s in STEERS if s in other]), (False, words[0] == "printout", []))

        # An agent may give reasons and record a review. Both say that an agent did.
        ask = {"project_file": "edited.json", "save_as": "agent.isocratic", "for_person": "Ada", "review": "looked at by the agent",
               "reasons": [{"run": 7, "change": 1, "reason": "ghost"}, {"run": 7, "change": 2, "reason": "noise"}, {"run": 7, "change": 3, "reason": "not there"}]}
        asks = [
            {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "Ada", "version": "1"}}},
            {"jsonrpc": "2.0", "method": "notifications/initialized"},
            {"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "save_project", "arguments": ask}},
            {"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "save_project", "arguments": dict(ask, save_as="no.isocratic", reasons=ask["reasons"][:1])}},
            {"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "calculate", "arguments": {"calculation": "hand_changes", "project_file": "agent.isocratic"}}},
        ]
        code, out, err = run(["mcp"], "".join(json.dumps(a) + "\n" for a in asks))
        answers = {a.get("id"): a for a in (json.loads(l) for l in out.split("\n") if l.strip())}
        hold("the tool saves with reasons and a review", (answers.get(2, {}).get("result", {}).get("isError"), run(["verify", "agent.isocratic"])[0]), (False, 0))
        hold("and is refused a review while a change has no reason", (answers.get(3, {}).get("result", {}).get("isError"), "2 changes made by hand without a reason" in json.dumps(answers.get(3)), there("no.isocratic")), (True, True, False))
        now = listed("agent.isocratic")
        hold("an agent that calls itself Ada, for Ada, shows as an agent", ([(c["who"], c["by_agent"]) for c in now["changes"]], ((now.get("review") or {}).get("who"), (now.get("review") or {}).get("by_agent"), (now.get("review") or {}).get("current"))), ([("agent: Ada", True)] * 3, ("agent: Ada", True, True)))
        said = (answers.get(4, {}).get("result", {}).get("structuredContent") or {})
        hold("the agent reads the same", (said.get("missing"), (said.get("review") or {}).get("by_agent")), (0, True))
        hold("the review in words names the agent", "Reviewed by agent: Ada on" in flat(run(["verify", "agent.isocratic"])[1]), True)
        code, out, err = run(["call", "save_project", "-"], json.dumps(dict(ask, save_as="called.isocratic")))
        hold("isocratic call is an agent too", (code, [c["by_agent"] for c in listed("called.isocratic")["changes"]]), (0, [True] * 3))
        # A person reviews it afterwards: the newest review is the person's.
        hold("a person reviews after the agent", run(["save", "agent.isocratic", "person.isocratic", "--review", "checked by hand"])[0], 0)
        now = listed("person.isocratic")
        hold("the newest review is the person's, the reasons are still the agent's", ((now.get("review") or {}).get("by_agent"), (now.get("review") or {}).get("current"), [c["by_agent"] for c in now["changes"]]), (False, True, [True] * 3))

        # Help, schema and completions know it.
        helped = run(["help", "save"])[1]
        hold("help save", [w for w in ["--reason <run.change: why>", "--reasons <reasons.json>", "--review <note>"] if w not in helped], [])
        hold("help reasons", ("Every change made by hand" in run(["help", "reasons"])[1], "reasons" in run(["help"])[1]), (True, True))
        tool = json.loads(run(["schema", "tool:save_project"])[1])["inputSchema"]["properties"]
        hold("the tool's schema", (sorted(tool["reasons"]["items"]["properties"]), tool["review"]["type"]), (["change", "reason", "run"], "string"))
        for shell in ["bash", "zsh", "fish"]:
            words = run(["completions", shell])[1]
            hold(f"completions for {shell}", ("reasons" in words, "review" in words), (True, True))
        hold("the calculation says an agent's mark", "by_agent" in json.dumps(listed("kept.isocratic")), True)

        if old:
            for name in ["kept.isocratic", "again.isocratic", "newer.isocratic", "ruled.isocratic", "hurt.isocratic", "agent.isocratic", "person.isocratic"]:
                hold(f"1.0 finds {name} whole", run(["verify", name], by=old)[0], 0)
            theirs = json.loads(run(["process", "kept.isocratic", "--json"], by=old)[1])
            ours = json.loads(run(["process", "kept.isocratic", "--json"])[1])
            hold("1.0 reads the same peaks and amounts from it", ([made_up.places(r) for r in ours["runs"]], [made_up.amounts(r) for r in ours["runs"]]), ([made_up.places(r) for r in theirs["runs"]], [made_up.amounts(r) for r in theirs["runs"]]))

    for b in bad:
        print(b)
    print(f"{count - len(bad)} of {count} as written down")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()

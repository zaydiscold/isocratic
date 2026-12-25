#!/usr/bin/env python3
"""Holds what this version adds to the command line of 1.0 to answers written down here.

    python3 tools/cli/added.py --program bin/isocratic

replay.py and own_tests.sh hold the program against 1.0. The commands `figure`, `printout` and `calculate` and the
tools `export_figure`, `print_report` and `calculate` are not in 1.0, so no tape can speak for them: this does, with a
made-up run and the answers below. A few seconds.
"""
import argparse, json, math, os, subprocess, sys, tempfile, xml.dom.minidom

CORRECT = '{"references":[[1,2],[3,5],[7,7]],"times":[1,2,3,5,7]}'
CORRECTED = [[1.0, 2.0], [2.0, 3.5], [3.0, 5.0], [5.0, 6.0], [7.0, 7.0]]
# The names of the calculations are the engine's own list: tools/cli/operations.py holds them.


COLUMNS = ["sample", "role", "file", "compound", "retention", "area", "height", "area_percent", "amount", "error_percent", "content", "percent_of_label", "tailing", "plates", "resolution"]
SECTIONS = ["peaks", "curves", "repeats", "charts", "method"]


def out_of(answer):
    return answer[1]


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--program", required=True)
    program = os.path.abspath(p.parse_args().program)
    bad = []
    count = 0

    def run(words, given=None):
        r = subprocess.run([program] + words, input=given, capture_output=True, text=True, cwd=home, timeout=60)
        return r.returncode, r.stdout, r.stderr

    def hold(what, got, want):
        nonlocal count
        count += 1
        if got != want:
            bad.append(f"{what}\n  got   {got!r}\n  wanted {want!r}")

    with tempfile.TemporaryDirectory() as home:
        with open(os.path.join(home, "s.csv"), "w") as f:
            f.write("time,signal\n")
            for i in range(601):
                t = i / 100
                f.write("%.2f,%.4f\n" % (t, 50 * math.exp(-(((t - 2) / 0.05) ** 2) / 2) + 20 * math.exp(-(((t - 4) / 0.08) ** 2) / 2)))

        # The command.
        hold("figure of one run", run(["figure", "s.csv"]), (0, "Saved s-figure.svg\n", ""))
        svg = xml.dom.minidom.parse(os.path.join(home, "s-figure.svg"))
        hold("the figure is a picture with a trace", svg.documentElement.tagName == "svg" and len(svg.getElementsByTagName("path")) > 0, True)
        hold("no figure is written over", run(["figure", "s.csv"]), (1, "", "isocratic: s-figure.svg already exists. Name another: isocratic figure s.csv new.svg\n"))
        code, out, err = run(["figure", "s.csv", "s.csv", "two.svg", "--offset", "5", "--title", "Two <runs>", "--json"])
        hold("figure for programs", (code, json.loads(out) if code == 0 else out, err), (0, {"axis": "min", "runs": 2, "saved": "two.svg", "units": "units", "vertical": [-1.65, 60.5]}, ""))
        hold("a title cannot become markup", "Two &lt;runs&gt;" in open(os.path.join(home, "two.svg")).read(), True)
        hold("-o names the figure", run(["figure", "s.csv", "-o", "named.svg"]), (0, "Saved named.svg\n", ""))
        hold("figure without a run", run(["figure"]), (2, "", "isocratic: figure needs a file: isocratic figure <file> [up to five more] [new.svg]. isocratic help figure says more\n"))
        hold("a figure is SVG", run(["figure", "s.csv", "out.png"]), (2, "", "isocratic: a figure is saved as SVG. Name it out.svg\n"))
        hold("half a range", run(["figure", "s.csv", "--low", "1"]), (2, "", "isocratic: give --low and --high together\n"))
        hold("half a magnified part", run(["figure", "s.csv", "--inset-low", "1", "--inset-high", "2", "x.svg"]), (2, "", "isocratic: a magnified part needs --inset-from and --inset-to\n"))
        hold("a range that runs backwards", run(["figure", "s.csv", "--from", "5", "--to", "2", "x.svg"]), (1, "", "isocratic: Choose an increasing interval within the trace\n"))
        hold("a run that is not there", run(["figure", "none.csv"])[0], 1)
        hold("nothing is left behind by a refusal", sorted(os.listdir(home)), ["named.svg", "s-figure.svg", "s.csv", "two.svg"])
        hold("help knows the command", run(["help", "figure"])[1].startswith("isocratic figure <file> [up to five more] [new.svg] [options]\n"), True)

        # The page to print, of the sequence that comes with the program.
        code, out, err = run(["printout", "demo"])
        hold("printout to standard output", (code, out.startswith("<!doctype html><html lang=\"en\">"), out.endswith("</body></html>\n"), "<h2>Calibration" in out or "curve" in out.lower(), err), (0, True, True, True, ""))
        code, out, err = run(["printout", "demo", "p.html", "--columns", ",".join(COLUMNS), "--sections", ",".join(SECTIONS), "--json"])
        hold("printout with every column and part", (code, json.loads(out) if code == 0 else out, err), (0, {"runs": 14, "saved": "p.html"}, ""))
        page = open(os.path.join(home, "p.html")).read()
        hold("the page holds a chart for every run", page.count("<svg") >= 14 and page.endswith("</body></html>"), True)
        hold("no page is written over", run(["printout", "demo", "p.html"]), (1, "", "isocratic: p.html already exists. Choose another name\n"))
        hold("a column it has not", run(["printout", "demo", "--columns", "nothing"]), (1, "", f"isocratic: Unknown choice in columns. Choose from {', '.join(COLUMNS)}\n"))
        hold("a column twice", run(["printout", "demo", "--columns", "sample,sample"]), (1, "", "isocratic: Choose sample only once in columns\n"))
        short = run(["printout", "demo", "--sections", "none"])
        hold("no parts beside the results", (short[0], 0 < len(short[1]) < len(out_of(run(["printout", "demo"])))), (0, True))
        hold("printout without a project", run(["printout"]), (2, "", "isocratic: printout needs a project: isocratic printout <project> [new.html]. isocratic help printout says more\n"))
        hold("a page is HTML", run(["printout", "demo", "q.pdf"]), (1, "", "isocratic: q.pdf: the new file needs a plain name ending in .html\n"))
        os.remove(os.path.join(home, "p.html"))

        # The calculations.
        code, out, err = run(["calculate", "correct_times", CORRECT, "--json"])
        hold("calculate from the command line", (code, json.loads(out).get("old_new_min") if code == 0 else out, err), (0, CORRECTED, ""))
        hold("calculate without a name", run(["calculate"]), (2, "", "isocratic: calculate needs the name of a calculation: isocratic calculate <calculation> [request.json]. isocratic help calculate says more\n"))
        hold("a calculation that wants more", run(["calculate", "windows"]), (1, "", "isocratic: Please give times\n"))

        # The tools, one start each.
        def call(tool, request):
            code, out, err = run(["call", tool, "-"], json.dumps(request))
            return code, json.loads(out), err

        hold("tool calculate", call("calculate", {"calculation": "correct_times", "request": json.loads(CORRECT)})[:2], (0, {"old_new_min": CORRECTED, "references": [[1, 2], [3, 5], [7, 7]]}))
        names = ", ".join(json.loads(run(["schema", "calculate"])[1])["calculations"])
        said = f'calculation can be {names}, not the text "window". isocratic schema tool:calculate shows what it takes'
        hold("tool calculate, a name it has not", call("calculate", {"calculation": "window"}), (1, {"error": said}, f"isocratic: {said}\n"))
        hold("tool export_figure", call("export_figure", {"files": ["s.csv"], "save_as": "t.svg", "title": "One"}), (0, {"axis": "min", "runs": 1, "saved": "t.svg", "units": "units", "vertical": [-1.5, 55.0]}, ""))
        hold("tool export_figure writes over nothing", call("export_figure", {"files": ["s.csv"], "save_as": "t.svg"})[:2], (1, {"error": "t.svg already exists. Choose another name"}))
        hold("tool export_figure writes SVG only", call("export_figure", {"files": ["s.csv"], "save_as": "t.png"})[:2], (1, {"error": "t.png: the new file needs a plain name ending in .svg"}))
        hold("tool export_figure needs a run", call("export_figure", {"files": [], "save_as": "u.svg"})[:2], (1, {"error": "files is an empty list. isocratic schema tool:export_figure shows what it takes"}))
        hold("tool export_figure knows its options", call("export_figure", {"files": ["s.csv"], "save_as": "w.svg", "nonsense": 1})[:2], (1, {"error": 'export_figure has no option "nonsense". It takes: files, from, inset, offset, save_as, signal, time_unit, title, to, vertical. isocratic schema tool:export_figure shows what it takes'}))

        hold("tool print_report", call("print_report", {"project_file": "demo", "save_as": "r.html", "columns": ["sample", "amount"], "sections": []}), (0, {"runs": 14, "saved": "r.html"}, ""))
        hold("tool print_report knows its columns", call("print_report", {"project_file": "demo", "save_as": "z.html", "columns": ["nothing"]})[0], 1)
        hold("tool print_report writes over nothing", call("print_report", {"project_file": "demo", "save_as": "r.html"})[:2], (1, {"error": "r.html already exists. Choose another name"}))

        # A project may not name files outside its folder unless the call allows it: the rule that
        # 1.0's test holds every tool with project_file to, which cannot know this tool.
        os.mkdir(os.path.join(home, "sub"))
        with open(os.path.join(home, "sub", "p.json"), "w") as f:
            json.dump({"runs": [{"file": "../s.csv"}]}, f)
        code, said, err = call("print_report", {"project_file": "sub/p.json", "save_as": "fenced.html"})
        hold("tool print_report keeps a project to its folder", (code, "outside its own folder: ../s.csv" in said["error"], "pass allow_outside: true" in said["error"], os.path.exists(os.path.join(home, "fenced.html"))), (1, True, True, False))
        hold("tool print_report goes outside when allowed", call("print_report", {"project_file": "sub/p.json", "save_as": "fenced.html", "allow_outside": True}), (0, {"runs": 1, "saved": "fenced.html"}, ""))

        # The server: the tools of 1.0 in their order, then the three new ones, and they answer.
        asks = [
            {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "added", "version": "1"}}},
            {"jsonrpc": "2.0", "method": "notifications/initialized"},
            {"jsonrpc": "2.0", "id": 2, "method": "tools/list"},
            {"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "export_figure", "arguments": {"files": ["s.csv", "s.csv"], "save_as": "v.svg", "offset": 5}}},
            {"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "calculate", "arguments": {"calculation": "correct_times", "request": json.loads(CORRECT)}}},
            {"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {"name": "print_report", "arguments": {"project_file": "demo", "save_as": "served.html", "sections": ["peaks"]}}},
        ]
        code, out, err = run(["mcp"], "".join(json.dumps(a) + "\n" for a in asks))
        answers = {a["id"]: a for a in map(json.loads, out.splitlines())}
        names = [t["name"] for t in answers[2]["result"]["tools"]]
        hold("the server ends well", (code, err), (0, ""))
        hold("the server lists 28 tools, the three new ones last", (len(names), names[25:]), (28, ["export_figure", "calculate", "print_report"]))
        hold("the server writes a page", answers[5]["result"]["structuredContent"], {"runs": 14, "saved": "served.html"})
        hold("the server draws a figure", answers[3]["result"]["structuredContent"], {"axis": "min", "runs": 2, "saved": "v.svg", "units": "units", "vertical": [-1.65, 60.5]})
        hold("the server calculates", (answers[4]["result"]["isError"], answers[4]["result"]["structuredContent"]["old_new_min"]), (False, CORRECTED))

    for b in bad:
        print(b)
    print(f"{count - len(bad)} of {count} as written down")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()

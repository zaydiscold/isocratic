"""Independent checks of saved calculations. Build ask.main into bin/ask first."""
import base64
import io
import json
import math
import subprocess
import tempfile
import zipfile
from pathlib import Path


def ask(*calls):
    with tempfile.TemporaryDirectory(dir="target") as directory:
        src, dst = (Path(directory) / name for name in ("in", "out"))
        src.write_text("".join(json.dumps(q, allow_nan=False) + "\n" for q in calls))
        subprocess.run(["bin/ask", src, dst], check=True, timeout=120)
        results = list(map(json.loads, dst.read_text().splitlines()))
        assert len(results) == len(calls)
        return results


def trace(folder, heights, other=(), units="mAU"):
    path = folder / f"{len(list(folder.iterdir()))}.csv"
    def triangle(t, values):
        return sum(h * max(0, 1 - abs(t - 1.5 - 2*i)*2) for i, h in enumerate(values))
    with path.open("w") as f:
        print("time (min),A (mAU)" + (f",B ({units})" if other else ""), file=f)
        for i in range(200*(2*len(heights)+1)+1):
            t = i / 200
            print(t, (2*t if other else 0) + triangle(t, heights), *([t + triangle(t, other)] if other else []),
                  sep=",", file=f)
    return dict(op="open", params=dict(name=path.name, time_unit="min"), file=str(path))


def process(compounds, runs, calibration=None, **settings):
    method = dict(integration=dict(peak_width_min=.3, widening=0), compounds=compounds,
                  calibration=calibration or dict(weight="none"), **settings)
    return dict(op="process", params=dict(method=method, runs=runs))


def same(actual, expected):
    assert math.isclose(actual, expected, rel_tol=1e-8, abs_tol=1e-8), (actual, expected)


def replay(opened, query, original):
    saved = original["ok"]["method_record"]["method"]
    copy = dict(query["params"], method=saved)
    again = ask(*opened, dict(op="process",params=copy))[-1]
    assert again == original


def qualifiers(folder):
    opened = [trace(folder, [h], [k]) for h, k in [(10, 4), (20, 12), (30, 15), (30, 22), (2, 1)]]
    opened += [trace(folder, [30]), trace(folder, [30], [15], "AU")]
    rows = [dict(id=i, role="standard", amount=i) for i in (1, 2)]
    analyte = dict(name="X", retention_min=1.5, qualifiers=[dict(signal="B", absolute=.11)])
    runs = rows + [dict(id=3), dict(id=4), dict(id=6), dict(id=3, blank=5),
                   dict(id=3, edits=[dict(kind="remove", start_min=1, end_min=2)])]
    def query(r):
        return process([analyte], r, dict(curve="linear_zero", weight="none"))
    q = query(runs)
    a, b, bad, units, repeat = ask(*opened, q, query(runs[::-1]), query(rows+[dict(id=6, role="standard", amount=3),dict(id=3)]), query(rows+[dict(id=7)]), q)[-5:]
    assert a == repeat
    for reply, reverse in ((a, False), (b, True)):
        assert "ok" in reply, reply.get("error")
        run = reply["ok"]["runs"][::(-1 if reverse else 1)]
        same(run[2]["amounts"][0]["amount"], 3)
        same(run[5]["amounts"][0]["amount"], 2.8)
        for i in [3, 4, 6]:
            assert run[i]["amounts"][0]["amount"] is None and run[i]["amounts"][0]["note"]
        same(run[3]["peaks"][0]["area"], 30*60/2)
        evidence = reply["ok"]["method_record"]["runs"][::(-1 if reverse else 1)]
        same(evidence[2]["detail"]["expected"], (.4+.6)/2)
        same(evidence[5]["detail"]["ratio"], 14/28)
    for reply in [bad, units]:
        assert reply["ok"]["runs"][-1]["amounts"][0]["amount"] is None
    print("Qualifiers, edits, blanks, missing signal, failed standard, units and both orders passed.")


def markers(folder):
    data = [[2*x, 6*x, 0, 1, 2] for x in (1, 2, 3)] + [[12, 18, 12, 3, 2]]
    opened = [trace(folder, row) for row in data]
    compounds = [dict(name=name, retention_min=1.5+2*i) for i, name in enumerate("ABCIJ")]
    compounds[0].update(internal="I")
    compounds[1].update(internal="J")
    compounds[2].update(internal="I", curve="A", factor=2)
    rows = [dict(id=i, role="standard", amounts=dict(A=i, B=i, I=1, J=1)) for i in (1, 2, 3)]
    rows.append(dict(id=4, amounts=dict(I=1, J=1)))
    query = process(compounds, rows)
    def peaks(i):
        return [dict(name=k, area=h*30, **({"amount": rows[i]["amounts"][k]} if k in rows[i]["amounts"] else {}))
                for k, h in zip("ABCIJ", data[i]) if h]
    direct = dict(op="internal_standards", params=dict(
        compounds=[{k:v for k,v in c.items() if k != "retention_min"} for c in compounds[:3]],
        standards=[dict(peaks=peaks(i)) for i in range(3)], peaks=peaks(3)))
    a, b, c = ask(*opened, query, direct, process(compounds[::-1], rows[::-1]))[-3:]
    for k, expected in enumerate([12/3/2, 18/2/3, 12/3/2/2]):
        same(a["ok"]["runs"][3]["amounts"][k]["amount"], expected)
        same(b["ok"]["amounts"][k]["amount"], expected)
        same(c["ok"]["runs"][0]["amounts"][4-k]["amount"], expected)
    replay(opened, query, a)
    excluded = process(compounds, [dict(rows[0], skip=["I"]), *rows[1:]])
    failed = ask(*opened, excluded)[-1]["ok"]["runs"][-1]["amounts"]
    assert failed[0]["amount"] is None and failed[2]["amount"] is None
    same(failed[1]["amount"], 3)
    print("Two markers and a borrowed curve agreed in both orders.")


def options(folder):
    from statistics import mean, variance
    known = [(1, 9), (1, 11), (2, 18), (2, 20), (2, 22), (3, 29), (3, 35)]
    opened = [trace(folder, [a, 100-a]) for x, a in known+[(0, 25)]]
    standards = [dict(amount=x, area=a, total_area=100) for x, a in known]
    source = dict(sequence="May", signal="A", units="mAU", unit="mg/L",
                  standards=[dict(compound="X", **s) for s in standards])
    rows = [dict(id=i+1, role="standard", amount=x) for i, (x, _) in enumerate(known)]
    sample = dict(id=len(opened))
    queries, targets = [], []
    for mode in ["means", "injections"]:
        for weight in ["none", "inverse_variance", "inverse_rsd"]:
            pts = []
            for x in [1, 2, 3]:
                a = [y for k, y in known if k == x]
                w = {"none": 1, "inverse_variance": (len(a) if mode == "means" else 1) / variance(a),
                     "inverse_rsd": mean(a)/math.sqrt(variance(a))}[weight]
                pts += [(x, y, w) for y in ([mean(a)] if mode == "means" else a)]
            wx, wy, wxx, wxy, sw = [sum(v) for v in zip(*[(w*x, w*y, w*x*x, w*x*y, w) for x, y, w in pts])]
            slope = (sw*wxy-wx*wy)/(sw*wxx-wx**2)
            intercept = (wy-slope*wx)/sw
            residual = sum(w*(y-slope*x-intercept)**2 for x,y,w in pts)
            spread = sum(w*(y-wy/sw)**2 for x,y,w in pts)
            targets.append(((25-intercept)/slope, 1-residual/spread))
            opts = dict(replicates=mode, weight=weight, basis="relative_area")
            queries.append(dict(op="calibration_options", params=dict(sequence="May", standards=standards,
                samples=[dict(name="x",area=25,total_area=100)], **opts)))
            for external in (True, False):
                cal = dict(unit="mg/L", **opts)
                if external:
                    cal["source"] = source
                queries.append(process([dict(name="X", retention_min=1.5)],
                    [sample] if external else rows+[sample], cal, limits=dict(min_r2=None)))
    replies = ask(*opened, *queries)[len(opened):]
    for i, (expected, r2) in enumerate(targets):
        same(replies[3*i]["ok"]["amounts"][0]["amount"], expected)
        for j in (1, 2):
            a = replies[3*i+j]["ok"]["runs"][-1]["amounts"][0]
            same(replies[3*i+j]["ok"]["curves"][0]["fit"]["r2"], r2)
            same(a["amount"], expected)
            assert a["sequence"] == ("May" if j == 1 else "This sequence")
    replay(opened, queries[-2], replies[-2])
    params = queries[4]["params"]
    report, book = ask(*opened, dict(op="print_report", params=params),
                       dict(op="export", params=dict(kind="xlsx", **params)))[-2:]
    assert "May" in report["ok"]["html"] and "inverse_variance" in report["ok"]["html"]
    with zipfile.ZipFile(io.BytesIO(base64.b64decode(book["ok"]["files"][0]["data"]))) as z:
        xml = b"".join(z.read(path) for path in z.namelist() if path.startswith("xl/worksheets/"))
        assert b"May" in xml and b"inverse_variance" in xml
    print("Six weighted regressions agreed with local and imported standards and calibration_options.")


def groups(folder):
    opened = [trace(folder, [x, 2*x]) for x in (1, 2, 3, 2)]
    spec = dict(members=["A"], windows=[dict(start_min=1,end_min=3.5),dict(start_min=3.5,end_min=4)])
    rows = [dict(id=i, role="standard", amount=i) for i in (1,2,3)]+[dict(id=4)]
    query = process([dict(name="A",retention_min=1.5),dict(name="G",group=spec)],rows)
    def peaks(x):
        return [dict(id="0",name="A",area=30*x,retention_min=1.5),dict(id="1",area=60*x,retention_min=3.5)]
    direct = dict(op="calibrate_group",params=dict(name="G",peaks=peaks(2),
        standards=[dict(amount=i,peaks=peaks(i)) for i in (1,2,3)],**spec))
    a,b = ask(*opened,query,direct)[-2:]
    answer = a["ok"]["runs"][-1]["amounts"][1]
    for obj in (answer,b["ok"]):
        same(obj["amount"],2)
        same(obj["area"],180)
        assert obj["overlaps"] == 2 and obj["peaks"] == ["0","1"]
    replay(opened, query, a)
    print("Group union matched calibrate_group.")


def custom(folder):
    opened = [trace(folder,[h]) for h in [10,20]]
    rows = [dict(id=1, sample="a"),dict(id=2, sample="b", dilution=2)]
    t = dict(name="Delta", metric="area", peak="X", runs=["a","b"], statistic="difference", max=299)
    col = dict(name="Normalized", formula="peak.X.area / run.dilution", min=290, max=310)
    q = process([dict(name="X", retention_min=1.5)],rows, tests=[t],columns=[col])
    tables = [dict(name=r["sample"],peaks=[dict(name="X",area=300*r["id"])]) for r in rows]
    direct = dict(op="suitability_tests", params=dict(runs=tables,tests=[t]))
    formula = dict(op="formula_column", params=dict(
        runs=[dict(**r, values=dict(dilution=i+1)) for i,r in enumerate(tables)], formula=col["formula"]))
    a,b,c = ask(*opened,q,direct,formula)[-3:]
    got = a["ok"]
    assert got["failed"] == 1
    same(got["runs"][0]["checks"][-1]["value"],b["ok"]["tests"][0]["value"])
    for i,r in enumerate(got["runs"]):
        same(r["columns"][0]["value"],300)
        same(r["columns"][0]["value"],c["ok"]["rows"][i]["value"])
        assert r["verdict"]["state"] == "not usable"
    print("Formula, selected difference and sequence block passed.")


def spectra(folder):
    axis = list(range(210,231))
    def opened(name, vector):
        path = folder / name
        with path.open("w") as f:
            print("time (min)",*(f"{j} nm" for j in axis),sep=",",file=f)
            for i in range(601):
                t = i / 200
                print(t,*(v*max(0,1-2*abs(t-1.5)) for v in vector),sep=",",file=f)
        return dict(op="open",params=dict(name=name,time_unit="min"),file=str(path))
    values = list(range(1,22))
    different = [1]*20 + [21]
    opens = [opened("up.csv",values),opened("down.csv",different)]
    ref = dict(name="X",nm=axis,values=values,noise=0)
    q = process([dict(name="X",retention_min=1.5,reference_spectrum=ref)],[dict(id=1),dict(id=2)])
    direct = dict(op="spectrum_match",params=dict(run=2,start_min=.8,end_min=2.2,references=[ref]))
    a,b,c = ask(*opens,q,direct,q)[-3:]
    assert a == c
    expected = sum(x*y for x,y in zip(values,different))/math.sqrt(sum(x*x for x in values)*sum(x*x for x in different))
    same(b["ok"]["cosine"],expected)
    checks = a["ok"]["method_record"]["runs"]
    same(checks[0]["detail"]["cosine"],1)
    same(checks[1]["detail"]["cosine"],expected)
    assert not checks[0]["why"] and "does not match" in checks[1]["why"]
    assert a["ok"]["runs"][1]["amounts"][0]["peak"] is None
    replay(opens, q, a)
    print("Two 21-band spectra agreed with independent dot products.")


def strict(folder):
    opened = trace(folder,[20])
    x = dict(name="X",retention_min=1.5)
    rows = [dict(id=1)]
    cases = []
    for k, v in (("qualifiers", 1), ("internal", 1), ("curve", False), ("factor", -1),
                 ("reference_spectrum", []), ("group", 3)):
        cases.append((k, process([dict(x, **{k:v})], rows)))
    for k, v in (("basis", "heights"), ("replicates", 1), ("source", False)):
        cases.append((k, process([x], rows, {k:v})))
    for k in ("columns", "tests"):
        cases.append((k, process([x], rows, **{k:False})))
    for k, v in (("qualifiers",[dict(signal="B",ratio=.5,absolute=.2,typo=2)]),
                 ("reference_spectrum",dict(typo=3)), ("group",dict(windows=[dict(typo=4)]))):
        cases.append(("typo",process([dict(x, **{k:v})], rows)))
    cases.append(("typo",process([x], rows, dict(source=dict(typo=1)))))
    cases.append(("typo",process([x], rows, tests=[dict(name="A",min=1,typo=1)])))
    cases.append(("typo",process([x], rows, columns=[dict(name="A",typo=1)])))
    cases.append(("source.unit",process([x], rows, dict(unit="mg/L",
        source=dict(sequence="Other",signal="A",units="mAU",unit="g/L",standards=[])))))
    replies = ask(opened, *(q for _, q in cases))[1:]
    for (field, _), answer in zip(cases, replies):
        assert field in answer.get("error", ""), (field, answer)
    print(f"{len(cases)} malformed settings refused by name.")


def records(folder):
    import copy
    import xml.etree.ElementTree as ET
    opened = [trace(folder,[20],[10]),trace(folder,[20],[18])]
    compound = dict(name="X",retention_min=1.5,qualifiers=[dict(signal="B",ratio=.5,absolute=.05)])
    q = process([compound],[dict(id=1,role="standard",amount=5),dict(id=2)],dict(curve="one_point"),
                columns=[dict(name="Twice",formula="peak.X.area * 2")],
                tests=[dict(name="Height",peak="X",statistic="value",metric="height",min=1)])
    params = q["params"]
    a,report,book,seal = ask(*opened,q,dict(op="print_report",params=params),
        dict(op="export",params=dict(kind="xlsx",**params)),dict(op="seal",params=params))[-4:]
    result = a["ok"]
    record = result["method_record"]
    for phrase in ["ratio 0.5", "0.05 ratio units", "at least 1", "peak.X.area * 2"]:
        assert phrase in record["in_words"], record["in_words"]
    html = report["ok"]["html"]
    data = base64.b64decode(book["ok"]["files"][0]["data"])
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        assert z.testzip() is None
        text = " ".join("".join(ET.fromstring(z.read(path)).itertext()) for path in z.namelist()
                        if path.startswith("xl/worksheets/"))
    for phrase in ["outside its tolerance","Twice","Height","Qualifier"]:
        assert phrase in text and phrase in html, phrase
    def entry(previous, **fields):
        return ask(dict(op="record",params=dict(previous=previous,entry=fields)))[0]["ok"]
    trail = [entry("",action="Change method",detail=record["in_words"],method_record=record)]
    trail.append(entry(trail[0]["hash"],action="Save",contents=seal["ok"]["contents"]))
    project = dict(trail=trail, **params)
    changed = copy.deepcopy(project)
    changed["method"]["compounds"][0]["qualifiers"][0]["ratio"] = .9
    damaged = copy.deepcopy(project)
    damaged["trail"][0]["entry"]["detail"] = "Changed"
    verdicts = ask(*(dict(op="verify",params=p) for p in (project,changed,damaged)))
    assert [v["ok"]["intact"] for v in verdicts] == [True,False,False]
    replay(opened, q, a)
    print("HTML, decoded workbook, saved method replay, seal and trail edits passed.")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir="target") as d:
        qualifiers(Path(d))
        markers(Path(d))
        options(Path(d))
        groups(Path(d))
        custom(Path(d))
        spectra(Path(d))
        records(Path(d))
        strict(Path(d))

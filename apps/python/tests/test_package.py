"""What the package promises, apart from the numbers."""

from __future__ import annotations

import gc
import io
import json
import pickle
import os
import subprocess
import sys
from pathlib import Path
import threading
import zipfile

import numpy as np
import pytest

import isocratic
from isocratic import _lib, errors, tables

from common import FIXTURES, gaussian, recorded, trace


# Errors ----------------------------------------------------------------------

def test_a_refusal_keeps_the_engines_words_and_says_what_next():
    with pytest.raises(isocratic.Refused) as caught:
        isocratic.open(trace(rows=3), name="short.csv")
    assert caught.value.words.startswith("this table is too short for a trace")
    assert caught.value.next_step
    assert caught.value.words in str(caught.value) and "Next: " in str(caught.value)
    assert isinstance(caught.value, ValueError)


def test_an_unknown_operation_is_refused_by_name():
    with pytest.raises(isocratic.Refused, match="unknown operation nonsense"):
        isocratic.call("nonsense")


def test_a_missing_part_would_be_named():
    # Every operation is in the engine now. If a later one is not, it arrives as this.
    e = errors.NotPorted("not ported yet: the operation x", errors.NOT_PORTED_NEXT, "x")
    assert isinstance(e, NotImplementedError) and e.operation == "x" and "Next:" in str(e)


def test_every_operation_answers_or_says_why():
    ops = ["version", "defaults", "close", "record", "seal", "verify", "open", "inside", "export", "figure",
           "print_report", "demo", "compare", "process", "report", "raw_files", "raw_pack", "highest", "picture",
           "spectrum", "evenness", "band", "bands", "together", "thirty", "two", "two_demos", "two_demo", "steady",
           "explain", "plan", "plan_match", "plan_demo", "plan_transfer", "plan_at", "plan_map", "plan_robust",
           "plan_columns", "plan_next", "plan_budget", "sep_calibration", "sep_sec", "sep_distillation", "sep_index",
           "sep_fractions", "sep_pool"]
    for op in ops:
        with isocratic.Engine() as e:
            try:
                e.call(op, {})
            except isocratic.IsocraticError as error:
                assert error.words and error.next_step, op
                assert "unknown operation" not in error.words, op
                assert not isinstance(error, isocratic.NotPorted), op


def test_bad_settings_are_refused_not_crashed():
    with pytest.raises(isocratic.Refused):
        isocratic.call("record", "{")
    with pytest.raises(isocratic.Refused, match="recursion limit"):
        isocratic.call("record", "[" * 100_000)
    with pytest.raises(ValueError):
        isocratic.call("record", {"entry": float("nan")})
    assert isocratic.version() == "2.0.0"


# Opening ---------------------------------------------------------------------

def test_path_bytes_and_file_object_give_the_same_run(tmp_path):
    path = tmp_path / "a.csv"
    path.write_bytes(trace())
    runs = [isocratic.open(path), isocratic.open(str(path)), isocratic.open(path.read_bytes(), name="a.csv")]
    with open(path, "rb") as f:
        runs.append(isocratic.open(f))
    runs.append(isocratic.open(io.BytesIO(trace()), name="a.csv"))
    for run in runs:
        assert run.file == "a.csv" and run.sha256 == runs[0].sha256
        assert np.array_equal(run.signals[0].values, runs[0].signals[0].values)
    with pytest.raises(TypeError), open(path) as text:
        isocratic.open(text)
    with pytest.raises(TypeError):
        isocratic.open(3)


def test_arrays_are_read_only_and_outlive_the_run():
    run = isocratic.open(trace(), name="a.csv")
    values = run.signals[0].values
    assert values.dtype == np.float64 and not values.flags.writeable
    with pytest.raises(ValueError):
        values[0] = 9
    run.close()
    run.close()
    assert values[25] == 2.0
    with pytest.raises(isocratic.Refused, match="was closed"):
        run.peaks()


def test_a_diode_array_run_gives_spectra():
    data, name = recorded(".uv", spectra=True)
    run = isocratic.open(data, name=name)
    s = run.spectra
    assert s.values.dtype == np.float32 and s.values.shape == (len(s.time), len(s.wavelengths))
    assert len(s.at(s.wavelengths[3])) == len(s.time)
    assert np.all(np.diff(s.time) > 0) and np.all(np.diff(s.wavelengths) > 0)


def test_a_run_folder_is_opened_as_one_run(tmp_path):
    ch, _ = recorded(".ch")
    folder = tmp_path / "sample.D"
    folder.mkdir()
    (folder / "DAD1A.ch").write_bytes(ch)
    (folder / "DAD1B.ch").write_bytes(ch)
    (folder / "sequence.txt").write_bytes(b"notes")
    run = isocratic.open(folder)
    assert run.file == "DAD1A.ch" and [p["file"] for p in run.also] == ["DAD1B.ch"]
    assert len(run.signals) == 2 and np.array_equal(run.signals[0].values, run.signals[1].values)
    empty = tmp_path / "empty.D"
    empty.mkdir()
    with pytest.raises(isocratic.Refused, match="no .ch or .dx"):
        isocratic.open(empty)


def test_a_folder_of_one_trace_opens_today(tmp_path):
    ch, _ = recorded(".ch")
    folder = tmp_path / "sample.D"
    folder.mkdir()
    (folder / "DAD1A.ch").write_bytes(ch)
    run = isocratic.open(folder)
    assert run.file == "DAD1A.ch" and len(run.signals) == 1 and not run.also


def test_a_masslynx_folder_opens_as_its_archive_does(tmp_path):
    fixture = FIXTURES / "masslynx.zip"
    if not fixture.is_file():
        pytest.skip(f"no fixture at {fixture}")
    with zipfile.ZipFile(fixture) as z:
        z.extractall(tmp_path)
    folder = tmp_path / "masslynx.raw"
    (folder / "_extern.inf").write_bytes(b"not needed")  # left where it is
    a, b = isocratic.open(folder), isocratic.open(fixture)
    assert a.file == "masslynx.raw" and a.spectra is not None and len(a.signals) == len(b.signals) > 0
    for mine, theirs in zip(a.signals, b.signals):
        assert np.array_equal(mine.values, theirs.values)
    assert np.array_equal(a.spectra.values, b.spectra.values)


def test_runs_that_are_dropped_are_closed():
    e = isocratic.Engine()
    run = e.open(trace(), name="a.csv")
    number = run.id
    del run
    gc.collect()
    assert list(e._closed) == [number]
    assert e.call("close", {"id": number}) == {"closed": False}


def test_an_engine_that_is_closed_says_so():
    e = isocratic.Engine()
    run = e.open(trace(), name="a.csv")
    e.close()
    with pytest.raises(isocratic.Refused, match="engine is closed"):
        e.call("version")
    assert len(run.signals[0].values) == 40
    with pytest.raises(isocratic.Refused, match="different engines"):
        isocratic.process([run, isocratic.open(trace(), name="b.csv")])


def test_engines_and_runs_are_not_pickled():
    for thing in (isocratic.Engine(), isocratic.open(trace(), name="a.csv")):
        with pytest.raises(TypeError, match="cannot be pickled"):
            pickle.dumps(thing)


# Faults ----------------------------------------------------------------------

def _fault(engine: isocratic.Engine) -> None:
    with engine._lock:
        engine._ready()
        engine._say("fault", lambda handle, size: _lib.lib.iso_fault(handle, 99))


def test_a_fault_in_one_engine_leaves_the_process_and_the_others():
    bad, good = isocratic.Engine(), isocratic.Engine()
    run = bad.open(trace(), name="a.csv")
    with pytest.raises(isocratic.EngineCrashed, match="bounds_check"):
        _fault(bad)
    assert not bad.usable
    with pytest.raises(isocratic.EngineCrashed, match="crashed earlier"):
        bad.call("version")
    assert len(run.signals[0].values) == 40
    run.close()
    bad.close()
    assert good.version() == "2.0.0"
    assert good.open(trace(), name="b.csv").signals[0].values[25] == 2.0


def test_a_crashed_shared_engine_is_replaced():
    first = isocratic.default()
    with pytest.raises(isocratic.EngineCrashed):
        _fault(first)
    assert isocratic.default() is not first and isocratic.version() == "2.0.0"


# Threads ---------------------------------------------------------------------

def _together(work, n=8):
    failures = []

    def run():
        try:
            work()
        except BaseException as e:  # noqa: BLE001
            failures.append(e)

    threads = [threading.Thread(target=run) for _ in range(n)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    assert not failures, failures[:3]


def test_threads_with_an_engine_each():
    want = isocratic.open(trace(), name="a.csv").signals[0].values

    def work():
        with isocratic.Engine() as e:
            for _ in range(150):
                run = e.open(trace(), name="a.csv")
                assert np.array_equal(run.signals[0].values, want)
                assert e.call("version") == {"version": "2.0.0"}

    _together(work)


def test_threads_sharing_one_engine():
    e = isocratic.Engine()
    want = e.open(trace(), name="a.csv").signals[0].values

    def work():
        for _ in range(150):
            with e.open(trace(), name="a.csv") as run:
                assert np.array_equal(run.signals[0].values, want)
                assert e.call("figure", {"runs": [{"id": run.id}]})["svg"].startswith("<svg")

    _together(work)


# Results that may not be used ----------------------------------------------------

def _window(*peaks):
    """A UV window in which every compound has the same spectrum. Peaks are (centre, height)."""
    t = np.linspace(0, 1, 101)
    nm = np.arange(200.0, 281.0, 5.0)
    profile = sum(h * np.exp(-0.5 * ((t - c) / 0.05) ** 2) for c, h in peaks or [(0.5, 1.0)])
    data = np.outer(profile, 1 + np.cos(nm / 20))
    return t, nm, data + np.random.default_rng(2).normal(0, 1e-4, data.shape)


def test_one_clean_peak_is_not_flagged():
    r = isocratic.split.split(*_window())
    assert r.usable and not r.warning and "NOT USABLE" not in repr(r)


def test_a_warning_shows_in_the_repr_and_on_every_row():
    # Two compounds with one spectrum between them: the engine cannot tell them apart and says so.
    r = isocratic.split.split(*_window((0.46, 1.0), (0.56, 0.6)))
    assert r.warning and not r.usable and len(r.areas) == 2
    assert "NOT USABLE" in repr(r) and r.warning in repr(r) and "[not usable]" in repr(r)
    table = r.peaks
    assert list(table["warning"]) == [r.warning] * len(table) and not any(table["usable"])
    assert r.warning[:30] in str(table) or r.warning[:30] in str(table.to_dict())


def test_a_withheld_result_still_has_a_row_that_says_why():
    t, nm, data = _window()
    r = isocratic.split.split(t, nm, data, ceiling=0.5)
    assert r.masked and len(r.areas) == 0 and "clipped" in r.warning
    table = r.peaks
    assert len(table) == 1 and table["warning"][0] == r.warning and not table["usable"][0]


def test_split_settings_are_checked():
    with pytest.raises(isocratic.Refused, match="unknown field"):
        isocratic.split.split(*_window(), max_peak=2)
    with pytest.raises(isocratic.Refused, match="times by wavelengths|by"):
        isocratic.split.split(np.arange(3.0), np.arange(4.0), np.zeros((4, 3)))


def test_problems_and_flags_show_in_repr_and_table():
    reply = {
        "problems": ["The curve of A cannot be used"], "passed": 1, "failed": 1, "not_tested": 0, "untested": [],
        "curves": [{"compound": "A", "problem": "This curve needs at least 3 different amounts", "points": [], "notes": []}],
        "runs": [{"id": 1, "file": "u.csv", "role": "unknown", "sample": "u", "notes": ["points are missing"],
                  "peaks": [{"area": 2.0, "retention_min": 1.0, "warnings": ["The peak runs off the end"]}],
                  "amounts": [{"compound": "A", "peak": 0, "amount": None, "note": "no curve", "flags": []}],
                  "checks": []}],
    }
    r = isocratic.Results(reply, [{"id": 1, "signal": 0}], "mg/L")
    text = repr(r)
    for words in ("The curve of A cannot be used", "points are missing", "no curve", "1 failed"):
        assert words in text
    for table in (r.peaks, r.amounts, r.curves):
        assert all(x == "The curve of A cannot be used" for x in table["problems"])
    assert r.amounts["flagged"][0] and r.amounts["note"][0] == "no curve"
    assert r.peaks["warnings"][0] == "The peak runs off the end" and r.peaks["compound"][0] == "A"


def test_tables_without_pandas(monkeypatch):
    monkeypatch.setattr(tables, "_pandas", False)
    r = isocratic.split.split(*_window())
    table = r.peaks
    assert isinstance(table, isocratic.Table)
    assert r.warning[:20] in repr(table) and table["area"].dtype == np.float64
    assert "<table>" in table._repr_html_()


# The rest --------------------------------------------------------------------

def test_the_trail_notices_a_change():
    run = isocratic.open(trace(), name="a.csv")
    project = isocratic.project([run], compounds_method := {"compounds": [{"name": "A", "retention_min": 0.25}]})
    project["trail"] = [isocratic.record({"action": "Save", "contents": isocratic.seal(project)})]
    assert isocratic.verify(project).intact and compounds_method
    project["method"]["compounds"][0]["retention_min"] = 0.3
    verdict = isocratic.verify(project)
    assert not verdict and "changed outside Isocratic" in verdict.problem


def test_figures_and_the_notebook_picture(tmp_path):
    run = isocratic.open(trace(), name="a<b>.csv")
    figure = run.figure(title="One")
    assert figure.svg.startswith("<svg") and figure.save(tmp_path / "f.svg").stat().st_size > 100
    with pytest.raises(FileExistsError):
        figure.save(tmp_path / "f.svg")
    page = run._repr_html_()
    assert "<polyline" in page and "a&lt;b&gt;.csv" in page and "a<b>" not in page
    assert "run.peaks()" in page
    run._found[0] = [{"start_min": 0.2, "end_min": 0.3, "retention_min": 0.25, "baseline": [1.0, 1.0]}]
    page = run._repr_html_()
    assert "<polygon" in page and "1 peaks" in page and "0.25" in page


def test_the_command_line(tmp_path):
    # The child has to find the same package as this process, installed or not.
    env = {**os.environ, "PYTHONPATH": str(Path(isocratic.__file__).resolve().parent.parent)}

    def go(*args):
        return subprocess.run([sys.executable, "-m", "isocratic", *args], capture_output=True, text=True, timeout=60, env=env)

    path = tmp_path / "a.csv"
    path.write_bytes(trace())
    assert go("call", "version").stdout == '{"version":"2.0.0"}\n'
    assert "Text table" in go("open", str(path)).stdout
    bad = go("call", "nonsense")
    assert bad.returncode == 1 and "unknown operation nonsense" in bad.stderr


def test_the_planner_and_the_separations():
    study = {"dead_min": 1.0, "dwell_min": 0.8, "runs": [
        {"name": f"{g} at {c}", "program": [[0, 5], [g, 95]], "temp_c": c} for c in (30, 50) for g in (10, 30)],
        "compounds": [{"name": "acid", "at_min": [6.375, 11.635, 6.001, 10.573]},
                      {"name": "main", "at_min": [7.115, 14.448, 6.683, 13.167]},
                      {"name": "imp", "at_min": [6.795, 13.875, 6.578, 13.227]}]}
    at = isocratic.plan.at(study, at={"temp_c": 40, "gradient_min": 20})
    assert round(at["resolution"], 3) == 2.643 and at["pair"] == ["imp", "main"]
    grid = isocratic.plan.map(study, [{"of": "gradient_min", "values": [10, 20, 30]},
                                      {"of": "temp_c", "values": [30, 40, 50]}])
    assert [round(x, 2) for x in grid["resolution"]][:3] == [5.07, 4.87, 4.29]
    r = isocratic.sep.fractions(flow=[[0, 1]], delay_ml=0, tubes=[{"name": "1", "from_min": 0, "to_min": 2}],
                                compounds=[{"name": "a", "trace": [[0, 0], [1, 1], [2, 0]]}])
    assert r["tubes"][0]["amounts"]["a"] == pytest.approx(1.0)


# Plain names -----------------------------------------------------------------

def test_every_operation_has_a_plain_name_that_reaches_the_engine(tmp_path, monkeypatch):
    """Each of the engine's operations, called by its Python name on real input."""
    asked = []
    call_raw, say = isocratic.Engine.call_raw, isocratic.Engine._say

    def watched(self, operation, function, *arguments):
        asked.append(operation)
        return say(self, operation, function, *arguments)

    monkeypatch.setattr(isocratic.Engine, "_say", watched)

    def tried(call):
        try:
            return call()
        except isocratic.NotPorted:
            raise
        except isocratic.Refused:
            return None  # a refusal in the engine's words is an answer; a missing name is not

    demo = isocratic.demo()
    run, other = demo.items[1][0], demo.items[2][0]
    spectral, processed = demo.runs[0], demo.process()
    peaks = processed.peaks
    one = isocratic.open(gaussian(), name="a.csv")
    project = {"method": {}, "runs": [{"file": "a.csv", "sha256": "00"}], "trail": []}
    folder = tmp_path / "a.raw"
    folder.mkdir()
    (folder / "_CHRO001.DAT").write_bytes(b"x")
    trace_of = {"times": [0, 1, 2, 3, 4], "values": [0, 0, 2, 1, 0]}
    rules = [{"kind": "set", "start_min": 1, "end_min": 4}]
    study = {"dead_min": 1.0, "dwell_min": 0.8, "runs": []}

    calls = [
        isocratic.version, isocratic.defaults, lambda: isocratic.record({"action": "x"}),
        lambda: isocratic.seal(project), lambda: isocratic.verify(project),
        lambda: isocratic.inside(gaussian()), lambda: isocratic.pack_folder(folder), one.compare,
        lambda: one.instrument_report(b"x"), lambda: isocratic.export([run], "csv"),
        lambda: isocratic.figure([run]), lambda: isocratic.print_report([run]),
        spectral.highest, lambda: spectral.spectrum_at(3.0), lambda: spectral.picture(40, 20),
        spectral.evenness, lambda: spectral.band(254), lambda: spectral.add_bands(230),
        lambda: isocratic.studies.line_up(demo.runs[:5], demo.method), isocratic.studies.line_up_examples,
        lambda: isocratic.studies.compare_two(run, other, demo.method), isocratic.studies.two_run_examples,
        isocratic.studies.two_run_example, lambda: isocratic.studies.steady(demo, demo.method),
        lambda: isocratic.studies.explain(run, demo, demo.method, peak=0),
        lambda: isocratic.stats.interval([[1, 10], [2, 20], [3, 30]], response=15),
        lambda: isocratic.stats.intervals(demo),
        lambda: isocratic.stats.recovery(1.0, [{"found": 6.0, "added": 5.0}]),
        lambda: isocratic.stats.chiral({"name": "R", "area": 9.0}, {"name": "S", "area": 1.0}),
        lambda: isocratic.stats.balance([{"name": "Na", "amount": 1.0, "charge": 1, "unit": "meq/L"},
                                         {"name": "Cl", "amount": 1.0, "charge": -1, "unit": "meq/L"}]),
        lambda: isocratic.windows.measure(**trace_of, windows=[{"name": "w", "start_min": 0, "end_min": 4, "baseline": "straight"}]),
        lambda: isocratic.windows.preview_rules(rules, [dict(trace_of, name="a", peaks=[])]),
        lambda: isocratic.windows.apply_rules(rules, [dict(trace_of, name="a", peaks=[])]),
        lambda: isocratic.windows.correct_times([[1, 2], [3, 5]], [2]),
        lambda: isocratic.plan.plan({}), lambda: isocratic.plan.match({}), isocratic.plan.demo,
        lambda: isocratic.plan.transfer({}, {}, {}), lambda: isocratic.plan.at({}, {}),
        lambda: isocratic.plan.map(study, [], {}), lambda: isocratic.plan.robust(study, {}, {}),
        lambda: isocratic.plan.columns([], [], {}, {}), isocratic.plan.next,
        lambda: isocratic.plan.budget({}),
        isocratic.sep.calibration, isocratic.sep.sec, isocratic.sep.distillation,
        isocratic.sep.index, isocratic.sep.fractions, isocratic.sep.pool,
        run.close,
    ]
    for call in calls:
        tried(call)
    assert len(peaks["area"]) > 0
    everything = {
        "version", "defaults", "close", "record", "seal", "verify", "open", "inside", "demo", "compare", "process",
        "report", "raw_files", "raw_pack", "highest", "picture", "spectrum", "evenness", "band", "bands",
        "together", "thirty", "two", "two_demos", "two_demo", "steady", "explain", "interval", "intervals",
        "recovery", "chiral", "balance", "export", "figure", "print_report", "plan", "plan_match", "plan_demo",
        "plan_transfer", "plan_at", "plan_map", "plan_robust", "plan_columns", "plan_next", "plan_budget",
        "sep_calibration", "sep_sec", "sep_distillation", "sep_index", "sep_fractions", "sep_pool", "windows",
        "window_rules", "correct_times", "apply_rules",
    }
    assert len(everything) == 55
    assert everything - set(asked) == set()


def test_the_same_numbers_without_numpy_and_pandas():
    env = {**os.environ, "PYTHONPATH": str(Path(isocratic.__file__).resolve().parent.parent)}
    script = str(Path(__file__).with_name("bare.py"))

    def go(*args):
        done = subprocess.run([sys.executable, script, *args], capture_output=True, text=True, timeout=120, env=env)
        assert done.returncode == 0, done.stderr
        return json.loads(done.stdout)

    without, with_numpy = go(), go("--with-numpy")
    assert without == with_numpy
    assert without["peaks"]["area"] and without["amounts"] and without["picture"]


@pytest.mark.parametrize("kind, numbers", [("linear", 3), ("quadratic", 3), ("cubic", 4), ("power", 3),
                                           ("point_to_point", None), ("average_factor", 3)])
def test_every_curve_kind_shows_in_the_curves_table(kind, numbers):
    demo = isocratic.demo()
    method = dict(demo.method, calibration=dict(demo.method["calibration"], curve=kind))
    items = [(run, {"role": role, "amount": amount}) for run, role, amount in demo.items]
    results = isocratic.process(items, method)
    curves = results.curves
    assert curves["curve"].tolist() == [kind] * 4
    assert curves["points"].tolist() == [6] * 4 and curves["problem"].tolist() == [""] * 4
    held = curves["coefficients"].tolist()[0]
    assert (held is None or held != held) if numbers is None else len(held) == numbers
    assert all(abs(a - 1.0) < 0.05 for a in results.amounts["amount"].tolist()[4:8])

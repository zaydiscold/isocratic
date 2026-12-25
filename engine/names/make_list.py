"""Writes list_tests.blood from the shared list of names (names.json) and answers_tests.blood from
rust_answers.json, because a test in Blood has no simple way to read a file. Both are
named _tests so that programs are built without them.

    python3 engine/names/make_list.py [path of names.json]
"""
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
SHARED = HERE.parents[1] / "target/cli-rust/apps/web/test/names.json"


def text(s):
    out = []
    for c in s:
        if c in '"\\':
            out.append("\\" + c)
        elif c == "$":
            out.append("$$")
        elif 32 <= ord(c) < 127:
            out.append(c)
        else:
            out.append("\\u{%x}" % ord(c))
    return '"' + "".join(out) + '"'


def some(x, how):
    return ".None" if x is None else ".Some(" + how(x) + ")"


def number(x):
    return repr(float(x))


def row(name, role, amount, unit, why=None):
    return f"    v.push(row({text(name)}, {text(role)}, {some(amount, number)}, {some(unit, text)}, {some(why, text)}))\n"


def function(about, name, kind, lines):
    return f"\n/// {about}\npriv fn {name}() -> Vec<{kind}> {{\n    let v: Vec<{kind}> = Vec.new()\n{''.join(lines)}    v\n}}\n"


def numbers(about, name, xs):
    lines = ["    " + ", ".join(map(str, xs[i:i + 24])) + ",\n" for i in range(0, len(xs), 24)]
    return f"\n/// {about}\nconst {name}: [u64; {len(xs)}] = [\n{''.join(lines)}]\n"


def head(source):
    return f"// Written by make_list.py from {source}. Change that and run it again.\nnamespace iso.names\n"


def main():
    shared = json.loads(pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else SHARED).read_text("utf-8"))
    rows = [row(*x) for x in shared["roles"]]
    rows += [row(name, "standard", amount, unit) for name, amount, unit in shared["standards"]]
    rows += [row(name, "standard", None, None) for name in shared["standards without an amount"]]
    (HERE / "list_tests.blood").write_text(head("names.json, the list the page is tested with too") + function("What each name says.", "shared_rows", "Row", rows), "utf-8")

    rust = json.loads((HERE / "rust_answers.json").read_text("utf-8"))
    out = head("rust_answers.json")
    out += function("What Rust guesses from each name.", "rust_rows", "Row", [row(*x) for x in rust["guess"]])
    out += function("What Rust reads each text as.", "rust_numbers", "(str, Option<f64>)", [f"    v.push(({text(t)}, {some(x, number)}))\n" for t, x in rust["number"]])
    out += numbers("The places of those names when Rust sorts them by count.", "RUST_BY_COUNT", rust["by count"])
    out += numbers("The same by count and then by name.", "RUST_BY_COUNT_AND_NAME", rust["by count and name"])
    (HERE / "answers_tests.blood").write_text(out, "utf-8")


main()

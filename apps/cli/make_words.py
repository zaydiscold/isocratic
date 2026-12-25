"""Writes the pairs_*_tests.blood files from words_pairs.jsonl, because a test in Blood has no
simple way to read a file. They are named _tests so that programs are built without them.

Every line of words_pairs.jsonl is one question put to the functions of 1.0 and what they
answered: [part, function, arguments as JSON, answer as JSON].

    python3 apps/cli/make_words.py
"""
import json
import pathlib

HERE = pathlib.Path(__file__).resolve().parent
ESCAPES = {'"': '\\"', "\\": "\\\\", "$": "$$"}


def text(s):
    return '"' + "".join(ESCAPES.get(c) or (c if 32 <= ord(c) < 127 else "\\u{%x}" % ord(c)) for c in s) + '"'


def main():
    parts = {}
    for line in (HERE / "words_pairs.jsonl").read_text("utf-8").split("\n"):
        if line:
            part, *pair = json.loads(line)
            parts.setdefault(part, []).append(pair)
    for part, pairs in parts.items():
        rows = "".join(f"    v.push(({', '.join(map(text, p))}))\n" for p in pairs)
        out = "// Written by make_words.py from words_pairs.jsonl. Change that and run it again.\nnamespace iso.cli\n"
        out += f"\n/// What 1.0 answered: a function, what it was given and what it gave.\npriv fn pairs_{part}() -> Vec<(str, str, str)> {{\n    let v: Vec<(str, str, str)> = Vec.new()\n{rows}    v\n}}\n"
        (HERE / f"pairs_{part}_tests.blood").write_text(out, "utf-8")


main()

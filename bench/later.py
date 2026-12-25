"""Which of the page's code arrives with the tools, and a check that nothing on the first screen calls it.

The page's Blood (apps/page) is one namespace. A file with the line `// Part: tools` above its namespace
goes whole into the second module of the website; everything else is there at once. A file of the first part may name nothing from a later
file but the two ways in, which look first whether the tools are in place.

    python3 bench/later.py        checks the sources and prints what was found
"""
import re
import sys
from pathlib import Path

PAGE = Path(__file__).resolve().parent.parent / "apps/page"
# Files of apps/page that no first screen needs: each says so itself, with the line `// Part: tools` above its namespace.
LATER = tuple(sorted(p.stem for p in PAGE.glob("*.blood") if "\n// Part: tools\n" in p.read_text()))
# The ways in. Each is called behind a look at `seen.whole`.
DOORS = ("ask_later", "draw_later", "do_later")

DEFINED = re.compile(r"^\s*(?:pub |priv )?(?:fn|struct|enum|const) ([A-Za-z_][A-Za-z_0-9]*(?:\.[A-Za-z_][A-Za-z_0-9]*)?)")


def code(path):
    """The lines of a file without its tests and comments."""
    out, inside = [], False
    for line in path.read_text().split("\n"):
        if line.startswith('test "'):
            inside = True
        if not inside:
            out.append(line.split("//")[0])
        if inside and line.startswith("}"):
            inside = False
    return out


def names(files):
    found = set()
    for name in files:
        for line in code(PAGE / f"{name}.blood"):
            m = DEFINED.match(line)
            if m:
                found.add(m.group(1))
    return found


def later_functions():
    """Names of functions and methods that go into the second module, as the linker's map spells them."""
    return {"page_page." + n for n in names(LATER)}


def check():
    later = {n.split(".")[0] for n in names(LATER)} - set(DOORS)
    first = [p.stem for p in sorted(PAGE.glob("*.blood")) if p.stem not in LATER and p.stem != "package"]
    # A name that both parts define is a type or a helper of the first part: the compiler refuses two of one name.
    wrong = []
    for name in first:
        for n, line in enumerate(code(PAGE / f"{name}.blood"), 1):
            # Text in quotes is no call.
            bare = re.sub(r'"(?:[^"\\]|\\.)*"', '""', line)
            for word in set(re.findall(r"[A-Za-z_][A-Za-z_0-9]*", bare)) & later:
                # A call, or a function handed on by its name. A field of that name is neither.
                if re.search(r"(?<![.\w])" + word + r"\s*\(", bare) and not re.search(r"\bfn\s+" + word + r"\b", bare):
                    wrong.append(f"apps/page/{name}.blood:{n} names {word}, which arrives with the tools")
    return first, wrong


if __name__ == "__main__":
    first, wrong = check()
    for w in wrong:
        print(w)
    print(f"{len(first)} files at once, {len(LATER)} with the tools, {len(wrong)} calls across")
    sys.exit(1 if wrong else 0)

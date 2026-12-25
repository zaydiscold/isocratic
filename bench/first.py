"""Check the linked calls, after inlining. A new package or operation starts in the tools."""
from collections import Counter, defaultdict
import re
import subprocess

import later
from map import package

# Every skipped edge needs a check before the call. The page checks seen.whole. web.reply checks
# the instance's data marker. first_call checks the operation, file signature and batch before
# entering the shared engine. The shared routines below branch on those same fields or operations.
DOORS = {
    "page.ask_shown": {"page.ask_later"},
    "page.do_deed": {"page.do_later"},
    "page.draw": {"page.draw_later"},
    "web.reply": {"iso.all.call"},
    "iso.all.confirm_rows": {"iso.looks.confirm_spectra", "iso.studies.confirm_rows"},
    "iso.model.check_links": {"iso.model.check_extended"},
    "iso.model.Compound.from_json": {"iso.model.read_qualifiers", "iso.calibration.group_of"},
    "iso.numbers.parts.work_out": {"iso.numbers.sums.groups"},
    "iso.numbers.sums.work_out": {
        "iso.numbers.sums." + f for f in
        ("fit_options", "source_points", "report_decisions", "custom", "check_units")
    },
    "iso.numbers.parts.call": {"iso.numbers.added.call"},
    "iso.numbers.two.call": {"iso.numbers.two.compare"},
    "iso.numbers.together.call": {"iso.numbers.together.study", "iso.numbers.together.study_with"},
    "iso.io.sniff": {"iso.io." + f for f in
                     ("read_shimadzu", "read_mzml", "unzip", "thermo", "read_asm", "read_clarity")},
}
# Handed as a value to a function that is behind a door itself, so only the tools can call it. The
# small closure around it sits in the table of the first part and would otherwise count as an entry.
HANDED = {"iso.numbers.together.pairs_of"}
TOOLS = set.union(*DOORS.values()) | HANDED
PAGE_LATER = later.later_functions()
CORE = {"iso.engine", "iso.io", "iso.model", "iso.json", "iso.traces", "iso.peaks", "iso.maths", "iso.curves"}
FIRST = {
    "iso.numbers.two.row_part", "iso.numbers.together.pair_order",
    "iso.output.base64", "iso.calibration.inverse", "iso.calibration.checked",
    "iso.calibration.corrected", "iso.calibration.relative", "iso.calibration.normalise",
    "iso.all.engine", "iso.all.first_call", "iso.all.first_batch", "iso.all.first_file",
    "iso.all.plain", "iso.all.ordinary", "iso.all.confirm_rows", "iso.all.raw_files",
    "iso.all.raw_pack", "iso.all.listed_files", "iso.all.files_of", "iso.all.is_operation",
    "iso.numbers.two.call", "iso.numbers.two.demos", "iso.numbers.two.Demo.made",
    "iso.numbers.together.call", "iso.numbers.together.thirty",
    "iso.numbers.together.ThirtyState.normal", "iso.numbers.together.ThirtyState.even",
}
NUMBERS = tuple("iso.numbers." + part + "." for part in
                ("parts", "identify", "assay", "calibrate", "demo", "related", "steady", "sums", "support"))


def allowed(name, short):
    if short in TOOLS:
        return False
    if name.startswith("page_page."):
        return name.split(".closure")[0] not in PAGE_LATER
    if not name.startswith("iso."):
        return True
    # Tiny comparison callbacks in the original indirect table are reachable even when the
    # operation that supplied them is not. Check their callees just like every other entry.
    return (package(name) in CORE or short in FIRST or short.startswith(NUMBERS)
            or re.search(r"_[a-f0-9]{16,}$", short) or short == "iso.plan.total")


def graph(path, count):
    # The texts of the program come last in this listing, and may say anything: "Start:" stood in one.
    table, texts, _ = subprocess.check_output(["wasm-objdump", "-x", path], text=True).partition("\nData[")
    roots = {int(i) for i in re.findall(r"(?:ref\.func:|func\[)(\d+)(?:\] <[^>]+> ->|\n)", table)}
    if not roots or not texts or "\nStart:" in table or len(roots) < table.count(" = ref.func:"):
        raise ValueError("unexpected wasm entry points")
    calls = defaultdict(set)
    index = -1
    with subprocess.Popen(["wasm-objdump", "-d", path], stdout=subprocess.PIPE) as dump:
        for line in dump.stdout:
            if b"func[" in line and line.endswith(b":\n"):
                index += 1
                if int(line.split(b"func[")[1].split(b"]")[0]) != index:
                    raise ValueError("unexpected function numbering")
            elif b" call " in line:
                calls[index].add(int(line.split(b" call ")[1].split()[0]))
            elif b"return_call" in line or b"call_ref" in line or b"table.set" in line:
                raise ValueError("unexpected call or table instruction")
    if dump.returncode or index + 1 != count or not calls:
        raise ValueError("incomplete disassembly")
    return roots, calls


def partition(path, rows):
    names = [name.split("_", 1)[-1] for _, name, _ in rows]
    roots, calls = graph(path, len(rows))
    first, todo = set(), list(roots)
    while todo:
        i = todo.pop()
        if i in first:
            continue
        first.add(i)
        for j in calls[i]:
            if names[j] not in DOORS.get(names[i], ()) and names[j] not in HANDED:
                todo.append(j)
    for i in first:
        if not allowed(rows[i][1], names[i]):
            callers = [names[j] for j in first if i in calls[j]]
            raise ValueError(f"unguarded tools call: {callers or ['table/export']} -> {names[i]}")
    sizes = Counter()
    for i in first:
        size, name, _ = rows[i]
        sizes[package(name) if name.startswith("iso.") else "page" if name.startswith("page_page.") else "runtime"] += size
    print("First bodies", dict(sizes.most_common()))
    return first

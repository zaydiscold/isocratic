"""Keep static objects used by the first module. Move only bytes used exclusively by tools."""
from bisect import bisect_right
from itertools import accumulate
import re
import subprocess

from map import read_leb


def sections(raw):
    pos = 8
    while pos < len(raw):
        n, start = read_leb(raw, pos + 1)
        yield raw[pos], pos, start, start + n
        pos = start + n


def tool_data(path, raw, rows, first):
    # The uncompressed link has exact relocation offsets. Never guess at pointer values in code
    # or text. A data-to-data pointer pins its target too, even if the table itself could move.
    dump = subprocess.check_output(["wasm-objdump", "-x", path], text=True)
    code, = [start for kind, _, start, _ in sections(raw) if kind == 10]
    count, begin = read_leb(raw, code)
    ends = list(accumulate((size for size, _, _ in rows), initial=begin))
    if count != len(rows):
        raise ValueError("wrong map for static data")
    size, address = map(int, re.search(r"segment\[0\] <\.rodata> memory=0 size=(\d+) - init i32=(\d+)", dump).groups())
    data, = [start for kind, _, start, _ in sections(raw) if kind == 11]
    _, pos = read_leb(raw, data)
    start, end = read_leb(raw, pos + 2)
    length, offset = read_leb(raw, end + 1)
    if raw[pos:pos+2] != b"\0\x41" or (start, length) != (address, size):
        raise ValueError("unexpected read-only segment")
    symbols = {int(i): (int(at), int(n)) for i, at, n in re.findall(
        r" - (\d+): D <[^>]+> segment=0 offset=(\d+) size=(\d+)", dump)}
    refs = re.findall(r"R_WASM_MEMORY_ADDR_(\w+) offset=\w+\(file=0x(\w+)\) symbol=(\d+) <[^>]+>([+-]0x\w+)?", dump)
    if not refs or len(refs) != dump.count("R_WASM_MEMORY_"):
        raise ValueError("unrecognized data references")
    early, late = bytearray(size), bytearray(size)
    for kind, where, symbol, delta in refs:
        if int(symbol) not in symbols:
            continue
        at, n = symbols[int(symbol)]
        pos = int(where, 16)
        if kind in ("LEB", "SLEB"):
            caller = bisect_right(ends, pos) - 1
            if not 0 <= caller < count or read_leb(raw, pos)[0] != address + at + int(delta or "0", 0):
                raise ValueError("linker relocation does not match code")
            mask = early if caller in first else late
        elif kind in ("I32", "LOCREL_I32"):
            mask = early
        else:
            raise ValueError("unexpected relocation " + kind)
        mask[at:at+n] = b"\1" * n
    # Suffixes can be shared by several strings. Only bytes outside every first use can move.
    ranges = bytes(a and not b for a, b in zip(late, early))
    spans = [(m.start(), m.end()) for m in re.finditer(b"\x01{24,}", ranges)]
    if not spans:
        raise ValueError("no deferred data found")
    print("Tools-only data", sum(b - a for a, b in spans), "bytes in", len(spans), "spans")
    return address, raw[offset:offset+size], spans

"""Partition one linked module. Both parts use the same memory, table and state."""

import re
import subprocess
import sys
from pathlib import Path
from map import bodies, functions
from first import partition
from data import tool_data
import later


def leb(n):
    return bytes([n]) if n < 128 else bytes([128 | (n & 127)]) + leb(n >> 7)


def address_leb(n):
    # i32.const uses signed LEB, including an extra zero if the high payload bit is set.
    b = leb(n)
    return b if b[-1] < 64 else b[:-1] + bytes([b[-1] | 128, 0])


def block(b):
    return leb(len(b)) + b


problems = later.check()[1]
if problems:
    raise SystemExit("\n".join(problems))


# Move only the initializer, never the storage. The extra module imports the same memory.
def activate(folder, address, literals):
    first = folder / "first.wasm"
    more = folder / "more.wasm"
    flag = bytes.fromhex("43bf196d")
    data = first.read_bytes()
    if data.count(flag) != 1:
        raise ValueError("expected one tools initializer")
    start, original, spans = literals
    if data.count(original) != 1:
        raise ValueError("wasm-split changed the read-only data")
    pinned = bytearray(original)
    segments = []
    for a, b in spans:
        segments.append((start + a, original[a:b]))
        pinned[a:b] = bytes(b - a)
    first.write_bytes(data.replace(original, pinned).replace(flag, bytes(4)))
    # Activate only after all the data has been restored.
    if not 0 < address < 1 << 31:
        raise ValueError("unexpected static address")
    segments.append((address, flag))
    active = b"".join(b"\x00\x41" + address_leb(at) + b"\x0b" + block(value) for at, value in segments)
    more.write_bytes(more.read_bytes() + b"\x0b" + block(leb(len(segments)) + active))


base = Path(sys.argv[1])
folder = base.parent
linked = base.with_suffix(".linked.wasm")
path = folder / "stripped.wasm"
raw = path.read_bytes()
if not linked.read_bytes().startswith(raw):
    raise ValueError("stripped module does not match the link")
rows = list(functions(base.with_suffix(".map")))
if list(bodies(raw)) != [size for size, _, _ in rows]:
    raise ValueError("linker map does not match code section")
first = partition(path, rows)
names = leb(len(rows))
deferred = []
for i, (_, name, _) in enumerate(rows):
    token = f"part{i}"
    names += leb(i) + block(token.encode())
    if i not in first:
        deferred.append(token)
assert len(deferred) > 300
named = folder / "named.wasm"
named.write_bytes(raw + b"\0" + block(block(b"name") + b"\1" + block(names)))
(folder / "cold.txt").write_text("\n".join(deferred) + "\n")
subprocess.run(
    [
        "wasm-split",
        named,
        "--enable-bulk-memory",
        "--enable-mutable-globals",
        "--enable-reference-types",
        "--enable-simd",
        "--enable-sign-ext",
        "--enable-multivalue",
        "--enable-nontrapping-float-to-int",
        "--no-placeholders",
        "--strip-debug",
        "--split-funcs=@" + str(folder / "cold.txt"),
        "--import-namespace=primary",
        "-o1",
        folder / "first.wasm",
        "-o2",
        folder / "more.wasm",
    ],
    check=True,
)

address, = re.findall(r"^ +([a-f0-9]+) +\w+ +4 +.*:\(\.data\.tools\)$", base.with_suffix(".map").read_text(), re.M)
activate(folder, int(address, 16), tool_data(linked, raw, rows, first))

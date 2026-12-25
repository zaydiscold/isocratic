"""Files made to hurt a reader: bombs, lying lengths, loops, deep nesting, huge counts.

    python3 -I tools/hostile.py [program]     (default bin/ask, built from ask.main)

Every file goes to its own process. A case passes when the engine answers or refuses, within the
time and memory below. A crash, a hang or a bigger appetite is a failure.
"""
import io, json, os, random, struct, subprocess, sys, tempfile, time, zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ASK = str(ROOT / (sys.argv[1] if len(sys.argv) > 1 else "bin/ask"))
SAMPLES = ROOT / "base-engine/crates/core/tests/fixtures"
SECONDS, MEGABYTES = 10.0, 1024

HEAD, TAIL = "<ChromeleonHeader>", "</ChromeleonHeader>"
def el(name, kind, inner="", more=""):
    return f'<ChromeleonElement Name="{name}" ItemType="{kind}"{more}>{inner}</ChromeleonElement>'
def shot(name):
    return el(name, "Data.Injection", el("A", "Data.Signal"), ' InjectionType="Unknown"')

def packed(files):
    b = io.BytesIO()
    with zipfile.ZipFile(b, "w", zipfile.ZIP_DEFLATED) as z:
        for name, data in files: z.writestr(name, data)
    return b.getvalue()

def patched_sizes(b, size):
    """The same archive, saying every part unpacks to `size` bytes."""
    b, at = bytearray(b), 0
    while (at := b.find(b"PK\x01\x02", at)) >= 0:
        struct.pack_into("<I", b, at + 24, size); at += 4
    at = 0
    while (at := b.find(b"PK\x03\x04", at)) >= 0:
        struct.pack_into("<I", b, at + 22, size); at += 4
    return bytes(b)

def overlapping(n):
    """n names for one and the same packed part."""
    body = packed([("header.xml", b"a" * 10_000_000)])
    start = body.find(b"PK\x01\x02"); end = body.find(b"PK\x05\x06")
    one = body[start:end]
    return body[:start] + one * n + struct.pack("<4s4H2IH", b"PK\x05\x06", 0, 0, n, n, len(one) * n, start, 0)

def looped_lcd(seed):
    """A compound document whose table of sectors points back into itself."""
    b = bytearray((SAMPLES / "labsolutions.lcd").read_bytes())
    r = random.Random(seed)
    size = 1 << struct.unpack_from("<H", b, 30)[0]
    fat = (struct.unpack_from("<I", b, 76)[0] + 1) * size
    count = size // 4
    if seed == 0:
        for i in range(count): struct.pack_into("<I", b, fat + 4*i, i)
    elif seed == 1:
        for i in range(count): struct.pack_into("<I", b, fat + 4*i, (i + 1) % count)
    else:
        for _ in range(40): struct.pack_into("<I", b, fat + 4*r.randrange(count), r.randrange(count))
    return bytes(b)

def looped_folders(seed):
    b = bytearray((SAMPLES / "labsolutions.lcd").read_bytes())
    size = 1 << struct.unpack_from("<H", b, 30)[0]
    at = (struct.unpack_from("<I", b, 48)[0] + 1) * size
    r = random.Random(seed)
    for i in range(size // 128):
        for k in (68, 72, 76): struct.pack_into("<I", b, at + 128*i + k, r.randrange(size // 128))
        struct.pack_into("<Q", b, at + 128*i + 120, r.choice([1 << 31, (1 << 62), 0xffffffff, 4096]))
    return bytes(b)

def cases():
    def header(xml, more=()): return packed([("header.xml", xml), *more])
    c = "read_cmbx"
    yield c, {}, "bomb, 1 GB header", header(b"<" + b"a" * (1 << 30))
    yield c, {}, "sizes that lie low", patched_sizes(header(b"a" * 50_000_000), 10)
    yield c, {}, "sizes that lie high", patched_sizes(header(HEAD + shot("A") + TAIL), 0xfffffff0)
    yield c, {}, "60,000 names for one part", overlapping(60000)
    yield c, {}, "60,000 empty parts", packed([(f"p{i}", b"") for i in range(60000)] + [("header.xml", HEAD + shot("A") + TAIL)])
    for depth in (10_000, 200_000):
        one = '<ChromeleonElement ItemType="Data.Folder">'
        yield c, {}, f"nested {depth:,} deep", header(HEAD + one*depth + shot("A") + "</ChromeleonElement>"*depth + TAIL)
    yield c, {}, "1,000,000 tags never closed", header(HEAD + "<a>"*1_000_000 + TAIL)
    yield c, {}, "5,000 injections, one name", header(HEAD + shot("A")*5000 + TAIL, [("s.cmd", b"\x92\x01")])
    yield c, {}, "60,000 injections", header(HEAD + shot("A")*60000 + TAIL)
    yield c, {}, "15 MB in one attribute", header(HEAD + shot("&amp;"*3_000_000) + TAIL)
    yield c, {}, "400,000 attributes on one element", header(HEAD + "<ChromeleonElement " + " ".join(f'a{i}="1"' for i in range(400_000)) + "/>" + shot("A") + TAIL)
    yield c, {}, "15 MB of open quotes", header(HEAD + '<a b="'*2_500_000 + TAIL)
    known = HEAD + el("S", "Data.Sequence", shot("A"), ' Filename="s.cmd"') + TAIL
    yield c, {}, "command record nested 100,000 deep", header(known, [("s.cmd", nested_wire(100_000))])
    yield c, {}, "command record of 15 MB of ones", header(known, [("s.cmd", b"\x08\x01"*7_500_000)])
    yield c, {}, "command record of tiny parts", header(known, [("s.cmd", b"\x92\x01\x00"*5_000_000)])
    for s in range(4):
        yield "read_vendor", {"format": "lcd"}, f"looped sectors {s}", looped_lcd(s)
        yield "read_vendor", {"format": "lcd"}, f"looped folders {s}", looped_folders(s)
        yield "open", {"name": "x.lcd"}, f"opened, looped sectors {s}", looped_lcd(s)
        yield "open", {"name": "x.lcd"}, f"opened, looped folders {s}", looped_folders(s)
    v = "read_vendor"
    yield v, {"format": "asm"}, "JSON 499,000 lists deep", b"["*499_000
    yield v, {"format": "asm"}, "JSON 499,000 lists deep, closed", b"["*499_000 + b"]"*499_000
    yield v, {"format": "asm"}, "JSON, 400,000 keys in one object", ("{" + ",".join(f'"k{i}":1' for i in range(400_000)) + "}").encode()[:8_388_608]
    yield v, {"format": "asm"}, "JSON, 8 MB of backslashes", b'{"a":"' + b"\\\\"*4_000_000 + b'"}'
    yield v, {"format": "asm"}, "JSON, a number of 8 MB", b'{"a":' + b"9"*8_000_000 + b"}"
    x = b'<?xml version="1.0"?><ChromatogramResult>'
    yield v, {"format": "chemstation"}, "XML 600,000 deep", x + b"<a>"*600_000 + b"</a>"*600_000
    yield v, {"format": "chemstation"}, "XML, entities", b'<!DOCTYPE a [<!ENTITY b "' + b"x"*100_000 + b'">]><a>' + b"&b;"*1_000_000 + b"</a>"
    yield v, {"format": "chemstation"}, "report, 8 MB in one line", b"1,"*4_000_000
    yield v, {"format": "chemstation"}, "report, 1,000,000 lines", b"1,2,3\n"*1_300_000
    yield v, {"format": "arw"}, "8 MB of quotes", b'"'*8_000_000
    yield v, {"format": "arw"}, "8 MB of tabs", b'"a"\t'*2_000_000
    t = "read_compounds"
    top = b"unit,time,name,amount,window,level\n"
    yield t, {}, "8 MB of quotes", top + b'"'*8_000_000
    yield t, {}, "4,000,000 columns", b","*8_000_000
    yield t, {}, "20,000 rows, all one name", top + b"ppm,1.5,A,1,0.2,1\n"*20_000
    yield t, {}, "20,000 rows, every name its own", top + b"".join(b"ppm,1.5,n%d,1,0.2,1\n" % i for i in range(20_000))
    yield t, {}, "20,000 rows, one name, own levels", top + b"".join(b"ppm,1.5,A,1,0.2,L%d\n" % i for i in range(20_000))
    yield t, {}, "a number of 8 MB", top + b"ppm," + b"9"*8_000_000 + b",A,1,0.2,1\n"
    big = {"source": {"sequence": [{"name": f"s{i}", "type": "Standard", "level": f"L{i%50}"} for i in range(5000)],
           "compounds": [{"name": f"c{i}", "time": i*0.01, "window": 0.2, "unit": "ppm", "levels": [{"level": f"L{k}", "amount": 1+k} for k in range(50)]} for i in range(1000)]},
           "calibration": {"unit": "ppm", "curve": "linear"}, "links": [{"run": 1}]*5000}
    yield "propose_import", big, "5,000 injections, 1,000 compounds, 50 levels", b""
    peaks = [{"time": i*0.001, "area": 1.0, "height": 1.0} for i in range(20000)]
    yield "vendor_beside", {"run": 1, "signal": 0, "peaks": peaks}, "20,000 vendor peaks beside a run", b""

def nested_wire(depth):
    """Length-delimited field 1 inside itself. The outermost lengths are the longest."""
    out, size = [], 0
    for _ in range(depth):
        n, head = size, bytearray(b"\x0a")
        while n > 127: head.append(n & 127 | 128); n >>= 7
        head.append(n); out.append(bytes(head)); size += len(head)
    return b"".join(reversed(out))

def run(case, folder, i):
    op, params, name, data = case
    f, q, a = folder/f"{i}.bin", folder/f"{i}.q", folder/f"{i}.a"
    f.write_bytes(data)
    lines = []
    if op == "vendor_beside":
        lines.append({"op": "open", "params": {"name": "agilent_hplc.cdf"}, "file": str(SAMPLES/"agilent_hplc.cdf")})
    lines.append({"op": op, "params": params, **({"file": str(f)} if data else {})})
    q.write_text("".join(json.dumps(x) + "\n" for x in lines))
    began = time.monotonic()
    p = subprocess.Popen([ASK, q, a], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    timer = __import__("threading").Timer(SECONDS * 2, p.kill); timer.start()
    err = p.stderr.read()
    _, status, use = os.wait4(p.pid, 0); timer.cancel(); p.returncode = status
    mb = use.ru_maxrss / (1 << 20 if sys.platform == "darwin" else 1 << 10)
    cpu = use.ru_utime + use.ru_stime
    reply = a.read_text(errors="replace").splitlines()[-1][:110] if a.exists() and a.stat().st_size else ""
    good = status == 0 and cpu <= SECONDS and mb <= MEGABYTES
    for x in (f, q, a): x.unlink(missing_ok=True)
    why = "" if status == 0 else f" status {status} {err.decode(errors='replace')[-160:].strip()}"
    return good, f"{'ok  ' if good else 'FAIL'} {cpu:6.2f} s {mb:6.0f} MB  {op}: {name}{why}  {reply}"

def main():
    with tempfile.TemporaryDirectory() as t, ThreadPoolExecutor(3) as pool:
        waiting, bad, n = [], 0, 0
        for i, case in enumerate(cases()):
            waiting.append(pool.submit(run, case, Path(t), i))
            if len(waiting) >= 4:
                good, line = waiting.pop(0).result(); print(line, flush=True); n += 1; bad += not good
        for w in waiting:
            good, line = w.result(); print(line, flush=True); n += 1; bad += not good
    print(f"{n} files, {bad} failed")
    return bad > 0

sys.exit(main())

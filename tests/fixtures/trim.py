"""Makes the small instrument files in this folder from the originals named in README.md.

What is kept is copied byte for byte. Traces nobody tests, layouts, folder paths and names of people
are left out. Run as: python3 -I trim.py FOLDER-WITH-ORIGINALS
"""
import re, struct, sys, zipfile
from pathlib import Path

here, given = Path(__file__).parent, Path(sys.argv[1])


def pack(name, members):
    with zipfile.ZipFile(here / name, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for n, b in members:
            # UNICORN writes the 64-bit sizes for every member, however small.
            with z.open(zipfile.ZipInfo(n, (2023, 3, 13, 15, 33, 0)), "w", force_zip64=name.startswith("unicorn")) as f:
                f.write(b)


def unicorn():
    z = zipfile.ZipFile(given / "fs_sample.zip")
    x = z.read("Chrom.1.Xml").decode()
    x = re.sub(r"<ChromatogramLayoutXml>.*?</ChromatogramLayoutXml>", "", x, flags=re.S)
    keep = {"UV 1_280", "UV 2_295", "pH", "Conc B"}
    files = []

    def curve(m):
        if re.search(r"<Name>(.*?)</Name>", m[0])[1] not in keep:
            return ""
        files.append(re.search(r"<BinaryCurvePointsFileName>(.*?)<", m[0])[1])
        return m[0]

    x = re.sub(r"<Curve .*?</Curve>", curve, x, flags=re.S)
    r = b'<Result FormatVersion="5" UNICORNVersion="7.3.0.473"><Name>Pulse 006</Name><RunIndex>6</RunIndex></Result>'
    pack("unicorn.zip", [("Chrom.1.Xml", x.encode()), *((f, z.read(f)) for f in files), ("Result.xml", r)])


def chromeleon():
    z = zipfile.ZipFile(given / "milks_sugars.cmbx")
    x = z.read("header.xml").decode("utf-8-sig")
    head, rest = x[: x.index("<ChromeleonElement Id=\"2\"")], x[x.index("<ChromeleonElement Id=\"2\"") :]
    runs = re.findall(r'<ChromeleonElement [^>]*\.Injection".*?</ChromeleonElement>', rest, re.S)
    out, files = [], []
    for i in (0, 7, 8):
        run = re.sub(r"<ChromeleonElement [^>]*(AuditTrail|ED_1_Total|Pressure)[^>]*/>", "", runs[i])
        files += re.findall(r'RawDataFilename="(.*?)"', run)
        out.append(run)
    x = re.sub(r' Url=".*?"', "", head + "".join(out) + "</ChromeleonElement></ChromeleonHeader>")
    pack("chromeleon.cmbx", [("Sugars.seq_1.cmd", b"\0"), *((f, z.read(f)) for f in files), ("header.xml", x.encode("utf-8-sig"))])


class Ole:
    """Just enough of the compound file format to copy a few streams from one file into another."""

    def __init__(self, b):
        self.b, self.size = b, 1 << struct.unpack_from("<H", b, 30)[0]
        fat = [i for i in struct.unpack_from("<109I", b, 76) if i < 0xFFFFFFFA]
        self.fat = [n for i in fat for n in struct.unpack(f"<{self.size // 4}I", self.sector(i))]
        folder = self.chain(struct.unpack_from("<I", b, 48)[0])
        self.entries = [folder[i : i + 128] for i in range(0, len(folder), 128)]
        self.small = self.chain(self.start(self.entries[0]))
        links = self.chain(struct.unpack_from("<I", b, 60)[0])
        self.links = struct.unpack(f"<{len(links) // 4}I", links)

    def sector(self, i):
        return self.b[(i + 1) * self.size : (i + 2) * self.size]

    def chain(self, i):
        out = b""
        while i < 0xFFFFFFFA:
            out, i = out + self.sector(i), self.fat[i]
        return out

    start = staticmethod(lambda e: struct.unpack_from("<I", e, 116)[0])
    name = staticmethod(lambda e: e[: max(0, struct.unpack_from("<H", e, 64)[0] - 2)].decode("utf-16le"))

    def inside(self, i):
        if i == 0xFFFFFFFF:
            return
        left, right, _ = struct.unpack_from("<3I", self.entries[i], 68)
        yield from self.inside(left)
        yield i
        yield from self.inside(right)

    def get(self, *path):
        at = 0
        for step in path:
            at = next(i for i in self.inside(struct.unpack_from("<I", self.entries[at], 76)[0]) if self.name(self.entries[i]) == step)
        e = self.entries[at]
        size, i = struct.unpack_from("<Q", e, 120)[0], self.start(e)
        if size >= 4096:
            return self.chain(i)[:size]
        out = b""
        while i < 0xFFFFFFFA:
            out, i = out + self.small[i * 64 : i * 64 + 64], self.links[i]
        return out[:size]


def compound(streams, folder):
    """Streams at the top, and streams in one folder. Every folder's entries form a plain chain to the right."""
    none, end = 0xFFFFFFFF, 0xFFFFFFFE
    top, below = list(streams), list(folder[1])
    entries = [("Root Entry", 5, None), *((n, 2, streams[n]) for n in top), (folder[0], 1, None), *((n, 2, folder[1][n]) for n in below)]
    small, links, sectors, fat = b"", [], [], []

    def store(b):
        first, n = len(sectors), (len(b) + 511) // 512
        for k in range(n):
            sectors.append(b[k * 512 : k * 512 + 512].ljust(512, b"\0"))
            fat.append(first + k + 1 if k + 1 < n else end)
        return first if n else end

    where = []
    for _, kind, b in entries:
        if b is None:
            where.append((end if kind == 5 else 0, 0))
        elif len(b) >= 4096:
            where.append((store(b), len(b)))
        else:
            first, n = len(links), (len(b) + 63) // 64
            small += b.ljust(n * 64, b"\0")
            links += [first + k + 1 if k + 1 < n else end for k in range(n)]
            where.append((first, len(b)))
    where[0] = (store(small), len(small))
    links += [none] * (-len(links) % 128)
    mini = store(struct.pack(f"<{len(links)}I", *links))
    made = b""
    for i, (name, kind, _) in enumerate(entries):
        last = i in (0, len(top) + 1, len(entries) - 1)
        child = 1 if i == 0 else len(top) + 2 if kind == 1 else none
        text = name.encode("utf-16le")
        made += text.ljust(64, b"\0") + struct.pack("<HBB3I36xIQ", len(text) + 2, kind, 1, none, none if last else i + 1, child, *where[i])
    made += (b"\0" * 68 + struct.pack("<3I", none, none, none)).ljust(128, b"\0") * (-len(entries) % 4)
    listing = store(made)
    count = 1
    while (len(fat) + count) > count * 128:
        count += 1
    places = list(range(len(fat), len(fat) + count))
    fat += [0xFFFFFFFD] * count
    fat += [none] * (-len(fat) % 128)
    sectors += [struct.pack("<128I", *fat[k : k + 128]) for k in range(0, len(fat), 128)]
    head = bytes.fromhex("d0cf11e0a1b11ae1") + b"\0" * 16 + struct.pack("<5H6x", 0x3E, 3, 0xFFFE, 9, 6)
    head += struct.pack("<9I", 0, count, listing, 0, 4096, mini, len(links) // 128, end, 0)
    return head + struct.pack("<109I", *places, *[none] * (109 - count)) + b"".join(sectors)


def shimadzu():
    o = Ole((given / "multichannel_chrom.lcd").read_bytes())
    raw = "LSS Raw Data"
    names = ["2D Data Item", "Chromatogram Ch1", "Chromatogram Ch2", "Chromatogram Ch3", "Chromatogram Status"]
    b = compound({"File Property": o.get("File Property")}, (raw, {n: o.get(raw, n) for n in names}))
    (here / "labsolutions.lcd").write_bytes(b)


def diodes():
    """Sixty of the spectra around the tallest peak. Changed: their number, in the two places that state it."""
    o, home = Ole((given / "shimadzu_tlm_sim.lcd").read_bytes()), "PDA 3D Raw Data"
    raw, at, records = o.get(home, "3D Raw Data"), 0, []
    while at < len(raw):
        size = struct.unpack_from("<I", raw, at + 12)[0]
        records.append(raw[at : at + size])
        at += size
    status, item = bytearray(o.get(home, "Status")), o.get(home, "3D Data Item")
    struct.pack_into("<I", status, 4, 60)
    item = item.replace(b"<CN>1876</CN>", b"<CN>0060</CN>", 1)
    (here / "diodes.lcd").write_bytes(compound({}, (home, {"3D Data Item": item, "3D Raw Data": b"".join(records[770:830]), "Status": bytes(status), "Wavelength Table": o.get(home, "Wavelength Table")})))


def openlab():
    """One trace, the list of what the instrument recorded, and an empty member where the spectra were."""
    z = zipfile.ZipFile(given / "MeOH1.dx")
    trace = next(n for n in z.namelist() if n.endswith(".CH"))
    spectra = next(n for n in z.namelist() if n.endswith(".UV"))
    pack("openlab.dx", [("injection.acmd", z.read("injection.acmd")), (trace, z.read(trace)), (spectra, b"")])


def masslynx():
    """Sixty scans of a diode array around its tallest moment, counted from the start of the file again."""
    idx, dat = ((given / f"_FUNC001.{e}").read_bytes() for e in ("IDX", "DAT"))
    size, out = 191 * 6, bytearray(idx[2370 * 22 : 2430 * 22])
    for i in range(60):
        struct.pack_into("<I", out, i * 22, i * size)
    pack("masslynx.zip", [("masslynx.raw/_FUNC001.DAT", dat[2370 * size : 2430 * size]), ("masslynx.raw/_FUNC001.IDX", bytes(out))])


unicorn(), chromeleon(), shimadzu(), diodes(), openlab(), masslynx()

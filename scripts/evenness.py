"""Checks the evenness of peaks by a second route. Shares no code with the engine.

  python3 scripts/evenness.py write crates/core/tests/fixtures/spectra.uv    makes the test file
  python3 scripts/evenness.py judge crates/core/tests/fixtures/spectra.uv    what it should give
  python3 scripts/evenness.py published FOLDER                               the open data of MOCCA

FOLDER holds measurements of github.com/Bayer-Group/MOCCA (MIT licence): folders that
each hold a DAD1.CSV. Needs numpy.
"""
import glob, struct, sys
from collections import Counter
import numpy as np

SPANS = [(1.05, 1.30, 1.70), (2.90, 3.20, 3.75), (4.90, 5.21, 5.75)]  # start, top, end of each peak in the test file


def write(path):
    """Simulated spectra in the layout of an Agilent .uv file, version 131. Its pace changes on the way."""
    rng = np.random.default_rng(20)
    ms = np.concatenate([np.arange(120) * 600, 120 * 600 + np.arange(260) * 1200])
    t, nm = ms / 60000, np.arange(220, 461, 8.0)
    bell = lambda x, m, w: np.exp(-0.5 * ((x - m) / w) ** 2)
    one, other = bell(nm, 270, 20) + 0.3 * bell(nm, 330, 15), bell(nm, 360, 18)
    x = 40 * np.outer(bell(t, 1.3, 0.07), one)  # one substance
    x += 60 * np.outer(bell(t, 3.2, 0.09), one) + 9 * np.outer(bell(t, 3.32, 0.09), other)  # two
    x += 30 * np.outer(bell(t, 5.2, 0.09), one) + 1.1 * np.outer(bell(t, 5.32, 0.09), other)  # a trace of the other
    x += 1.5 + rng.normal(0, 0.05, x.shape)
    head = bytearray(0x1200)
    word = lambda at, s: head.__setitem__(slice(at, at + 1 + 2 * len(s)), bytes([len(s)]) + s.encode("utf-16-le"))
    head[0:4] = b"\x03131"
    word(0x35A, "Example pair"), word(0x758, "nobody"), word(0x957, "01-Jan-26, 12:00:00"), word(0xA0E, "INVENTED.M"), word(0xC15, "mAU")
    struct.pack_into(">d", head, 0xC0D, 0.001)
    body = b""
    for i, row in enumerate(np.rint(x / 0.001).astype(int)):
        values, level = b"", 0
        for v in row:
            d = v - level
            values += struct.pack("<h", d) if abs(d) < 32768 else struct.pack("<hi", -32768, v)
            level = v
        body += struct.pack("<HHIHHH8x", 67, 22 + len(values), ms[i], 220 * 20, 460 * 20, 8 * 20) + values
    struct.pack_into(">I", head, 0x104, len(head) + len(body))
    struct.pack_into(">I", head, 0x108, len(head) // 512 + 1)
    struct.pack_into(">I", head, 0x116, len(ms))
    open(path, "wb").write(bytes(head) + body)


def read_uv(path):
    b = open(path, "rb").read()
    at, scale = (struct.unpack_from(">I", b, 0x108)[0] - 1) * 512, struct.unpack_from(">d", b, 0xC0D)[0]
    t, rows = [], []
    for _ in range(struct.unpack_from(">I", b, 0x116)[0]):
        _, size, ms, lo, hi, step = struct.unpack_from("<HHIHHH", b, at)
        p, v, row = at + 22, 0, []
        while p < at + size:
            d = struct.unpack_from("<h", b, p)[0]
            p += 2
            if d == -32768:
                v = struct.unpack_from("<i", b, p)[0]
                p += 4
            else:
                v += d
            row.append(v * scale)
        t.append(ms / 60000), rows.append(row), (at := at + size)
    return np.array(t), np.arange(lo, hi + 1, step) / 20, np.array(rows)


def line(t, X, a, b, i):
    f = ((t[i] - t[a]) / (t[b] - t[a]))[:, None]
    return X[i] - (X[a] * (1 - f) + X[b] * f)


def noise(t, X, busy, w=8):
    q = []
    for c in range(w, len(t) - w, 3):
        if not busy[c - w : c + w + 1].any():
            q.append(line(t, X, c - w, c + w, np.arange(c - 4, c + 5)).std(1).mean())
    return np.median(q)


def judge(t, X, a, i, b, A, B, s):
    """One peak from row a over its top i to row b, on a line from row A to row B, in noise s."""
    S = line(t, X, A, B, np.arange(a, b + 1))
    top = S[i - a]
    u = top / np.linalg.norm(top)
    S = S[np.ptp(S, axis=1) >= 0.1 * np.ptp(top)]
    all_ = np.linalg.norm(S, axis=1).sum()
    foreign = 100 * np.linalg.norm(S - np.outer(S @ u, u), axis=1).sum() / all_
    share = 100 * s * np.sqrt(X.shape[1]) * len(S) / all_
    r = foreign / share
    return foreign, share, len(S), "Mixed" if r > 4 else "Uneven" if r > 2 else "Even"


def published(folder):
    def load(part):
        rows = open(glob.glob(f"{folder}/*{part}*/DAD1.CSV")[0], encoding="utf-16").read().splitlines()
        a = np.array([r.split(",") for r in rows[1:] if r], float)
        return a[:, 0], np.array(rows[0].split(",")[1:], float), a[:, 1:]

    # Three gradients of one mixture, each with the blank recorded for it, and the time looked at.
    for run, blank, a, b in [("17-37-39", "16-07-02", 0.55, 2.15), ("17-30-47", "16-01-15", 0.55, 1.36), ("17-42-48", "15-56-08", 0.55, 1.08)]:
        (t, nm, X), (tb, _, Xb) = load(run), load(blank)
        X = (X - np.array([np.interp(t, tb, c) for c in Xb.T]).T)[:, (nm >= 230) & (nm <= 450)]
        keep = (t >= a) & (t <= b)
        t, X = t[keep], X[keep]
        m, peaks = X.max(1), []
        for i in range(1, len(t) - 1):
            if not (m[i] > m[i - 1] and m[i] >= m[i + 1]):
                continue
            left = m[: i + 1][::-1]
            right = m[i:]
            low = [v[: np.argmax(v > m[i])].min() if (v > m[i]).any() else v.min() for v in (left, right)]
            if m[i] - max(low) < 8:
                continue
            p = q = i
            while p > 0 and m[p - 1] < m[p] + 0.3 and m[p] > 0.02 * m[i]:
                p -= 1
            while q < len(t) - 1 and m[q + 1] < m[q] + 0.3 and m[q] > 0.02 * m[i]:
                q += 1
            peaks.append((p, i, q))
        busy, groups = np.zeros(len(t), bool), []
        for k, p in enumerate(peaks):
            busy[max(0, p[0] - 6) : p[2] + 7] = True
            if k and p[0] <= peaks[k - 1][2] + 1 and m[p[0]] >= 0.05 * min(m[p[1]], m[peaks[k - 1][1]]):
                groups[-1].append(p)
            else:
                groups.append([p])
        s, words = noise(t, X, busy), Counter()
        for g in groups:
            for p in g:
                f, n, _, word = judge(t, X, *p, g[0][0], g[-1][2], s)
                words[word] += 1
                print(f"  {t[p[1]]:.3f} min  mismatch {f:.2f}%  noise {n:.2f}%  {word}")
        print(run, dict(words))


if __name__ == "__main__":
    what, where = sys.argv[1:]
    if what == "write":
        write(where)
    elif what == "published":
        published(where)
    else:
        t, nm, X = read_uv(where)
        k = np.unravel_index(X.argmax(), X.shape)
        print(X.shape, "highest", round(X.max(), 6), "at", t[k[0]], nm[k[1]], "first", X[0, :3])
        near = lambda v: int(abs(t - v).argmin())
        spans = [tuple(map(near, s)) for s in SPANS]
        Y, busy = X[:, (nm >= 230) & (nm <= 450)], np.zeros(len(t), bool)
        for a, _, b in spans:
            busy[a - 4 : b + 5] = True
        s = noise(t, Y, busy)
        print("noise", round(s, 5))
        for a, i, b in spans:
            print(t[[a, i, b]].round(5), *judge(t, Y, a, i, b, a, b, s))
        j = abs(nm - 276).argmin()
        print("mean of 268 to 284 nm at 3.2 min", X[near(3.2), j - 1 : j + 2].mean())
        a, i, b = spans[1]
        print("spectrum at 3.2 min above the line, first three", line(t, X, a, b, np.array([i]))[0, :3])

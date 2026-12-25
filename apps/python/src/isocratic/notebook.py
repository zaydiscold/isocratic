"""The picture of a run in a notebook: each trace with its peaks."""

from __future__ import annotations

import html
import math
from bisect import bisect_left
from typing import Any

WIDTH, HEIGHT, LEFT, BOTTOM, TOP, RIGHT = 760, 200, 56, 28, 14, 10


def _thin(t: list[float], v: list[float], columns: int) -> tuple[list[float], list[float]]:
    """Keeps the lowest and highest point of every column, so a narrow peak cannot vanish."""
    n = len(v)
    if n <= 2 * columns:
        return t, v
    keep = [0]
    for k in range(columns):
        a, b = k * n // columns, (k + 1) * n // columns
        if b > a:
            keep += sorted({min(range(a, b), key=v.__getitem__), max(range(a, b), key=v.__getitem__)})
    keep.append(n - 1)
    return [t[i] for i in keep], [v[i] for i in keep]


def _ticks(lo: float, hi: float, about: int = 6) -> list[float]:
    span = hi - lo
    if not span > 0:
        return [lo]
    step = 10.0 ** math.floor(math.log10(span / about))
    for m in (1, 2, 5, 10):
        if span / (step * m) <= about:
            step *= m
            break
    first = math.ceil(lo / step) * step
    return [first + i * step for i in range(int((hi - first) / step + 1e-9) + 1)]


def signal_svg(signal: Any, peaks: list[dict] | None = None) -> str:
    """One trace as SVG. ``peaks`` are Isocratic's; the instrument software's are drawn when there
    are none of those.
    """
    time, values = signal.time.tolist(), signal.values.tolist()
    points = [(a, b) for a, b in zip(time, values) if math.isfinite(b)]
    if not points:
        return f"<p>{html.escape(signal.name)}: nothing to draw</p>"
    t, v = _thin([a for a, _ in points], [b for _, b in points], WIDTH - LEFT - RIGHT)
    lo, hi = min(v), max(v)
    if hi == lo:
        hi = lo + 1
    t0, t1 = float(t[0]), float(t[-1])
    if t1 == t0:
        t1 = t0 + 1

    def x(a: float) -> float:
        return LEFT + (a - t0) / (t1 - t0) * (WIDTH - LEFT - RIGHT)

    def y(b: float) -> float:
        return HEIGHT - BOTTOM - (b - lo) / (hi - lo) * (HEIGHT - BOTTOM - TOP)

    parts = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH} {HEIGHT}" width="100%" '
             f'style="max-width:{WIDTH}px;font:11px system-ui,sans-serif;background:#fff;color:#222">']
    own = peaks if peaks is not None else []
    for p in own:
        a, b = p["start_min"], p["end_min"]
        inside = [(c, d) for c, d in points if a <= c <= b]
        if inside:
            tt, vv = _thin([c for c, _ in inside], [d for _, d in inside], 200)
            base = p.get("baseline") or [vv[0], vv[-1]]
            pts = " ".join(f"{x(c):.1f},{y(d):.1f}" for c, d in zip(tt, vv))
            parts.append(f'<polygon points="{x(a):.1f},{y(base[0]):.1f} {pts} {x(b):.1f},{y(base[1]):.1f}" '
                         f'fill="#4c78a8" fill-opacity="0.25" stroke="none"/>')
            parts.append(f'<line x1="{x(a):.1f}" y1="{y(base[0]):.1f}" x2="{x(b):.1f}" y2="{y(base[1]):.1f}" stroke="#d62728"/>')
    pts = " ".join(f"{x(a):.1f},{y(b):.1f}" for a, b in zip(t, v))
    parts.append(f'<polyline points="{pts}" fill="none" stroke="#222" stroke-width="1"/>')
    if peaks is not None:
        labels = [(p["retention_min"], None) for p in own]
        note = f"{len(own)} peaks"
    else:
        vendor = signal._vendor
        labels = [(p["retention_min"], None) for p in vendor if p.get("retention_min") is not None]
        note = f"{len(labels)} peaks of the instrument software" if labels else "no peaks worked out yet: run.peaks()"
    for at, _ in labels[:60]:
        i = min(max(bisect_left(time, at), 0), len(values) - 1)
        top = y(values[i] if math.isfinite(values[i]) else lo)
        parts.append(f'<path d="M{x(at):.1f},{top - 3:.1f}l-3,-6h6z" fill="#d62728"/>')
        parts.append(f'<text x="{x(at):.1f}" y="{max(top - 11, 9):.1f}" text-anchor="middle" fill="#d62728">{at:.2f}</text>')
    base_y = HEIGHT - BOTTOM
    parts.append(f'<line x1="{LEFT}" y1="{base_y}" x2="{WIDTH - RIGHT}" y2="{base_y}" stroke="#888"/>')
    for tick in _ticks(t0, t1, 8):
        parts.append(f'<line x1="{x(tick):.1f}" y1="{base_y}" x2="{x(tick):.1f}" y2="{base_y + 4}" stroke="#888"/>')
        parts.append(f'<text x="{x(tick):.1f}" y="{base_y + 16}" text-anchor="middle" fill="#555">{tick:g}</text>')
    for tick in _ticks(lo, hi, 4):
        parts.append(f'<text x="{LEFT - 6}" y="{y(tick) + 4:.1f}" text-anchor="end" fill="#555">{tick:g}</text>')
    title = f"{signal.name} ({signal.units or 'no unit'} against {signal.axis}), {note}"
    parts.append(f'<text x="{LEFT}" y="{HEIGHT - 2}" fill="#555">{html.escape(title)}</text>')
    parts.append("</svg>")
    return "".join(parts)


def run_html(run: Any) -> str:
    head = f"<p><b>{html.escape(run.file)}</b> {html.escape(run.format)}"
    if run.sample:
        head += f", sample {html.escape(run.sample)}"
    out = [head + "</p>"]
    out += [signal_svg(s, run._found.get(s.index)) for s in run.signals[:4]]
    if len(run.signals) > 4:
        out.append(f"<p>and {len(run.signals) - 4} more signals</p>")
    out += [f"<p><b>Note:</b> {html.escape(n)}</p>" for n in run.notes]
    return "".join(out)

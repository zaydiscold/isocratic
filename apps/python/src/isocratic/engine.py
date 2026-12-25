"""An engine: the runs it has open, and every operation it answers."""

from __future__ import annotations

import base64
import ctypes as C
import json
import os
import re
import threading
import weakref
from collections import deque
from pathlib import Path
from typing import TYPE_CHECKING, Any, Mapping

from . import _lib, arrays, errors

if TYPE_CHECKING:
    from .run import Demo, Run

_WAVEFORM = ("ch", "uv")
# A file that says its folder is a run of Waters MassLynx.
_MASSLYNX = re.compile(r"_FUNCTNS\.INF|_CHRO\d+\.DAT|_FUNC\d+\.IDX", re.IGNORECASE)


def encode(params: Any) -> bytes:
    """Settings as the JSON text the engine reads. Text and bytes pass through as they are.

    >>> encode({"run": 1})
    b'{"run":1}'
    >>> encode(None)
    b'{}'
    """
    if params is None:
        return b"{}"
    if isinstance(params, bytes):
        return params
    if isinstance(params, str):
        return params.encode("utf-8")
    return json.dumps(params, default=_plain, allow_nan=False, separators=(",", ":"), ensure_ascii=False).encode("utf-8")


def _plain(x: Any) -> Any:
    if hasattr(x, "tolist"):  # NumPy's numbers and arrays, and the standard library's
        return x.tolist()
    if isinstance(x, os.PathLike):
        return os.fspath(x)
    raise TypeError(f"cannot send a {type(x).__name__} to the engine")


def _free(handle: int) -> None:
    _lib.lib.iso_free(handle)


class Engine:
    """One engine. Runs opened in it can be processed, compared and drawn together.

    An engine is safe to use from several threads: it does one thing at a time. For work in
    parallel, give each thread its own.

    >>> with Engine() as e:
    ...     e.version()
    '2.0.0'
    """

    def __init__(self) -> None:
        _lib.enter()
        handle = _lib.lib.iso_new()
        if handle == 0:
            raise errors.EngineCrashed(_lib.trap() or "no room for another engine", "Close engines that are not used.")
        self._handle = handle
        self._lock = threading.RLock()
        self._dead: str | None = None
        self._closed: deque[int] = deque()
        self._finalizer = weakref.finalize(self, _free, handle)

    def __enter__(self) -> "Engine":
        return self

    def __exit__(self, *exc: object) -> None:
        self.close()

    def __repr__(self) -> str:
        state = "crashed" if self._dead else "open" if self._finalizer.alive else "closed"
        return f"<isocratic.Engine {state}>"

    def __reduce__(self) -> Any:
        raise TypeError("an engine cannot be pickled: open the files in the process that uses them")

    @property
    def usable(self) -> bool:
        """False once the engine has been closed or has crashed."""
        return self._dead is None and self._finalizer.alive

    def close(self) -> None:
        """Lets the engine and every run in it go. Arrays already read stay yours."""
        with self._lock:
            self._finalizer()

    # The calls -----------------------------------------------------------------

    def _ready(self) -> None:
        if self._dead is not None:
            raise errors.EngineCrashed(f"this engine crashed earlier: {self._dead}", errors.CRASH_NEXT)
        if not self._finalizer.alive:
            raise errors.Refused("this engine is closed", "Make a new Engine().")
        _lib.enter()

    def _crash(self) -> errors.EngineCrashed:
        self._dead = _lib.trap() or "the engine gave no answer"
        return errors.EngineCrashed(self._dead, errors.CRASH_NEXT)

    def _say(self, operation: str, function: Any, *arguments: Any) -> bytes:
        """One call that answers with text. Holds the lock and has checked the engine."""
        size = C.c_uint64(0)
        status = function(self._handle, *arguments, C.byref(size))
        if status == 0:
            raise self._crash()
        if status == _lib.GONE:
            raise errors.Refused("this engine is closed", "Make a new Engine().")
        if status == _lib.BUSY:
            raise errors.EngineBusy("the engine is busy", "Give each thread its own Engine().")
        reply = C.create_string_buffer(size.value)
        if _lib.lib.iso_reply(self._handle, reply, size.value) != _lib.OK:
            raise self._crash()
        if status == _lib.OK:
            return reply.raw
        words = reply.raw.decode("utf-8", "replace")
        if status == _lib.MISSING:
            raise errors.NotPorted(words, errors.NOT_PORTED_NEXT, operation)
        raise errors.Refused(words, errors.next_step(operation))

    def _drain(self) -> None:
        # Runs that were garbage collected are closed here, never from inside the collector.
        while self._closed:
            run = self._closed.popleft()
            op, params = b"close", encode({"id": run})
            self._say("close", _lib.lib.iso_call, op, len(op), params, len(params), b"", 0)

    def call_raw(self, operation: str, params: Any = None, data: bytes = b"") -> bytes:
        """Runs one operation and gives the reply as the engine wrote it, JSON in bytes."""
        op, text = operation.encode("utf-8"), encode(params)
        data = bytes(data)
        with self._lock:
            self._ready()
            self._drain()
            return self._say(operation, _lib.lib.iso_call, op, len(op), text, len(text), data, len(data))

    def call(self, operation: str, params: Any = None, data: bytes = b"") -> Any:
        """Runs any operation of the engine by name. ``data`` is a file's bytes, for ``open`` and
        ``report``.

        >>> Engine().call("version")
        {'version': '2.0.0'}
        >>> Engine().call("nonsense")
        Traceback (most recent call last):
        ...
        isocratic.errors.Refused: unknown operation nonsense
        Next: Change what the message names, then call again.
        """
        return json.loads(self.call_raw(operation, params, data))

    # Arrays --------------------------------------------------------------------

    def _array(self, function: Any, kind: str, *arguments: Any, shape: tuple[int, int] | None = None) -> Any:
        """An array the engine holds: asks its length, then has it copied. None when there is none."""
        with self._lock:
            self._ready()
            n = function(self._handle, *arguments, None, 0)
            if n == 0 and _lib.trap() is not None:
                raise self._crash()
            if n == -_lib.GONE:
                raise errors.Refused("this engine is closed", "Make a new Engine().")
            if n == -_lib.BUSY:
                raise errors.EngineBusy("the engine is busy", "Give each thread its own Engine().")
            if n < 0:
                return None
            out = arrays.empty(kind, n)
            if n and function(self._handle, *arguments, *arrays.pointer(out)) != n:
                raise self._crash()
            return arrays.sealed(out, shape)

    # Files ---------------------------------------------------------------------

    def _open_bytes(self, data: bytes, name: str, options: Mapping[str, Any]) -> dict:
        label = name.encode("utf-8", "surrogateescape").decode("utf-8", "replace").encode("utf-8")
        text = encode(options)
        with self._lock:
            self._ready()
            self._drain()
            reply = self._say("open", _lib.lib.iso_open, label, len(label), text, len(text), data, len(data))
            return json.loads(reply)

    def open(
        self,
        source: Any,
        *,
        name: str | None = None,
        time_unit: str | None = None,
        injection: int | str | None = None,
        join: "Run | None" = None,
        beside: list[str] | None = None,
    ) -> "Run":
        """Opens a chromatogram: a path, the bytes of a file, or a file object opened for bytes.

        A folder that holds one run is opened as 1.0 opens it: an Agilent ``.D`` with every trace
        and spectra file in it and the instrument software's report, or a Waters MassLynx ``.raw``.

        ``name`` is what the file is called, which helps to tell formats apart; it is taken from
        the path. ``time_unit`` is "min" or "s" for a text file that does not say. ``injection``
        chooses one from a file that holds a whole sequence. ``join`` adds the signals to a run
        already open, for detectors that save one file for each wavelength.

        >>> rows = "".join(f"{i / 100},{1 + (20 <= i < 30)}\\n" for i in range(40))
        >>> run = Engine().open(("time,signal\\n" + rows).encode(), name="a.csv")
        >>> run.signals[0].values[18:22].tolist()
        [1.0, 1.0, 2.0, 2.0]
        """
        from .run import Run

        if join is not None and join.engine is not self:
            raise errors.Refused("the run to add to is open in another engine", "Open both with the same Engine().")
        options: dict[str, Any] = {}
        if time_unit is not None:
            options["time_unit"] = time_unit
        if injection is not None:
            options["injection"] = injection
        if join is not None:
            options["join"] = join.id
        if beside:
            options["beside"] = list(beside)

        if isinstance(source, (str, os.PathLike)):
            path = Path(source)
            if path.is_dir():
                return self._open_folder(path, options)
            data, name = path.read_bytes(), name or path.name
        elif isinstance(source, (bytes, bytearray, memoryview)):
            data = bytes(source)
        elif hasattr(source, "read"):
            data = source.read()
            if not isinstance(data, bytes):
                raise TypeError("open the file for bytes: open(path, 'rb')")
            given = getattr(source, "name", None)
            if name is None and isinstance(given, str):
                name = os.path.basename(given)
        else:
            raise TypeError(f"open takes a path, bytes or a file, not {type(source).__name__}")

        meta = self._open_bytes(data, name or "file", options)
        if join is not None:
            join._take(meta)
            return join
        return Run(self, meta)

    def _open_folder(self, folder: Path, options: dict[str, Any]) -> "Run":
        from .run import Run

        entries = sorted(folder.iterdir())
        files = [p for p in entries if p.is_file()]
        if any(_MASSLYNX.fullmatch(p.name) for p in files):
            return Run(self, self._open_bytes(self._pack(files), folder.name, options))
        traces = [p for kind in _WAVEFORM for p in files if p.suffix.lower() == "." + kind]
        if not traces:
            runs = [p for p in files if p.suffix.lower() == ".dx" and not p.name.startswith("._")]
            wanted = options.pop("injection", None)
            if wanted is None and len(runs) == 1:
                return self.open(runs[0])
            for i, p in enumerate(runs):
                if wanted in (i + 1, p.name, p.stem):
                    return self.open(p, time_unit=options.get("time_unit"))
            if not runs:
                raise errors.Refused(f"{folder.name}: no .ch or .dx trace and no .uv spectra inside",
                                     "Name the folder of one run, or a file inside it.")
            names = ", ".join(f"{i + 1} ({p.name})" for i, p in enumerate(runs))
            raise errors.Refused(f"{folder.name}: this folder holds {len(runs)} runs: {names}",
                                 "Choose one with injection=, by number or name.")
        others = [p.name for p in entries if p not in traces]
        first = dict(options, beside=others) if others else dict(options)
        run = Run(self, self._open_bytes(traces[0].read_bytes(), traces[0].name, first))
        for path in traces[1:]:
            try:
                run._take(self._open_bytes(path.read_bytes(), path.name, dict(options, join=run.id)))
            except errors.IsocraticError:
                run.close()
                raise
        report = {p.name.lower(): p for p in files}
        found = report.get("result.xml") or report.get("report.txt")
        if found is not None:
            run.instrument_report(found)
        return run

    def pack_folder(self, folder: Any) -> bytes:
        """A Waters MassLynx ``.raw`` folder as one file: what ``open`` reads, what gets the
        fingerprint, and what to keep beside a project (``raw_files`` and ``raw_pack``).
        """
        files = [p for p in sorted(Path(folder).iterdir()) if p.is_file()]
        if not any(_MASSLYNX.fullmatch(p.name) for p in files):
            raise errors.Refused(f"{Path(folder).name}: this is not a folder of Waters MassLynx",
                                 "Name the .raw folder of one run. Other folders are opened by open().")
        return self._pack(files)

    def _pack(self, files: list[Path]) -> bytes:
        """The needed files of a Waters MassLynx folder as one file, which is what gets a
        fingerprint. The mass spectra stay where they are: they can be gigabytes.
        """
        listed = [[p.name, p.stat().st_size] for p in files]
        functions = next((p.read_bytes() for p in files if p.name.upper() == "_FUNCTNS.INF"), b"")
        take = [files[i] for i in self.call("raw_files", {"files": listed}, functions)["take"]]
        parts = [p.read_bytes() for p in take]
        sizes = [[p.name, len(b)] for p, b in zip(take, parts)]
        return base64.b64decode(self.call("raw_pack", {"files": sizes}, b"".join(parts))["data"])

    def inside(self, source: Any) -> list[dict] | None:
        """The injections a file holds, numbered from one, or None when it holds one run."""
        if isinstance(source, (str, os.PathLike)):
            data = Path(source).read_bytes()
        elif isinstance(source, (bytes, bytearray, memoryview)):
            data = bytes(source)
        else:
            data = source.read()
        return self.call("inside", None, data)["injections"]

    def demo(self) -> "Demo":
        """The runs of the demo, and the method that goes with them."""
        from .run import Demo, Run

        reply = self.call("demo")
        runs = []
        for item in reply["runs"]:
            runs.append((Run(self, item["run"]), item["role"], item["amount"]))
        return Demo(runs, reply["method"])

    # The rest of the engine ------------------------------------------------------

    def version(self) -> str:
        """The version of the engine."""
        return self.call("version")["version"]

    def defaults(self) -> dict:
        """The method the engine starts from, with every setting at its default.

        >>> Engine().defaults()["calibration"]["curve"]
        'linear'
        """
        return self.call("defaults")

    def record(self, entry: Mapping[str, Any], previous: str = "") -> dict:
        """Adds an entry to an audit trail. Each hash covers the entry and the hash before it.

        >>> e = Engine()
        >>> first = e.record({"action": "Open file"})
        >>> sorted(first)
        ['entry', 'hash', 'previous']
        """
        return self.call("record", {"entry": dict(entry), "previous": previous})

    def seal(self, project: Mapping[str, Any]) -> str:
        """One fingerprint over everything in a project that can change a result.

        >>> project = {"method": {}, "runs": [{"file": "a.csv", "sha256": "00"}], "trail": []}
        >>> len(Engine().seal(project))
        64
        """
        return self.call("seal", dict(project))["contents"]

    def verify(self, project: Mapping[str, Any]) -> "Verdict":
        """Checks a project's audit trail, and that nothing sealed in it was changed.

        >>> e = Engine()
        >>> project = {"method": {}, "runs": [{"file": "a.csv", "sha256": "00"}], "trail": []}
        >>> e.verify(project).intact
        False
        >>> project["trail"] = [e.record({"action": "Save", "contents": e.seal(project)})]
        >>> e.verify(project).intact
        True
        """
        return Verdict(self.call("verify", dict(project)))


class Verdict(dict):
    """What ``verify`` found. False in a test when the project is not intact.

    >>> bool(Verdict({"intact": False, "problem": "altered"}))
    False
    """

    @property
    def intact(self) -> bool:
        """True when the trail holds and nothing sealed in it was changed."""
        return bool(self.get("intact"))

    @property
    def problem(self) -> str | None:
        """What is wrong, in the engine's words, or None."""
        return self.get("problem")

    def __bool__(self) -> bool:
        return self.intact

    def __repr__(self) -> str:
        return "<intact>" if self.intact else f"<NOT INTACT: {self.problem}>"


_shared: Engine | None = None
_shared_lock = threading.Lock()


def default() -> Engine:
    """The engine behind ``isocratic.open`` and the other module functions. A new one is made if the
    last one was closed or crashed.
    """
    global _shared
    with _shared_lock:
        if _shared is None or not _shared.usable:
            _shared = Engine()
        return _shared

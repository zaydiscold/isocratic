"""Build the engine library and put it in a wheel.

    python wheels.py                      a wheel for this machine
    python wheels.py linux-x64 ...        wheels for other systems, from a Mac
    python wheels.py --lib                only the library, into src/, for working on the package

Targets: macos-arm64, linux-x64, linux-arm64, windows-x64. Not Intel Macs, see BLOCKED below.

A Mac has no Linux or Windows headers or C library. Zig carries both, so it does the last step
(linking) and the clang that Blood already uses does the rest. Give it Zig with

    python3 -m venv .venv-zig && .venv-zig/bin/pip install ziglang

Nothing is uploaded anywhere. The wheels land in dist/.
"""

from __future__ import annotations

import base64
import hashlib
import os
import platform
import re
import shlex
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
PACKAGE = HERE / "src" / "isocratic"
BUILD = HERE / "build"
DIST = HERE / "dist"

# The oldest system each wheel says it runs on.
MACOS = "11.0"
GLIBC = (2, 17)

TARGETS = {
    "macos-arm64": ("libisocratic.dylib", "macosx_11_0_arm64"),
    "linux-x64": ("libisocratic.so", "manylinux_2_17_x86_64.manylinux2014_x86_64"),
    "linux-arm64": ("libisocratic.so", "manylinux_2_17_aarch64.manylinux2014_aarch64"),
    "windows-x64": ("isocratic.dll", "win_amd64"),
}

# Targets that must not be shipped, and why.
BLOCKED = {
    "macos-x64": "Blood 0.0.22 cannot build the engine for Intel Macs as it should: the usual build fails to link, "
                 "and only an unusual one with --lto full gets through. "
                 "No Intel wheel until a newer compiler builds it the usual way.",
}


# ---------------------------------------------------------------------------------------------
# The compiler Blood calls when we build for another system
# ---------------------------------------------------------------------------------------------

def clang() -> str:
    return os.environ.get("ISOCRATIC_CLANG", "/opt/homebrew/opt/llvm@22/bin/clang")


def zig() -> "list[str]":
    if os.environ.get("ISOCRATIC_ZIG"):
        return [os.environ["ISOCRATIC_ZIG"]]
    python = HERE / ".venv-zig" / "bin" / "python"
    if not python.exists():
        raise SystemExit("Linux and Windows builds need Zig: python3 -m venv .venv-zig && .venv-zig/bin/pip install ziglang")
    return [str(python), "-m", "ziglang"]


# Flags clang accepts from Blood that Zig's linker does not.
ZIG_REFUSES = {
    "-Wl,--push-state", "-Wl,--as-needed", "-Wl,--pop-state", "-Wl,-z,nopack-relative-relocs",
    "-Wl,--exclude-libs,ALL", "-Wl,--no-dependent-libraries", "--no-dependent-libraries", "--push-state", "--as-needed", "--pop-state", "-lgcc_s",
    "-lmsvcrt", "-lucrt", "-lvcruntime", "-llegacy_stdio_definitions", "-fms-runtime-lib=dll", "-fuse-ld=lld",
    "--target=x86_64-unknown-linux-gnu", "--target=aarch64-unknown-linux-gnu", "--target=x86_64-pc-windows-msvc",
}


def rewrite(target: str, words: "list[str]", linking: bool) -> "list[str]":
    out: "list[str]" = []
    skip = False
    for word in words:
        if skip:
            skip = False
            continue
        if linking:
            if word == "-Xlinker" and target == "windows-x64":
                skip = True
                continue
            if word in ZIG_REFUSES or word.startswith(("-Wl,--icf", "--icf", "-Wl,--undefined-version", "--undefined-version")) or (target == "windows-x64" and (word.startswith("-Wl,/") or word.endswith(".res"))):
                continue
            if word == "-lsynchronization":
                word = "-lapi-ms-win-core-synch-l1-2-0"
        out.append(word)
    return out


def linker(target: str, args: "list[str]") -> None:
    """Stand in for clang: compile with clang, link for another system with Zig."""
    linking = not ({"-c", "-E", "-S", "--version"} & set(args))
    out = []
    for arg in rewrite(target, args, linking):
        if arg.startswith("@") and os.path.isfile(arg[1:]):  # not "@rpath/...", which is a value
            path = Path(arg[1:])
            words = rewrite(target, shlex.split(path.read_text()), linking)
            quoted = ('"%s"' % w.replace("\\", "/" if target == "windows-x64" else "\\\\").replace('"', '\\"') for w in words)
            path.write_text("\n".join(quoted))
        out.append(arg)
    if not linking:
        os.execv(clang(), [clang(), *out])
    triple = {
        "linux-x64": f"x86_64-linux-gnu.{GLIBC[0]}.{GLIBC[1]}",
        "linux-arm64": f"aarch64-linux-gnu.{GLIBC[0]}.{GLIBC[1]}",
        "windows-x64": "x86_64-windows-gnu",
    }[target]
    command = [*zig(), "cc", "-target", triple, *out]
    if target == "windows-x64":
        # MSVC code expects this marker from the C runtime we are not linking.
        stub = BUILD / "shims" / target / "fltused.c"
        stub.write_text("int _fltused = 0x9875;\n")
        command.append(str(stub))
    else:
        command += ["-lunwind", "-s"]
    os.execv(command[0], command)


# ---------------------------------------------------------------------------------------------
# Library
# ---------------------------------------------------------------------------------------------

def host() -> str:
    machine = "arm64" if platform.machine().lower() in ("arm64", "aarch64") else "x64"
    system = {"Darwin": "macos", "Linux": "linux", "Windows": "windows"}[platform.system()]
    return f"{system}-{machine}"


def library(target: str) -> Path:
    if target in BLOCKED:
        raise SystemExit(f"{target}: {BLOCKED[target]}")
    name, _ = TARGETS[target]
    out = BUILD / target / name
    out.parent.mkdir(parents=True, exist_ok=True)
    blood = shutil.which("blood") or str(Path.home() / ".blood" / "bin" / "blood")
    env = dict(os.environ)
    env.setdefault("BLOOD_JOBS", "3")
    command = [blood, "build", "pylib", "--emit", "cdylib", "-o", str(out)]
    if target.startswith("macos"):
        env["MACOSX_DEPLOYMENT_TARGET"] = MACOS
    if target.endswith("x64"):
        # Blood's default is x86-64-v3, which needs AVX2: an older lab PC would die on the first
        # call with an illegal instruction. v2 is what every 64-bit PC since 2009 has.
        env["BLOOD_CPU"] = "x86-64-v2"
    cross = target != host()
    if cross and target != "macos-arm64":
        # Blood reads the compiler's name to choose its flags, so the stand-in is called clang.
        shim = BUILD / "shims" / target / "clang"
        shim.parent.mkdir(parents=True, exist_ok=True)
        shim.write_text(f'#!/bin/sh\nexec "{sys.executable}" -I "{Path(__file__).resolve()}" --linker {target} "$@"\n')
        shim.chmod(0o755)
        env["BLOOD_CC"] = str(shim)
    if cross:
        command += ["--target", target]
    if cross and target.startswith("linux"):
        # Blood's default for Linux leaves LLVM bitcode for the linker, and Zig's cannot finish it.
        command += ["--lto", "off"]
    subprocess.run(command, cwd=ROOT, env=env, check=True)
    check(target, out)
    return out


def check(target: str, path: Path) -> None:
    """The parts of the tag that can be read off the file."""
    data = path.read_bytes()
    if target.startswith("linux"):
        newest = max((int(a), int(b)) for a, b in re.findall(rb"GLIBC_(\d+)\.(\d+)", data))
        if newest > GLIBC:
            raise SystemExit(f"{path} needs glibc {newest[0]}.{newest[1]}, newer than the wheel would say")
    for symbol in (b"iso_call", b"iso_abi", b"blood_last_trap_code"):
        if symbol not in data:
            raise SystemExit(f"{path} does not carry {symbol.decode()}")


# ---------------------------------------------------------------------------------------------
# Wheel
# ---------------------------------------------------------------------------------------------

def version() -> str:
    found = re.search(r'^__version__ = "([^"]+)"', (PACKAGE / "__init__.py").read_text(), re.M)
    assert found, "no version in isocratic/__init__.py"
    return found.group(1)


def metadata() -> str:
    head = [
        "Metadata-Version: 2.4",
        "Name: isocratic",
        f"Version: {version()}",
        "Summary: Open chromatography files and get peak areas in a DataFrame",
        "License-Expression: GPL-3.0-or-later",
        "License-File: LICENSE",
        *[f"License-File: licenses/{p.name}" for p in sorted((HERE / "licenses").iterdir())],
        "Project-URL: Repository, https://github.com/zaydiscold/isocratic",
        "Requires-Python: >=3.10",
        "Provides-Extra: numpy",
        'Requires-Dist: numpy>=1.22; extra == "numpy"',
        "Provides-Extra: pandas",
        'Requires-Dist: pandas; extra == "pandas"',
        'Requires-Dist: numpy>=1.22; extra == "pandas"',
        "Classifier: Intended Audience :: Science/Research",
        "Classifier: Topic :: Scientific/Engineering :: Chemistry",
        "Description-Content-Type: text/markdown",
    ]
    return "\n".join(head) + "\n\n" + (HERE / "README.md").read_text()


def wheel(target: str, built: Path, directory: Path = DIST) -> Path:
    name, tag = TARGETS[target]
    info = f"isocratic-{version()}.dist-info"
    files: "dict[str, bytes]" = {}
    for source in sorted(PACKAGE.rglob("*")):
        if source.is_file() and source.suffix in (".py", ".typed") and "__pycache__" not in source.parts:
            files[source.relative_to(PACKAGE.parent).as_posix()] = source.read_bytes()
    files[f"isocratic/_native/{name}"] = built.read_bytes()
    files[f"{info}/METADATA"] = metadata().encode()
    files[f"{info}/WHEEL"] = (
        "Wheel-Version: 1.0\nGenerator: isocratic\nRoot-Is-Purelib: false\n"
        + "".join(f"Tag: py3-none-{one}\n" for one in tag.split("."))
    ).encode()
    files[f"{info}/licenses/LICENSE"] = (HERE / "LICENSE").read_bytes()
    for notice in sorted((HERE / "licenses").iterdir()):
        files[f"{info}/licenses/licenses/{notice.name}"] = notice.read_bytes()
    record = "".join(
        f"{path},sha256={base64.urlsafe_b64encode(hashlib.sha256(data).digest()).rstrip(b'=').decode()},{len(data)}\n"
        for path, data in files.items()
    )
    files[f"{info}/RECORD"] = (record + f"{info}/RECORD,,\n").encode()
    directory.mkdir(parents=True, exist_ok=True)
    out = directory / f"isocratic-{version()}-py3-none-{tag}.whl"
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as archive:
        for path, data in files.items():
            entry = zipfile.ZipInfo(path, date_time=(1980, 1, 1, 0, 0, 0))
            entry.compress_type = zipfile.ZIP_DEFLATED
            entry.external_attr = (0o755 if path.endswith(("dylib", ".so", ".dll")) else 0o644) << 16
            archive.writestr(entry, data)
    return out


# pip install ./apps/python, on a machine that has Blood.
def build_wheel(wheel_directory, config_settings=None, metadata_directory=None) -> str:
    return wheel(host(), library(host()), Path(wheel_directory)).name


def get_requires_for_build_wheel(config_settings=None) -> "list[str]":
    return []


def main(args: "list[str]") -> None:
    if args[:1] == ["--linker"]:
        linker(args[1], args[2:])
    if args == ["--lib"]:
        built = library(host())
        (PACKAGE / "_native").mkdir(exist_ok=True)
        shutil.copy2(built, PACKAGE / "_native" / built.name)
        print(PACKAGE / "_native" / built.name)
        return
    for target in args:
        if target in BLOCKED:
            raise SystemExit(f"{target}: {BLOCKED[target]}")
    unknown = [a for a in args if a not in TARGETS]
    if unknown:
        raise SystemExit(f"unknown target {unknown[0]}; the targets are {', '.join(TARGETS)}")
    for target in args or [host()]:
        out = wheel(target, library(target))
        print(f"{out} ({out.stat().st_size / 1e6:.1f} MB)")


if __name__ == "__main__":
    main(sys.argv[1:])

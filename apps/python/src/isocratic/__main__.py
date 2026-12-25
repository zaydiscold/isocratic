"""The command line: ``isocratic open FILE`` and ``isocratic call OPERATION [SETTINGS.json]``."""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

from . import errors
from .engine import Engine


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="isocratic", description="Chromatography on the Isocratic engine.")
    verbs = parser.add_subparsers(dest="verb", required=True)
    opening = verbs.add_parser("open", help="say what a file holds")
    opening.add_argument("file")
    calling = verbs.add_parser("call", help="run one operation of the engine and print its reply")
    calling.add_argument("operation")
    calling.add_argument("settings", nargs="?", help="a JSON file, or - for standard input")
    calling.add_argument("--data", help="a file whose bytes go with the operation")
    args = parser.parse_args(argv)
    try:
        with Engine() as engine:
            if args.verb == "open":
                print(engine.open(args.file))
            else:
                if args.settings == "-":
                    params = sys.stdin.buffer.read()
                elif args.settings:
                    params = Path(args.settings).read_bytes()
                else:
                    params = None
                data = Path(args.data).read_bytes() if args.data else b""
                sys.stdout.buffer.write(engine.call_raw(args.operation, params, data) + b"\n")
    except (errors.IsocraticError, OSError) as e:
        print(f"isocratic: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

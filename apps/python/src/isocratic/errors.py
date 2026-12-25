"""What can go wrong. Every error keeps the engine's own words and says what to do next."""

from __future__ import annotations


class IsocraticError(Exception):
    """Anything this package raises.

    ``words`` is what the engine said, unchanged. ``next_step`` says what to do about it.

    >>> e = Refused("this file holds no signal", "Open another file.")
    >>> e.words
    'this file holds no signal'
    >>> print(e)
    this file holds no signal
    Next: Open another file.
    """

    def __init__(self, words: str, next_step: str = "") -> None:
        super().__init__(words, next_step)
        self.words = words
        self.next_step = next_step

    def __str__(self) -> str:
        return f"{self.words}\nNext: {self.next_step}" if self.next_step else self.words


class Refused(IsocraticError, ValueError):
    """The engine will not do this: the file, the settings or the question do not allow it."""


class NotPorted(IsocraticError, NotImplementedError):
    """This part of Isocratic 2 is not finished, so there is no answer. ``operation`` names it."""

    def __init__(self, words: str, next_step: str = "", operation: str = "") -> None:
        super().__init__(words, next_step)
        self.operation = operation


class EngineCrashed(IsocraticError, RuntimeError):
    """The engine hit a fault. The process carries on; that engine cannot be used again."""


class EngineBusy(IsocraticError, RuntimeError):
    """The engine was in use by another thread outside this package's own lock."""


def next_step(operation: str) -> str:
    """What to try after a refusal of ``operation``."""
    if operation in ("open", "inside"):
        return ("Do what the message says. If the format is not read, export the run from the instrument "
                "software as AIA (.cdf) or as a two column CSV and open that.")
    if operation in ("process", "export", "figure", "print_report"):
        return "Change the method or the run as the message says, then call again."
    if operation in ("highest", "picture", "spectrum", "evenness", "band", "bands", "split", "assay", "pair"):
        return "This needs a diode array run (run.spectra is None for others) and the settings the message names."
    if operation in ("together", "two", "steady", "explain", "compare"):
        return "Change which runs are compared, or the method, as the message says."
    if operation in ("interval", "intervals", "recovery", "chiral", "balance"):
        return "Give what the message asks for; docs/inside/numbers.md, section D, lists each calculation's inputs."
    if operation in ("windows", "window_rules", "apply_rules", "correct_times"):
        return "Change the window, rule or times the message names; docs/inside/windows.md gives each shape."
    if operation.startswith(("plan", "sep_")):
        return "Change the question as the message says; docs/methods.md and docs/inside/separations.md give each shape."
    return "Change what the message names, then call again."


NOT_PORTED_NEXT = "Use Isocratic 1.0 for this step, or install a newer isocratic when the part is in it."
CRASH_NEXT = "Make a new Engine() and open the files again. Please report the message and, if you can, the file."

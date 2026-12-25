"""The examples on docs/inside/python.md, run as they are written."""

from __future__ import annotations

import doctest
import re
from pathlib import Path

import pytest

PAGE = Path(__file__).resolve().parents[3] / "docs" / "inside" / "python.md"


def test_the_examples_on_the_page(tmp_path, monkeypatch):
    if not PAGE.exists():
        pytest.skip("docs/inside/python.md is not beside this copy of the tests")
    monkeypatch.chdir(tmp_path)
    # A closing fence would be read as expected output, so the fences become empty lines.
    text = re.sub(r"^```.*$", "", PAGE.read_text(encoding="utf-8"), flags=re.M)
    examples = doctest.DocTestParser().get_doctest(text, {}, PAGE.name, str(PAGE), 0)
    said: list[str] = []
    result = doctest.DocTestRunner().run(examples, out=said.append)
    assert result.failed == 0, "".join(said)
    assert result.attempted > 40

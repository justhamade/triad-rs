#!/usr/bin/env python3
"""Unit tests for scripts/sync_release_version.py. They only touch a temporary directory."""
from __future__ import annotations

import pathlib
import tempfile
import unittest

from sync_release_version import NEW_OUTPUT, sync

TEXT = (
    "Created `a` (22 files; from crates.io =0.2.0).\n"
    "These shipped in 0.2.0.\n"
    "`cargo install cargo-triad` is 0.2.0, and `new` pins `=0.2.0`\n"
)
RULES = {"a.md": [NEW_OUTPUT, r"is {V}, and `new` pins `={V}`"]}


class SyncTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = pathlib.Path(tmp.name)
        self.file = self.root / "a.md"
        self.file.write_text(TEXT)

    def test_check_reports_stale_lines_and_writes_nothing(self):
        stale, problems = sync(self.root, RULES, "0.2.1", write=False)
        self.assertEqual(stale, ["a.md:1", "a.md:3"])
        self.assertEqual(problems, [])
        self.assertEqual(self.file.read_text(), TEXT)

    def test_write_updates_claims_and_keeps_history(self):
        sync(self.root, RULES, "0.2.1", write=True)
        self.assertEqual(
            self.file.read_text(),
            TEXT.replace("=0.2.0", "=0.2.1").replace("is 0.2.0,", "is 0.2.1,"),
        )
        self.assertEqual(sync(self.root, RULES, "0.2.1", write=False), ([], []))

    def test_a_pattern_or_file_that_disappears_is_an_error(self):
        rules = {"a.md": [r"no such line {V}"], "gone.md": [NEW_OUTPUT]}
        stale, problems = sync(self.root, rules, "0.2.0", write=True)
        self.assertEqual(stale, [])
        self.assertEqual(len(problems), 2)


if __name__ == "__main__":
    unittest.main()

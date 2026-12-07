#!/usr/bin/env python3
"""Unit tests for scripts/sync_release_version.py. They only touch a temporary directory."""
from __future__ import annotations

import pathlib
import re
import tempfile
import unittest

from sync_release_version import NEW_OUTPUT, ROOT, RULES as REAL_RULES, sync, workspace_version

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

    def test_only_version_groups_are_rewritten(self):
        sync(self.root, {"a.md": [r"(These|Those) shipped in {V}"]}, "0.2.1", write=True)
        self.assertEqual(self.file.read_text(), TEXT.replace("in 0.2.0.", "in 0.2.1."))


# Files that say which release is current. Each must be covered by RULES.
CURRENT_CLAIMS = [
    "docs/publishing.md",
    "docs/status.md",
    "docs/faq.md",
    "docs/tutorial.md",
    "docs/skills.md",
    "docs/unreleased.md",
    "plugin/README.md",
    *(
        f"crates/{name}/README.md"
        for name in ("triad-core", "triad-http", "triad-runtime", "triad-store-postgres", "triad-web")
    ),
]
NEXT = "999.0.0"


class RehearsalTests(unittest.TestCase):
    """Bump a copy of the real files and look at what is left."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = pathlib.Path(tmp.name)
        self.current = workspace_version(ROOT)
        self.rules = {rel: REAL_RULES[rel] for rel in CURRENT_CLAIMS}
        for rel in self.rules:
            path = self.root / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes((ROOT / rel).read_bytes())

    def read(self, rel):
        return (self.root / rel).read_text()

    def test_check_fails_for_every_stale_file(self):
        stale, problems = sync(self.root, self.rules, NEXT, write=False)
        self.assertEqual(problems, [])
        self.assertEqual({entry.rsplit(":", 1)[0] for entry in stale}, set(CURRENT_CLAIMS))

    def test_no_current_claim_is_left_behind(self):
        sync(self.root, self.rules, NEXT, write=True)
        v = re.escape(self.current)
        claim = re.compile(
            rf"={v}\b|(?<!and )\b{v} is on crates\.io|\*\*{v}\*\* is |"
            rf"cargo-triad`? \({v}|[Aa]fter {v}\b|That is {v}\b|Pin {v}\b"
        )
        left = [
            f"{rel}: {line}"
            for rel in CURRENT_CLAIMS
            for line in self.read(rel).splitlines()
            if claim.search(line)
        ]
        self.assertEqual(left, [])
        self.assertEqual(sync(self.root, self.rules, NEXT, write=False), ([], []))

    def test_security_table_only_moves_the_current_row(self):
        rel = "SECURITY.md"
        before = (ROOT / rel).read_text()
        (self.root / rel).write_text(before)
        sync(self.root, {rel: REAL_RULES[rel]}, NEXT, write=True)
        row = f"| {self.current} | The published release"
        self.assertIn(row, before)
        self.assertEqual(self.read(rel), before.replace(row, f"| {NEXT} | The published release"))

    def test_history_is_kept(self):
        before = {rel: self.read(rel) for rel in CURRENT_CLAIMS}
        sync(self.root, self.rules, NEXT, write=True)
        history = re.compile(r"(?:shipped in|published in|new in|--version) \d+\.\d+\.\d+")
        for rel, text in before.items():
            self.assertEqual(history.findall(self.read(rel)), history.findall(text), rel)


if __name__ == "__main__":
    unittest.main()

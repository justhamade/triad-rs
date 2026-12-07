#!/usr/bin/env python3
"""Unit tests for scripts/release_publish.py.

These tests never call crates.io and never run `cargo publish`. They check the
partial-resume command plan: already-published crates are `--exclude`d, and
cargo-triad is published last.
"""
from __future__ import annotations

import unittest

from release_publish import TOOL, command_plan

CORE = "triad-rs-core@0.2.0"
MACROS = "triad-rs-macros@0.2.0"
CLI = "triad-rs-cli@0.2.0"
RUNTIME = "triad-rs-runtime@0.2.0"
HTTP = "triad-rs-http@0.2.0"
STORE = "triad-rs-store-postgres@0.2.0"
WEB = "triad-rs-web@0.2.0"
CARGO_TRIAD = f"{TOOL}@0.2.0"
LIBS = [MACROS, CORE, CLI, RUNTIME, HTTP, STORE, WEB]
ALL = [*LIBS, CARGO_TRIAD]


def names_after_exclude(cmd: list[str]) -> list[str]:
    return [cmd[i + 1] for i, flag in enumerate(cmd) if flag == "--exclude"]


class CommandPlanTests(unittest.TestCase):
    def test_fresh_release_excludes_only_cargo_triad_then_publishes_it_last(self):
        commands, warnings = command_plan([], ALL)
        self.assertEqual(warnings, [])
        self.assertEqual(len(commands), 2)
        self.assertEqual(commands[0][:4], ["publish", "--workspace", "--locked", "--exclude"])
        self.assertEqual(names_after_exclude(commands[0]), [TOOL])
        self.assertEqual(commands[1], ["publish", "-p", TOOL, "--locked"])

    def test_partial_resume_excludes_already_published_libraries(self):
        existing = [MACROS, CORE, CLI]
        missing = [RUNTIME, HTTP, STORE, WEB, CARGO_TRIAD]
        commands, warnings = command_plan(existing, missing)
        self.assertEqual(warnings, [])
        self.assertEqual(len(commands), 2)
        excluded = names_after_exclude(commands[0])
        self.assertEqual(commands[0][:3], ["publish", "--workspace", "--locked"])
        self.assertEqual(excluded[0], TOOL)
        self.assertEqual(excluded[1:], ["triad-rs-cli", "triad-rs-core", "triad-rs-macros"])
        self.assertEqual(commands[1], ["publish", "-p", TOOL, "--locked"])
        for already in existing:
            self.assertIn(already.split("@", 1)[0], excluded)
        for needed in ["triad-rs-runtime", "triad-rs-http", "triad-rs-web", "triad-rs-store-postgres"]:
            self.assertNotIn(needed, excluded)

    def test_only_cargo_triad_left_skips_workspace_publish(self):
        commands, warnings = command_plan(LIBS, [CARGO_TRIAD])
        self.assertEqual(warnings, [])
        self.assertEqual(commands, [["publish", "-p", TOOL, "--locked"]])

    def test_all_already_published_is_a_no_op(self):
        commands, warnings = command_plan(ALL, [])
        self.assertEqual(warnings, [])
        self.assertEqual(commands, [])

    def test_libraries_left_after_cargo_triad_warns_then_excludes_it(self):
        existing = [CARGO_TRIAD, MACROS]
        missing = [CORE, CLI, RUNTIME, HTTP, STORE, WEB]
        commands, warnings = command_plan(existing, missing)
        self.assertEqual(len(warnings), 1)
        self.assertIn("cargo-triad was already published", warnings[0])
        self.assertEqual(len(commands), 1)
        excluded = names_after_exclude(commands[0])
        self.assertEqual(excluded[0], TOOL)
        self.assertIn("triad-rs-macros", excluded)
        self.assertNotIn("triad-rs-core", excluded)

    def test_overlap_is_an_error(self):
        with self.assertRaises(ValueError):
            command_plan([CORE], [CORE, CARGO_TRIAD])


if __name__ == "__main__":
    unittest.main()

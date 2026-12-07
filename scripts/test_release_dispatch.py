#!/usr/bin/env python3
"""Unit tests for scripts/release_dispatch.py.

These tests never call GitHub, never call crates.io, and never dispatch a
workflow. They check tag allowlisting and the re-run decision: an existing tag
at GITHUB_SHA still dispatches when publish was never started or already failed.
"""
from __future__ import annotations

import contextlib
import io
import json
import unittest
from unittest import mock

import release_dispatch

from release_dispatch import (
    Decision,
    TagMissingError,
    decide,
    dispatch_with_retry,
    load_releases,
    publish_already_triggered,
    resolve_tag,
    runs_for_tag,
    tag_for_version,
    validate_release_tags,
)

SHA = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
OTHER = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
RELEASES = [
    {"package_name": "triad-rs-core", "version": "0.2.1", "tag": "v0.2.1", "prs": []},
    {"package_name": "cargo-triad", "version": "0.2.1", "tag": "v0.2.1", "prs": []},
]


class ParseTests(unittest.TestCase):
    def test_load_releases_accepts_a_list(self):
        self.assertEqual(load_releases(json.dumps(RELEASES)), RELEASES)

    def test_load_releases_accepts_the_release_plz_cli_object(self):
        self.assertEqual(load_releases(json.dumps({"releases": RELEASES})), RELEASES)

    def test_load_releases_treats_empty_and_null_as_no_releases(self):
        self.assertEqual(load_releases(""), [])
        self.assertEqual(load_releases(None), [])
        self.assertEqual(load_releases("null"), [])
        self.assertEqual(load_releases('{"releases":[]}'), [])

    def test_resolve_tag_from_releases(self):
        self.assertEqual(resolve_tag(RELEASES, None), "v0.2.1")

    def test_resolve_tag_from_workspace_version_when_releases_empty(self):
        self.assertEqual(resolve_tag([], "0.2.1"), "v0.2.1")

    def test_mixed_versions_are_an_error(self):
        mixed = [RELEASES[0], {**RELEASES[1], "version": "0.2.2", "tag": "v0.2.2"}]
        with self.assertRaises(ValueError):
            resolve_tag(mixed, None)

    def test_tag_must_be_v_x_y_z(self):
        with self.assertRaises(ValueError):
            tag_for_version("main")
        with self.assertRaises(ValueError):
            tag_for_version("v0.2")
        with self.assertRaises(ValueError):
            tag_for_version("v0.2.1-rc.1")
        with self.assertRaises(ValueError):
            tag_for_version("release.yml")
        self.assertEqual(tag_for_version("0.2.1"), "v0.2.1")
        self.assertEqual(tag_for_version("v0.2.1"), "v0.2.1")

    def test_release_objects_must_use_the_same_tag(self):
        bad = [RELEASES[0], {**RELEASES[1], "tag": "cargo-triad-v0.2.1"}]
        with self.assertRaises(ValueError):
            validate_release_tags(bad, "v0.2.1")
        validate_release_tags(RELEASES, "v0.2.1")

    def test_release_object_without_a_tag_or_version_is_rejected(self):
        for key in ("tag", "version"):
            with self.subTest(key=key):
                partial = {k: v for k, v in RELEASES[1].items() if k != key}
                with self.assertRaises(ValueError):
                    validate_release_tags([RELEASES[0], partial], "v0.2.1")


class DecisionTests(unittest.TestCase):
    def test_new_release_dispatches(self):
        decision = decide(
            tag="v0.2.1",
            tag_sha=SHA,
            head_sha=SHA,
            crates_already_published=False,
            runs=[],
            expect_tag=True,
        )
        self.assertEqual(decision, Decision("dispatch", "dispatch release.yml on v0.2.1"))

    def test_rerun_after_failed_dispatch_dispatches_again(self):
        runs = [
            {"status": "completed", "conclusion": "failure", "headBranch": "v0.2.1", "headSha": SHA}
        ]
        decision = decide(
            tag="v0.2.1",
            tag_sha=SHA,
            head_sha=SHA,
            crates_already_published=False,
            runs=runs,
            expect_tag=False,
        )
        self.assertEqual(decision.action, "dispatch")

    def test_rerun_when_release_plz_reports_no_releases_still_dispatches(self):
        # The tag job was red after a failed gh workflow run. Re-running it,
        # release-plz sees the tag and returns an empty list.
        decision = decide(
            tag="v0.2.1",
            tag_sha=SHA,
            head_sha=SHA,
            crates_already_published=False,
            runs=[],
            expect_tag=False,
        )
        self.assertEqual(decision.action, "dispatch")

    def test_skip_when_a_run_is_already_in_progress_or_waiting(self):
        for status in ("queued", "in_progress", "waiting"):
            with self.subTest(status=status):
                decision = decide(
                    tag="v0.2.1",
                    tag_sha=SHA,
                    head_sha=SHA,
                    crates_already_published=False,
                    runs=[{"status": status, "conclusion": "", "headBranch": "v0.2.1"}],
                    expect_tag=False,
                )
                self.assertEqual(decision.action, "skip")

    def test_skip_when_a_run_already_succeeded(self):
        decision = decide(
            tag="v0.2.1",
            tag_sha=SHA,
            head_sha=SHA,
            crates_already_published=False,
            runs=[{"status": "completed", "conclusion": "success", "headBranch": "v0.2.1"}],
            expect_tag=False,
        )
        self.assertEqual(decision.action, "skip")

    def test_dispatch_when_previous_runs_failed_or_were_cancelled(self):
        for conclusion in ("failure", "cancelled", "timed_out", "startup_failure"):
            with self.subTest(conclusion=conclusion):
                self.assertFalse(
                    publish_already_triggered(
                        [{"status": "completed", "conclusion": conclusion}]
                    )
                )
                decision = decide(
                    tag="v0.2.1",
                    tag_sha=SHA,
                    head_sha=SHA,
                    crates_already_published=False,
                    runs=[{"status": "completed", "conclusion": conclusion, "headBranch": "v0.2.1"}],
                    expect_tag=False,
                )
                self.assertEqual(decision.action, "dispatch")

    def test_skip_when_crates_are_already_on_crates_io(self):
        decision = decide(
            tag="v0.2.1",
            tag_sha=SHA,
            head_sha=SHA,
            crates_already_published=True,
            runs=[],
            expect_tag=False,
        )
        self.assertEqual(decision.action, "skip")
        self.assertIn("crates.io", decision.reason)

    def test_later_push_to_main_does_not_dispatch(self):
        decision = decide(
            tag="v0.2.1",
            tag_sha=SHA,
            head_sha=OTHER,
            crates_already_published=False,
            runs=[],
            expect_tag=False,
        )
        self.assertEqual(decision.action, "skip")
        self.assertIn("not this commit", decision.reason)

    def test_no_tag_without_a_new_release_is_a_skip(self):
        decision = decide(
            tag="v0.2.1",
            tag_sha=None,
            head_sha=SHA,
            crates_already_published=False,
            runs=[],
            expect_tag=False,
        )
        self.assertEqual(decision, Decision("skip", "tag v0.2.1 does not exist"))

    def test_missing_tag_after_a_new_release_is_an_error(self):
        with self.assertRaises(TagMissingError):
            decide(
                tag="v0.2.1",
                tag_sha=None,
                head_sha=SHA,
                crates_already_published=False,
                runs=[],
                expect_tag=True,
            )

    def test_reject_a_non_version_ref(self):
        with self.assertRaises(ValueError):
            decide(
                tag="main",
                tag_sha=SHA,
                head_sha=SHA,
                crates_already_published=False,
                runs=[],
                expect_tag=True,
            )


class RunsForTagTests(unittest.TestCase):
    def test_keeps_runs_for_this_tag_and_commit(self):
        runs = [
            {"headBranch": "v0.2.1", "headSha": SHA, "status": "completed", "conclusion": "failure"},
            {"headBranch": "v0.2.0", "headSha": OTHER, "status": "completed", "conclusion": "success"},
            {"headBranch": "v0.2.1", "headSha": OTHER, "status": "completed", "conclusion": "success"},
            {"headBranch": "main", "headSha": SHA, "status": "completed", "conclusion": "success"},
        ]
        matched = runs_for_tag(runs, "v0.2.1", SHA)
        self.assertEqual(len(matched), 1)
        self.assertEqual(matched[0]["conclusion"], "failure")


class DispatchRetryTests(unittest.TestCase):
    def test_retries_then_succeeds(self):
        calls = {"n": 0}

        def runner(repo, tag):
            calls["n"] += 1
            if calls["n"] < 3:
                raise RuntimeError("transient")
            self.assertEqual((repo, tag), ("justhamade/triad-rs", "v0.2.1"))

        sleeps: list[float] = []
        dispatch_with_retry(
            "justhamade/triad-rs",
            "v0.2.1",
            attempts=5,
            gap_secs=0.01,
            runner=runner,
            sleeper=sleeps.append,
        )
        self.assertEqual(calls["n"], 3)
        self.assertEqual(sleeps, [0.01, 0.01])

    def test_exhausted_retries_exit(self):
        def runner(repo, tag):
            raise RuntimeError("still failing")

        with self.assertRaises(SystemExit) as raised:
            dispatch_with_retry(
                "justhamade/triad-rs",
                "v0.2.1",
                attempts=3,
                gap_secs=0,
                runner=runner,
                sleeper=lambda _delay: None,
            )
        self.assertIn("failed to dispatch release.yml on v0.2.1", str(raised.exception))


class MainTests(unittest.TestCase):
    """The whole job step, with git, GitHub and crates.io replaced by fakes."""

    def run_main(self, *, releases="[]", tag_sha=SHA, runs=(), published=False):
        probe = {"side_effect": published} if isinstance(published, BaseException) else {
            "return_value": published
        }
        env = {"GITHUB_SHA": SHA, "GITHUB_REPOSITORY": "owner/repo", "RELEASES": releases}
        fakes = mock.patch.multiple(
            release_dispatch,
            fetch_tags=mock.DEFAULT,
            peel_tag=mock.Mock(return_value=tag_sha),
            workspace_version=mock.Mock(return_value="0.2.1"),
            list_workflow_runs=mock.Mock(return_value=list(runs)),
            all_crates_on_crates_io=mock.Mock(**probe),
            dispatch_with_retry=mock.DEFAULT,
        )
        quiet = io.StringIO()
        with mock.patch.dict("os.environ", env), fakes as mocks:
            with contextlib.redirect_stdout(quiet), contextlib.redirect_stderr(quiet):
                code = release_dispatch.main([])
        return code, mocks["dispatch_with_retry"]

    def test_rerun_with_no_releases_dispatches(self):
        code, dispatched = self.run_main()
        self.assertEqual(code, 0)
        dispatched.assert_called_once_with("owner/repo", "v0.2.1")

    def test_crates_io_probe_failure_still_dispatches(self):
        for error in (OSError("down"), SystemExit("HTTP 500")):
            with self.subTest(error=error):
                _code, dispatched = self.run_main(published=error)
                dispatched.assert_called_once_with("owner/repo", "v0.2.1")

    def test_published_release_does_not_dispatch(self):
        code, dispatched = self.run_main(published=True)
        self.assertEqual(code, 0)
        dispatched.assert_not_called()

    def test_tag_on_another_commit_does_not_dispatch(self):
        code, dispatched = self.run_main(tag_sha=OTHER)
        self.assertEqual(code, 0)
        dispatched.assert_not_called()

    def test_new_release_with_a_missing_tag_fails_the_job(self):
        with mock.patch.object(release_dispatch.time, "sleep"):
            code, dispatched = self.run_main(releases=json.dumps(RELEASES), tag_sha=None)
        self.assertEqual(code, 1)
        dispatched.assert_not_called()


if __name__ == "__main__":
    unittest.main()

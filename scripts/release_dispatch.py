#!/usr/bin/env python3
"""Dispatch release.yml on vX.Y.Z after release-plz tags, including re-runs.

A tag created with GITHUB_TOKEN does not start other workflows, so the tag job
calls this script to `gh workflow run release.yml --ref vX.Y.Z`.

release-plz treats an existing tag as already released and returns no releases.
Re-running the tag job must still dispatch when that tag points at GITHUB_SHA,
unless a release.yml run on the tag is already in progress or has succeeded, or
every publishable crate is already on crates.io at that version.

Does not publish. Does not print secrets.

Usage:
  scripts/release_dispatch.py         # decide, and dispatch if needed
  scripts/release_dispatch.py --plan  # print the decision; do not dispatch
"""
from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import time
from dataclasses import dataclass

WORKFLOW = "release.yml"
TAG_RE = re.compile(r"^v[0-9]+\.[0-9]+\.[0-9]+$")
DISPATCH_ATTEMPTS = 5
DISPATCH_GAP_SECS = 5
# A run in one of these statuses means dispatch already succeeded (including
# waiting on the `release` environment reviewer). Failed or cancelled runs do
# not count; a re-run must dispatch again.
LIVE_STATUSES = frozenset(
    {"queued", "in_progress", "waiting", "pending", "requested", "action_required"}
)


@dataclass(frozen=True)
class Decision:
    action: str  # "dispatch" or "skip"
    reason: str


class TagMissingError(Exception):
    """The expected vX.Y.Z tag is not in this clone yet."""


def load_releases(raw: str | None) -> list[dict]:
    text = (raw or "").strip()
    if not text or text == "null":
        return []
    data = json.loads(text)
    if isinstance(data, dict) and "releases" in data:
        data = data["releases"]
    if data is None:
        return []
    if not isinstance(data, list):
        raise ValueError(f"releases must be a list, got {type(data).__name__}")
    return data


def shared_version(releases: list[dict]) -> str:
    if not releases:
        raise ValueError("no releases")
    versions = {item.get("version") for item in releases}
    if len(versions) != 1 or not next(iter(versions)):
        raise ValueError(f"expected one shared version, got {sorted(versions)!r}")
    return str(next(iter(versions)))


def tag_for_version(version: str) -> str:
    tag = version if version.startswith("v") else f"v{version}"
    if not TAG_RE.fullmatch(tag):
        raise ValueError(f"ref {tag!r} is not an allowed vX.Y.Z tag")
    return tag


def validate_release_tags(releases: list[dict], tag: str) -> None:
    for item in releases:
        item_tag = item.get("tag")
        if item_tag != tag:
            raise ValueError(f"release tag {item_tag!r} != {tag!r}")
        version = item.get("version")
        if not version or tag_for_version(str(version)) != tag:
            raise ValueError(f"release version {version!r} does not match {tag}")


def resolve_tag(releases: list[dict], workspace_version: str | None) -> str:
    if releases:
        tag = tag_for_version(shared_version(releases))
        validate_release_tags(releases, tag)
        return tag
    if not workspace_version:
        raise ValueError("no release-plz releases and no workspace version")
    return tag_for_version(workspace_version)


def shas_equal(left: str, right: str) -> bool:
    return bool(left) and bool(right) and left.lower() == right.lower()


def publish_already_triggered(runs: list[dict]) -> bool:
    for run in runs:
        status = (run.get("status") or "").lower()
        conclusion = (run.get("conclusion") or "").lower()
        if status in LIVE_STATUSES:
            return True
        if status == "completed" and conclusion == "success":
            return True
    return False


def runs_for_tag(runs: list[dict], tag: str, head_sha: str) -> list[dict]:
    """release.yml runs aimed at this tag (and, when a SHA is present, this commit)."""
    wanted = []
    for run in runs:
        branch = run.get("headBranch") or ""
        sha = run.get("headSha") or ""
        if branch not in {tag, f"refs/tags/{tag}"}:
            continue
        if sha and not shas_equal(sha, head_sha):
            continue
        wanted.append(run)
    return wanted


def decide(
    *,
    tag: str,
    tag_sha: str | None,
    head_sha: str,
    crates_already_published: bool,
    runs: list[dict],
    expect_tag: bool,
) -> Decision:
    """Return whether to dispatch release.yml on `tag`.

    Dispatch when the tag peels to this commit and publish has not already been
    triggered successfully (or completed) and the crates are not already on
    crates.io. A missing tag is an error only when a new release was just
    created (`expect_tag`).
    """
    if not TAG_RE.fullmatch(tag):
        raise ValueError(f"ref {tag!r} is not an allowed vX.Y.Z tag")
    if tag_sha is None:
        if expect_tag:
            raise TagMissingError(f"tag {tag} is not in this clone")
        return Decision("skip", f"tag {tag} does not exist")
    if not shas_equal(tag_sha, head_sha):
        return Decision(
            "skip",
            f"tag {tag} points at {tag_sha}, not this commit {head_sha}",
        )
    if crates_already_published:
        return Decision(
            "skip",
            f"all publishable crates are already on crates.io at {tag[1:]}",
        )
    if publish_already_triggered(runs):
        return Decision(
            "skip",
            f"release.yml already running or succeeded on {tag}",
        )
    return Decision("dispatch", f"dispatch release.yml on {tag}")


def peel_tag(tag: str) -> str | None:
    try:
        sha = subprocess.check_output(
            ["git", "rev-parse", "--verify", f"refs/tags/{tag}^{{commit}}"],
            text=True,
            stderr=subprocess.DEVNULL,
        ).strip()
    except subprocess.CalledProcessError:
        return None
    return sha or None


def fetch_tags() -> None:
    subprocess.check_call(["git", "fetch", "origin", "--tags", "--force"])


def workspace_version() -> str:
    from release_publish import publishable_packages

    packages = publishable_packages()
    versions = {p["version"] for p in packages}
    names = ", ".join(f"{p['name']}@{p['version']}" for p in packages)
    if len(versions) != 1:
        raise SystemExit(f"publishable crates have mixed versions: {names}")
    return next(iter(versions))


def all_crates_on_crates_io(version: str) -> bool:
    from release_publish import probe, publishable_packages

    packages = publishable_packages()
    if any(package["version"] != version for package in packages):
        return False
    _existing, missing = probe(packages)
    return not missing


def list_workflow_runs(repo: str, tag: str) -> list[dict]:
    raw = subprocess.check_output(
        [
            "gh",
            "run",
            "list",
            "--workflow",
            WORKFLOW,
            "--repo",
            repo,
            "--branch",
            tag,
            "--json",
            "databaseId,status,conclusion,headBranch,event,headSha,url",
            "--limit",
            "50",
        ],
        text=True,
    )
    return json.loads(raw)


def dispatch(repo: str, tag: str) -> None:
    subprocess.check_call(
        ["gh", "workflow", "run", WORKFLOW, "--repo", repo, "--ref", tag]
    )


def dispatch_with_retry(
    repo: str,
    tag: str,
    *,
    attempts: int = DISPATCH_ATTEMPTS,
    gap_secs: float = DISPATCH_GAP_SECS,
    runner=dispatch,
    sleeper=time.sleep,
) -> None:
    last_error: Exception | None = None
    for attempt in range(1, attempts + 1):
        try:
            runner(repo, tag)
            print(f"dispatched {WORKFLOW} on {tag}")
            return
        except Exception as exc:  # noqa: BLE001 — retry, then fail the job
            last_error = exc
            print(f"dispatch attempt {attempt}/{attempts} failed: {exc}", file=sys.stderr)
            if attempt < attempts:
                sleeper(gap_secs)
    raise SystemExit(f"failed to dispatch {WORKFLOW} on {tag}: {last_error}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--plan",
        action="store_true",
        help="print the decision and do not dispatch",
    )
    args = parser.parse_args(argv)

    head_sha = os.environ.get("GITHUB_SHA") or ""
    if not head_sha:
        raise SystemExit("GITHUB_SHA is not set")
    repo = os.environ.get("GITHUB_REPOSITORY") or ""
    if not repo:
        raise SystemExit("GITHUB_REPOSITORY is not set")

    releases = load_releases(os.environ.get("RELEASES"))
    version = shared_version(releases) if releases else workspace_version()
    tag = resolve_tag(releases, version)
    expect_tag = bool(releases)

    fetch_tags()
    tag_sha = peel_tag(tag)
    if tag_sha is None and expect_tag:
        time.sleep(DISPATCH_GAP_SECS)
        fetch_tags()
        tag_sha = peel_tag(tag)

    runs: list[dict] = []
    crates_already_published = False
    if tag_sha is not None and shas_equal(tag_sha, head_sha):
        runs = runs_for_tag(list_workflow_runs(repo, tag), tag, head_sha)
        try:
            crates_already_published = all_crates_on_crates_io(tag[1:])
        except (Exception, SystemExit) as exc:  # a probe failure must not skip dispatch
            print(f"crates.io probe failed ({exc}); not treating as published", file=sys.stderr)
            crates_already_published = False

    try:
        decision = decide(
            tag=tag,
            tag_sha=tag_sha,
            head_sha=head_sha,
            crates_already_published=crates_already_published,
            runs=runs,
            expect_tag=expect_tag,
        )
    except TagMissingError as exc:
        print(str(exc), file=sys.stderr)
        return 1

    print(decision.reason)
    if decision.action == "skip" or args.plan:
        return 0
    dispatch_with_retry(repo, tag)
    return 0


if __name__ == "__main__":
    sys.exit(main())

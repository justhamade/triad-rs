#!/usr/bin/env python3
"""Plan or run a resumable crates.io publish for this workspace.

A re-run after a partial publish skips crate versions already on crates.io and
uploads the rest. Libraries are published first with `cargo publish --workspace`
(excluding `cargo-triad` and any version that already exists). `cargo-triad` is
published last, after the libraries its `new` command pins.

Does not print secrets. `cargo publish` reads `CARGO_REGISTRY_TOKEN` from the
environment; this script never logs it.

Usage:
  scripts/release_publish.py --plan      # probe crates.io, print the plan, do not upload
  scripts/release_publish.py --publish   # probe, then publish only the missing crates
"""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
import time
import urllib.error
import urllib.request

USER_AGENT = "triad-rs-release (https://github.com/justhamade/triad-rs)"
API = "https://crates.io/api/v1/crates"
TOOL = "cargo-triad"
REQUEST_GAP_SECS = 1.0
HTTP_TIMEOUT_SECS = 30
MAX_RETRIES = 5


def workspace_root() -> str:
    return subprocess.check_output(
        ["cargo", "metadata", "--no-deps", "--format-version", "1", "--locked"],
        text=True,
    )


def publishable_packages():
    meta = json.loads(workspace_root())
    packages = [p for p in meta["packages"] if p.get("publish") != []]
    if not packages:
        raise SystemExit("no publishable workspace packages")
    return sorted(packages, key=lambda p: p["name"])


def crate_version_exists(name: str, version: str) -> bool:
    url = f"{API}/{name}/{version}"
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    delay = REQUEST_GAP_SECS
    last_error = None
    for attempt in range(MAX_RETRIES):
        try:
            with urllib.request.urlopen(req, timeout=HTTP_TIMEOUT_SECS) as resp:
                if resp.status != 200:
                    raise SystemExit(f"{url} returned HTTP {resp.status}")
                return True
        except urllib.error.HTTPError as exc:
            if exc.code == 404:
                return False
            if exc.code == 429:
                retry_after = exc.headers.get("Retry-After")
                try:
                    delay = max(REQUEST_GAP_SECS, float(retry_after))
                except (TypeError, ValueError):
                    delay = max(delay, REQUEST_GAP_SECS * (2**attempt))
                last_error = exc
                print(f"{url} returned HTTP 429; retrying in {delay:.1f}s", file=sys.stderr)
                time.sleep(delay)
                continue
            raise SystemExit(f"{url} returned HTTP {exc.code}") from exc
        except urllib.error.URLError as exc:
            last_error = exc
            print(f"{url} failed ({exc}); retrying in {delay:.1f}s", file=sys.stderr)
            time.sleep(delay)
            delay = max(delay, REQUEST_GAP_SECS * (2**attempt))
    raise SystemExit(f"{url} failed after {MAX_RETRIES} attempts: {last_error}")


def probe(packages):
    existing, missing = [], []
    for i, pkg in enumerate(packages):
        if i:
            time.sleep(REQUEST_GAP_SECS)
        ident = f"{pkg['name']}@{pkg['version']}"
        if crate_version_exists(pkg["name"], pkg["version"]):
            existing.append(ident)
        else:
            missing.append(ident)
    return existing, missing


def command_plan(existing: list[str], missing: list[str]) -> tuple[list[list[str]], list[str]]:
    """Return cargo argv lists (without the `cargo` prefix) and warning lines.

    Libraries are published first, with `--exclude cargo-triad` and `--exclude`
    for every library version already on crates.io. `cargo-triad` is last.
    """
    existing_names = {ident.split("@", 1)[0] for ident in existing}
    missing_names = [ident.split("@", 1)[0] for ident in missing]
    overlap = existing_names & set(missing_names)
    if overlap:
        raise ValueError(f"crate listed as both existing and missing: {', '.join(sorted(overlap))}")

    libs_missing = [name for name in missing_names if name != TOOL]
    libs_existing = sorted(name for name in existing_names if name != TOOL)
    commands: list[list[str]] = []
    warnings: list[str] = []

    if TOOL in existing_names and libs_missing:
        warnings.append(
            "warning: cargo-triad was already published while some libraries were not; "
            "the missing libraries will still be uploaded"
        )

    if libs_missing:
        cmd = ["publish", "--workspace", "--locked", "--exclude", TOOL]
        for name in libs_existing:
            cmd.extend(["--exclude", name])
        commands.append(cmd)

    if TOOL in missing_names:
        commands.append(["publish", "-p", TOOL, "--locked"])

    return commands, warnings


def run_cargo(args: list[str]) -> None:
    print("+ cargo " + " ".join(args), flush=True)
    subprocess.run(["cargo", *args], check=True)


def publish(existing: list[str], missing: list[str]) -> None:
    commands, warnings = command_plan(existing, missing)
    for warning in warnings:
        print(warning, file=sys.stderr, flush=True)
    if not commands:
        print("nothing to upload", flush=True)
        return
    for cmd in commands:
        if cmd[:4] == ["publish", "--workspace", "--locked", "--exclude"]:
            excludes = [cmd[i + 1] for i in range(len(cmd)) if cmd[i] == "--exclude"]
            already = [name for name in excludes if name != TOOL]
            print(
                "publishing libraries (cargo-triad excluded"
                + (f", already on crates.io excluded: {', '.join(already)}" if already else "")
                + ")",
                flush=True,
            )
        elif cmd[:3] == ["publish", "-p", TOOL]:
            print("publishing cargo-triad last, after the libraries it pins", flush=True)
        run_cargo(cmd)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--plan", action="store_true", help="probe crates.io and print the plan")
    group.add_argument("--publish", action="store_true", help="publish only the missing crates")
    args = parser.parse_args()

    packages = publishable_packages()
    existing, missing = probe(packages)
    if existing:
        print("already on crates.io:\n  " + ", ".join(existing))
    if missing:
        print("not yet published:\n  " + ", ".join(missing))

    if not missing:
        print(
            "all publishable crate versions already exist on crates.io. "
            "Nothing to upload. A published version cannot be overwritten."
        )
        return 0

    commands, warnings = command_plan(existing, missing)
    for warning in warnings:
        print(warning, file=sys.stderr)
    print("plan:")
    if not commands:
        print("  (nothing to upload)")
    for i, cmd in enumerate(commands, start=1):
        print(f"  {i}. cargo " + " ".join(cmd))

    if args.plan:
        return 0
    publish(existing, missing)
    print("publish finished")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

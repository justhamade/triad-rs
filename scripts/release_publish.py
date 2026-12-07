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


def run_cargo(args: list[str]) -> None:
    print("+ cargo " + " ".join(args), flush=True)
    subprocess.run(["cargo", *args], check=True)


def publish(existing: list[str], missing: list[str]) -> None:
    existing_names = {name.split("@", 1)[0] for name in existing}
    missing_names = [name.split("@", 1)[0] for name in missing]
    libs_missing = [name for name in missing_names if name != TOOL]
    libs_existing = sorted(name for name in existing_names if name != TOOL)

    if libs_missing:
        cmd = ["publish", "--workspace", "--locked", "--exclude", TOOL]
        for name in libs_existing:
            cmd.extend(["--exclude", name])
        print(
            "publishing libraries (cargo-triad excluded"
            + (f", already on crates.io excluded: {', '.join(libs_existing)}" if libs_existing else "")
            + ")",
            flush=True,
        )
        run_cargo(cmd)
    else:
        print("all library crate versions already exist on crates.io; skipping them", flush=True)

    if TOOL in missing_names:
        if TOOL in existing_names:
            raise SystemExit("internal error: cargo-triad listed as both missing and existing")
        print("publishing cargo-triad last, after the libraries it pins", flush=True)
        run_cargo(["publish", "-p", TOOL, "--locked"])
    elif TOOL in existing_names:
        print("cargo-triad is already on crates.io at this version; skipping it", flush=True)
        if libs_missing:
            print(
                "warning: cargo-triad was already published while some libraries were not; "
                "the missing libraries will still be uploaded",
                file=sys.stderr,
            )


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

    print("plan:")
    libs_existing = [name.split("@", 1)[0] for name in existing if not name.startswith(f"{TOOL}@")]
    libs_missing = [name for name in missing if not name.startswith(f"{TOOL}@")]
    if libs_missing:
        flags = ["--exclude", TOOL]
        for name in libs_existing:
            flags.extend(["--exclude", name])
        print("  1. cargo publish --workspace --locked " + " ".join(flags))
    else:
        print("  1. (no libraries to publish)")
    if any(name.startswith(f"{TOOL}@") for name in missing):
        print(f"  2. cargo publish -p {TOOL} --locked")
    else:
        print("  2. (cargo-triad already published; skip)")

    if args.plan:
        return 0
    publish(existing, missing)
    print("publish finished")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

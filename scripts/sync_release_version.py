#!/usr/bin/env python3
"""Keep the files that name the current release in step with the workspace version.

release-plz bumps `Cargo.toml`, `Cargo.lock` and `CHANGELOG.md`. It does not know about the
other places that print the version: the `generator` line of each `triad.model.json`, the
documented `cargo triad` output, and the sentences (some of them packaged in cargo-triad) that
say which version `cargo triad new` pins. Run this on the release PR; scripts/check.sh runs
`--check`, so a missed run fails before anything is published (docs/publishing.md).

Only the patterns below are rewritten. History ("shipped in 0.2.0") is left alone. A pattern
that stops matching is an error, so rewording a line cannot silently drop it from the check.

Usage: scripts/sync_release_version.py [--check]
"""
from __future__ import annotations

import pathlib
import re
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
MODELS = "*/*/triad.model.json"
GENERATOR = r'"generator": "triad-rs {V}"'

# Lines `cargo triad --version` and `cargo triad new` print.
VERSION_OUTPUT = r"^cargo-triad {V}$"
NEW_OUTPUT = r"from crates\.io ={V}\)\."

SKILLS = {
    "triad-cli": [r"`cargo install cargo-triad` \(crates\.io, {V}\)"],
    "using-triad": [r"\({V} is on crates\.io\)"],
}

# Path (relative to the repository root) to the patterns in it. `{V}` marks a version.
RULES = {
    "AGENTS.md": [r"`cargo install cargo-triad` installs {V}\.", r"`={V}` from crates\.io\."],
    "README.md": [
        r"crates\.io has \*\*{V}\*\*",
        VERSION_OUTPUT,
        NEW_OUTPUT,
        r"`new` pins `={V}` from crates\.io",
    ],
    "docs/README.md": [r"crates\.io has \*\*{V}\*\*"],
    "docs/ai-agent-guide.md": [
        r"`cargo install cargo-triad` is {V}, and `new` pins `={V}`",
        r"`cargo install cargo-triad` from crates\.io installs {V};",
    ],
    "docs/cli.md": [
        r"this checkout's `cargo-triad` {V},",
        r"`cargo install cargo-triad` also installs {V}\.",
        r"^cargo install cargo-triad +# {V}$",
        NEW_OUTPUT,
        GENERATOR,
    ],
    "docs/publishing.md": [
        r"`cargo install cargo-triad` installs \*\*{V}\*\*\. That binary's `new` pins `={V}`",
        r"this repository's workspace is \*\*{V}\*\*",
        r"^`version` is `{V}`\)\.",
    ],
    "docs/quickstart.md": [r"This page is crates\.io \*\*{V}\*\*", VERSION_OUTPUT, NEW_OUTPUT],
    "docs/unreleased.md": [
        r'pins `version = "={V}"`',
        r"`cargo install cargo-triad` of {V} prints",
        r"pins crates\.io {V}, which",
        VERSION_OUTPUT,
        NEW_OUTPUT,
    ],
    "crates/cargo-triad/README.md": [r"\(crates\.io {V}\):", r"pins `={V}` from crates\.io"],
    "plugin/commands/new.md": [r"\(crates\.io {V}\)", r"The {V} tool pins `={V}`"],
    # The packaged copies must stay byte-identical to plugin/skills (a cargo-triad test).
    **{
        f"{base}/{name}/SKILL.md": patterns
        for base in ("plugin/skills", "crates/cargo-triad/templates/skills")
        for name, patterns in SKILLS.items()
    },
}


def workspace_version(root: pathlib.Path) -> str:
    with open(root / "Cargo.toml", "rb") as manifest:
        return tomllib.load(manifest)["workspace"]["package"]["version"]


def compile_pattern(pattern: str) -> re.Pattern[str]:
    return re.compile(pattern.replace("{V}", r"(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)"), re.M)


def rewrite(text: str, pattern: str, version: str) -> tuple[str, int, list[int]]:
    """Return the new text, the number of matches, and the line numbers that were stale."""
    stale: list[int] = []

    def replace(match: re.Match[str]) -> str:
        out, last = [], match.start()
        for group in range(1, match.re.groups + 1):
            if match.group(group) != version:
                stale.append(text.count("\n", 0, match.start(group)) + 1)
            out += [text[last : match.start(group)], version]
            last = match.end(group)
        out.append(text[last : match.end()])
        return "".join(out)

    new, count = compile_pattern(pattern).subn(replace, text)
    return new, count, stale


def sync(root: pathlib.Path, rules: dict[str, list[str]], version: str, write: bool):
    """Return (stale "path:line" entries, problems that rewriting cannot fix)."""
    stale: list[str] = []
    problems: list[str] = []
    for rel, patterns in rules.items():
        path = root / rel
        if not path.is_file():
            problems.append(f"{rel}: file is missing; update scripts/sync_release_version.py")
            continue
        original = text = path.read_bytes().decode()
        for pattern in patterns:
            text, count, lines = rewrite(text, pattern, version)
            if not count:
                problems.append(
                    f"{rel}: nothing matches {pattern!r}; update scripts/sync_release_version.py"
                )
            stale += [f"{rel}:{line}" for line in lines]
        if write and text != original:
            path.write_bytes(text.encode())
    return sorted(set(stale)), problems


def main(argv: list[str]) -> int:
    if argv not in ([], ["--check"]):
        print("usage: scripts/sync_release_version.py [--check]", file=sys.stderr)
        return 2
    check = bool(argv)
    models = sorted(str(p.relative_to(ROOT)) for p in ROOT.glob(MODELS))
    if not models:
        print(f"no files match {MODELS}", file=sys.stderr)
        return 1
    version = workspace_version(ROOT)
    rules = {**RULES, **{model: [GENERATOR] for model in models}}
    stale, problems = sync(ROOT, rules, version, write=not check)
    for problem in problems:
        print(problem, file=sys.stderr)
    if check and stale:
        for entry in stale:
            print(f"{entry}: does not say {version}", file=sys.stderr)
        print("fix: python3 scripts/sync_release_version.py", file=sys.stderr)
    if problems or (check and stale):
        return 1
    verb = "name" if check or not stale else "now name"
    print(f"release version: {len(rules)} files {verb} {version}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

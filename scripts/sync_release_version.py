#!/usr/bin/env python3
"""Keep the files that name the current release in step with the workspace version.

release-plz bumps `Cargo.toml`, `Cargo.lock` and `CHANGELOG.md`. It does not know about the
other places that print the version: the `generator` line of each `triad.model.json`, the
documented `cargo triad` output, and the sentences (some of them packaged in cargo-triad) that
say which version `cargo triad new` pins. Run this on the release PR; scripts/check.sh runs
`--check`, so a missed run fails before anything is published (docs/publishing.md).

Only the patterns below are rewritten. History ("shipped in 0.2.0") is left alone. A pattern
that stops matching is an error, so rewording a line cannot silently drop it from the check.

Without `--check`, stdout lists only the files that were rewritten, one per line, so the commit
can be limited to them (`git commit --pathspec-from-file`).

Usage: scripts/sync_release_version.py [--check]
"""
from __future__ import annotations

import pathlib
import re
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
# examples/<app>/triad.model.json, and demo/pawtrace/pawtrace/triad.model.json one level deeper.
MODELS = ("*/*/triad.model.json", "*/*/*/triad.model.json")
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
        r"`cargo triad new` on crates\.io {V} can use",
        r"^\| \| This repository \| crates\.io {V} \|$",
        r"\[unreleased \(after {V}\)\]",
    ],
    "SECURITY.md": [r"^\| {V} \| The published release on crates\.io\."],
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
        r"\*\*{V}\*\* is the current published release",
    ],
    "docs/quickstart.md": [r"This page is crates\.io \*\*{V}\*\*", VERSION_OUTPUT, NEW_OUTPUT],
    "docs/faq.md": [
        r"^{V} is on crates\.io and the API",
        r"Install {V} \(`cargo install cargo-triad`\)",
        r"that release pins `={V}`",
        r"with a {V} tool\.",
        r"`cargo triad add` is in crates\.io {V}\.",
        r"Pin {V}, or install from git",
    ],
    "docs/skills.md": [r"That is {V} and includes"],
    "docs/status.md": [
        r"^triad-rs \*\*{V}\*\* is published",
        r"^Last checked against the code: \d{4}-\d\d-\d\d\. {V} is on crates\.io\.",
        r"`cargo install cargo-triad` \({V} is on crates\.io\)",
        r"^- \*\*{V} is on crates\.io\.\*\*",
        r"^\| `cargo install cargo-triad` \({V}\) \|",
        r"pins `={V}`\. That is the current crates\.io release; a checkout newer than {V} ",
    ],
    "docs/tutorial.md": [
        r"The published {V} `cargo triad new` pins `={V}`",
        r'^# +triad-runtime = .*version = "={V}"',
        r'^# +triad-http = .*version = "={V}"',
        r'^# +triad-store-postgres = .*version = "={V}"',
        r"\(crates\.io {V}, or a binary built",
    ],
    "docs/upgrading.md": [r"pins new projects at `={V}`"],
    "docs/web.md": [r"Use {V}, or `--git`"],
    "docs/unreleased.md": [
        r"^# Unreleased \(after {V}\)$",
        r"^{V} is on crates\.io\. The \[quickstart\]",
        r"^Upgrade to {V} instead\.",
        r'pins `version = "={V}"`',
        r"`cargo install cargo-triad` of {V} prints",
        r"pins crates\.io {V}, which",
        VERSION_OUTPUT,
        NEW_OUTPUT,
    ],
    "crates/cargo-triad/README.md": [r"\(crates\.io {V}\):", r"pins `={V}` from crates\.io"],
    # Packaged with each library: crates.io shows these.
    **{
        f"crates/{name}/README.md": [r"Part of triad-rs\. {V} is on crates\.io"]
        for name in (
            "triad-cli",
            "triad-core",
            "triad-http",
            "triad-runtime",
            "triad-store-postgres",
        )
    },
    "crates/triad-web/README.md": [r"^{V} is on crates\.io\."],
    "plugin/README.md": [r"`cargo install cargo-triad` \({V}\)"],
    "plugin/commands/aggregate.md": [
        r"`cargo triad --version` prints {V} and the project is pinned to {V} "
    ],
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
    """Each `{V}` becomes a group named `v0`, `v1`, ...; only those groups are rewritten."""
    head, *tails = pattern.split("{V}")
    for number, tail in enumerate(tails):
        head += rf"(?P<v{number}>\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)" + tail
    return re.compile(head, re.M)


def rewrite(text: str, pattern: str, version: str) -> tuple[str, int, list[int]]:
    """Return the new text, the number of matches, and the line numbers that were stale."""
    stale: list[int] = []

    def replace(match: re.Match[str]) -> str:
        out, last = [], match.start()
        for number in range(pattern.count("{V}")):
            group = f"v{number}"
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
    models = sorted(
        str(p.relative_to(ROOT)) for pattern in MODELS for p in ROOT.glob(pattern)
    )
    if not models:
        print(f"no files match {' or '.join(MODELS)}", file=sys.stderr)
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
    if check:
        print(f"release version: {len(rules)} files name {version}")
        return 0
    rewritten = sorted({entry.rsplit(":", 1)[0] for entry in stale})
    for rel in rewritten:
        print(rel)
    print(f"release version: rewrote {len(rewritten)} files to {version}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

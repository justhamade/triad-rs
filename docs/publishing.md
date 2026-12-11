# Publishing to crates.io

> **0.1.0 and 0.2.0 are on crates.io.** 0.1.0 was built from commit `316463f`. 0.2.0 is
> `30bc55d` (tag `v0.2.0`). crates.io [Trusted Publishing](https://crates.io/docs/trusted-publishing)
> is configured for all eight crates. Later releases publish from GitHub Actions after a `v*` tag
> and approval of the `release` environment ([Cutting a release](#cutting-a-release)). Agents never
> run a command marked **(uploads)**. Revoke the API token used for the 0.2.0 publish after the
> first successful Actions publish.

`cargo install cargo-triad` installs **0.2.4**. That binary's `new` pins `=0.2.4` by default, and
`--version 0.1.0` writes the 0.1.0 crates.io lines. **Never run `cargo add triad-core` or
`triad-cli`:** those names on crates.io belong to an unrelated project (see
[Names](#crate-names)). A checkout of this repository may be newer than the latest crates.io
release; that code is not published until a release is cut.

## Blockers that need a decision first

| # | Blocker | Details |
|---|---|---|
| 1 | ~~Two crate names are taken~~ **Resolved** | See [Crate names](#crate-names). |
| 2 | ~~No LICENSE files~~ **Resolved** | The repository is MIT, matching TriadJS (`LICENSE` in that project is MIT, copyright "Triad contributors"). triad-rs uses a single [LICENSE](../LICENSE) (MIT, Copyright (c) 2026 Justin Hamade) rather than the Rust-community dual MIT OR Apache-2.0, so the siblings stay aligned. Every manifest has `license.workspace = true` (`license = "MIT"`). Cargo does not auto-include a workspace-root LICENSE in member packages, so each publishable crate also has a copy of that file as `crates/<name>/LICENSE`. `cargo package --list` includes it. The manifests use only the SPDX `license` field (not `license-file`), because Cargo warns when both are set for a standard SPDX expression. |
| 3 | ~~First publish needs an API token~~ **Resolved** | All eight crates exist on crates.io, so Trusted Publishing can be used for later versions. A brand-new crate still needs a first manual publish with an API token, because Trusted Publishing only works for crates that already exist. |
| 4 | ~~Version number~~ **Resolved for 0.1.0 and 0.2.0** | **0.2.4** is the current published release, and this repository's workspace is **0.2.4**. Under SemVer, 0.x still signals that the API may change without a 1.0 stability promise. See [upgrading.md](upgrading.md). |
| 5 | MSRV of `bank-server` | Not published (`publish = false`), but the AWS SDK needs Rust 1.91.1. All publishable crates build on Rust 1.85. |

## Crate names

Checked against crates.io on 2026-12-03 (`GET https://crates.io/api/v1/crates/<name>` with a
documented User-Agent; 404 means the name is free). `triad-core` 0.3.2 and `triad-cli` 0.3.2
are taken by an unrelated "claim verification" project, so this repository cannot publish
under those names. `triad-runtime`, `triad-http`, `triad-store-postgres`, `triad-rs` and
`cargo-triad` were free, but a mixed set (`triad-rs-core` next to `triad-runtime`) would be
easy to confuse with the unrelated crates. The whole library family therefore uses the
`triad-rs-*` prefix, which matches the repository name, was free, and does not squat on
short names.

| Directory | crates.io package | Rust `use` path | Why |
|---|---|---|---|
| `crates/triad-core` | `triad-rs-core` | `triad_core` | `triad-core` is taken |
| `crates/triad-cli` | `triad-rs-cli` | `triad_cli` | `triad-cli` is taken |
| `crates/triad-runtime` | `triad-rs-runtime` | `triad_runtime` | same family prefix |
| `crates/triad-http` | `triad-rs-http` | `triad_http` | same family prefix |
| `crates/triad-store-postgres` | `triad-rs-store-postgres` | `triad_store_postgres` | same family prefix |
| `crates/triad-macros` | `triad-rs-macros` | `triad_macros` | same family prefix (new in 0.2.0) |
| `crates/triad-web` | `triad-rs-web` | `triad_web` | same family prefix (new in 0.2.0) |
| `crates/cargo-triad` | `cargo-triad` | (binary `cargo-triad`) | was free; Cargo runs `cargo-<name>` as `cargo <name>`, so the subcommand stays `cargo triad` |

Each library crate sets `[lib] name = "triad_*"` so `use triad_core::…` does not change.
Generated projects depend on them as
`triad-core = { package = "triad-rs-core", version = "=0.1.0" }`.
`cargo triad new --version 0.1.0` writes that pin (`--version ^0.1` is kept as a requirement).
`--git` is still available for a checkout. Re-check the names immediately before the next
publish: a free name can be taken at any time.

## What is publishable

| Crate | Role | Depends on (within this repo) |
|---|---|---|
| `triad-rs-core` | pure core | none |
| `triad-rs-cli` | per-app CLI library | `triad-rs-core` |
| `triad-rs-runtime` | async runtime and `Store` port | `triad-rs-core` |
| `triad-rs-http` | axum routes | `triad-rs-core`, `triad-rs-runtime` |
| `triad-rs-store-postgres` | Postgres `Store` | `triad-rs-runtime` |
| `triad-rs-macros` | `#[derive(Variants, DomainError)]` (new in 0.2.0) | none |
| `triad-rs-web` | server-rendered UI adapter (new in 0.2.0) | `triad-rs-core`, `triad-rs-runtime`, `triad-rs-http` |
| `cargo-triad` | `cargo triad` subcommand | none (its generated projects depend on `triad-rs-core` and `triad-rs-cli`) |

The examples (`bank`, `ledger`, `tasks`, their `*-triad` and `*-server` crates) are `publish = false`.
Each publishable crate has `description`, `license`, `repository`, `readme`, `keywords`,
`categories`, `rust-version` and `version` fields on its path dependencies (the workspace
`version` is `0.2.4`).

## Order

A crate can only be published after the crates it depends on are on the registry (and indexed):

1. `triad-rs-macros`
2. `triad-rs-core` (its `derive` feature uses `triad-rs-macros`)
3. `triad-rs-cli`, `triad-rs-runtime` (either order)
4. `triad-rs-http`, `triad-rs-store-postgres` (either order)
5. `triad-rs-web`
6. `cargo-triad` (independent; publish last so `cargo triad new --version` matches crates that are already on the registry)

```sh
# Dry runs: safe, upload nothing.
cargo publish --workspace --dry-run          # orders the crates itself
cargo publish -p triad-rs-core --dry-run     # or one at a time

# (uploads) The real thing, one crate at a time, waiting for the index between crates:
cargo login                                  # paste an API token; never commit it
cargo publish -p triad-rs-macros
cargo publish -p triad-rs-core
cargo publish -p triad-rs-cli
cargo publish -p triad-rs-runtime
cargo publish -p triad-rs-http
cargo publish -p triad-rs-store-postgres
cargo publish -p triad-rs-web
cargo publish -p cargo-triad
# or, in one go (cargo orders and waits): cargo publish --workspace
```

`cargo publish` also needs a clean git tree (or `--allow-dirty`), and a published version can
never be changed or deleted. It can only be yanked (`cargo yank --version 0.1.0 triad-rs-core`).

## The 0.2.0 release

Done. Approved by Justin on 2026-12-04 and published by hand with an API token on 2026-12-07
from `main` at `30bc55d`. Tags `v0.1.0` (`316463f`) and `v0.2.0` (`30bc55d`) are on the
repository. All eight crates are on crates.io at 0.2.0.

The first version of a crate has to be published with a token, because Trusted Publishing
only works for crates that already exist. 0.1.0 did that for six crates; 0.2.0 did it for
`triad-rs-macros` and `triad-rs-web` as well. Trusted Publishing is now configured and is
the path for later releases.

## Cutting a release

Trusted Publishing is on for all eight crates: owner `justhamade`, repository `triad-rs`,
workflow `release.yml`, environment `release`. The GitHub `release` environment requires
Justin as a reviewer and is limited to `v*` tags. Agents never merge the release PR, tag,
push tags, or run a command marked **(uploads)** unless asked.

[release-plz](https://release-plz.dev) prepares the version bump and changelog, and it
tags `vX.Y.Z` after that PR merges. It does **not** publish to crates.io. Publishing stays
in `.github/workflows/release.yml` so the OIDC token is issued for the workflow file and
environment registered on crates.io, and so `scripts/release_publish.py` can skip versions
already on the registry, publish remaining libraries first, and publish `cargo-triad` last.
A tag created with `GITHUB_TOKEN` does not start other workflows, so the same workflow
dispatches itself on the new tag (`workflow_dispatch` is an official exception; there is
no PAT).

1. Merge ordinary work into `main` with Conventional Commits. Do not bump crate versions
   or write the release changelog by hand, and do not publish from a feature branch.
2. On each push to `main`, the `release-plz PR` job opens or updates a release PR
   (`chore: release vX.Y.Z`). All eight publishable crates stay on one shared
   `[workspace.package]` version (`version_group = "triad-rs"` in `release-plz.toml`);
   the tag check fails if they diverge. release-plz proposes `X.Y.Z` from the changes since
   the last release; check that number when you review the PR.
3. GitHub Actions can open that PR only if the repository allows it: Settings → Actions →
   General → Workflow permissions → check **Allow GitHub Actions to create and approve
   pull requests** → Save. The default token remains read-only unless a job asks for write.
   Do not change this setting from a script; the owner does it in the UI. That checkbox
   lets `GITHUB_TOKEN` open the PR. It does **not** approve the `pull_request` workflow
   runs that token starts: GitHub leaves those (`opened`, `synchronize`, `reopened`)
   pending until someone with write access approves them. A release PR therefore sits
   with required checks pending until that approval. Keep a human
   review of the release PR itself; the `release` environment reviewer is still the
   crates.io gate.
4. Review the release PR (versions, `CHANGELOG.md`, lockfile if it changed). release-plz
   may omit commits that only touched `.github/`, `docs/`, or `scripts/`; add those
   notes on the PR if they matter. Then
   [regenerate the version artifacts](#after-a-version-bump) on that PR's branch; its
   `check` job fails until you do. Merge it when you want to cut that release.
5. The merge push to `main` runs `release-plz tag`, which creates the annotated tag
   `vX.Y.Z` and a GitHub Release, then `scripts/release_dispatch.py` dispatches this
   same `release.yml` workflow on that tag. The script only accepts a `vX.Y.Z` ref that
   peels to the commit that triggered the job.
6. On the tag, the workflow checks that the tagged commit is on `origin/main`, that the
   tag equals the single version of every publishable crate (from `cargo metadata`, not a
   hard-coded package name), runs `scripts/check.sh`, and runs
   `cargo publish --workspace --dry-run --locked`.
7. The `publish` job then waits for Justin to approve the `release` environment deployment.
8. After approval, the job exchanges a GitHub OIDC identity for a short-lived crates.io
   token (`rust-lang/crates-io-auth-action`) and runs `scripts/release_publish.py --publish`.
   That script skips crate versions already on crates.io, publishes the remaining libraries
   with `cargo publish --workspace --locked --exclude cargo-triad` (and `--exclude` for
   already-published libraries), then publishes `cargo-triad` last. The action revokes the
   token when the job ends. The token lasts at most 30 minutes (current docs:
   <https://crates.io/docs/trusted-publishing>).
9. The `sbom` job then writes one CycloneDX SBOM per published crate (`cargo cyclonedx`,
   `<package>.cdx.json`) and attaches the eight files to the tag's GitHub Release. It
   creates that Release when a hand-pushed tag has none.
10. Beside the dry run, `semver-report` runs `cargo semver-checks --workspace` against the
    newest versions on crates.io and writes the result to the run summary. It never blocks
    the release: while 0.x, breaking changes are allowed and go in [upgrading.md](upgrading.md),
    and `release-plz.toml` keeps `semver_check = false`. Read it before you approve the
    `release` environment.

To tag by hand instead (for example if release-plz did not run): from a commit already on
`main`, `git tag -a vX.Y.Z -m "triad-rs X.Y.Z" && git push origin vX.Y.Z`. A human tag
push starts the same verify, dry-run, and publish jobs. Do not add a PAT secret to this
repository for releases.

If `gh workflow run` fails after the tag exists, the tag job is red and release-plz will
not create the tag again. Re-run the `release-plz tag` job: when `vX.Y.Z` points at that
commit, `scripts/release_dispatch.py` dispatches again, unless a `release.yml` run on the
tag is already in progress or has succeeded, or all eight crates are already on crates.io
at that version. It does not go green after skipping a needed dispatch. Manual recovery
is `gh workflow run release.yml --ref vX.Y.Z`.

**Revoke the API token used for the 0.2.0 publish.** This job published 0.2.1 on
2026-12-07, so the manual-retry fallback is no longer needed. Revoke it at crates.io →
Account Settings → API Tokens.

### After a version bump

release-plz changes `Cargo.toml`, `Cargo.lock` and `CHANGELOG.md` only. Other files also
name the version: the `generator` line in each `triad.model.json`, the documented
`cargo triad` output, and the lines (some packaged inside `cargo-triad`) that say what
`cargo triad new` pins. `scripts/check.sh` fails while any of them is stale, both on the
release PR and in the tag's `verify` job.

On the release PR's branch, as the last step before merging:

```sh
gh pr checkout <release PR number>
synced="$(mktemp)"
python3 scripts/sync_release_version.py > "$synced"   # lists the files it rewrote
scripts/check.sh
scripts/check-docs.sh
test -s "$synced" && git commit --pathspec-from-file="$synced" -m "chore: sync version artifacts"
git push
```

- The commit takes only the files the script rewrote. Keep the `test -s`: with an empty list,
  `git commit` would commit whatever is already staged. The list covers one run, so if you run
  the script again before committing, append with `>>`.

- If `main` moves after that commit, release-plz replaces the release PR (it does not keep
  other people's commits), so run the steps again on the new one.
- The script rewrites only the lines listed in `RULES` in
  [`sync_release_version.py`](../scripts/sync_release_version.py); "shipped in X" history is
  left alone. When you add a line that names the current release, add its pattern there.
- If `check-docs.sh` still reports changed console output, the output itself changed:
  `python3 scripts/check_docs.py --update-cli` rewrites those blocks. Review that diff and
  commit those files by name: `git commit -m "docs: update CLI output" -- <files>`.

### Re-running a publish

`cargo publish --workspace` is not idempotent: if any selected crate version already exists
on crates.io, the command exits before later crates are uploaded. It can also upload
`cargo-triad` in the first batch, because that crate has no path dependencies, even though
`new` pins the libraries and should be published last.

`scripts/release_publish.py` is the job's publisher. It probes crates.io at most once per
second (the [crates.io rate limit](https://crates.io/data-access)), with a socket timeout,
and then:

- If every publishable crate already has that version, the job exits 0 and uploads nothing.
  A published version cannot be overwritten (it can only be yanked).
- If only some crates have that version, the job publishes the missing libraries first
  (`cargo publish --workspace --locked --exclude cargo-triad`, plus `--exclude` for each
  already-published library) and publishes `cargo-triad` last, only if it is still missing.
  Re-running the job after a partial publish (for example an index wait timeout) finishes
  the rest.

A tag whose commit is not on `origin/main` fails in `verify` and in `publish` before any
upload.

## Owner decision checklist for 0.2.0 (#5)

- [x] Review the round-2 developer evaluation and the branch's Postgres, projections/processes,
  idempotency/timers, migration compatibility and breaking-change evidence. Done: #98 and #100
  are merged (release commit `30bc55d`).
- [x] Approve the exact PR/release commit and merge; confirm 0.2.0, release notes and
  migration guide, then authorize tags and manual uploads. Done: tags `v0.1.0` and `v0.2.0`,
  all eight crates published at 0.2.0.
- [x] Recheck ownership of all eight crate names and the dry run; publish the two new crates
  in dependency order. Done.
- [x] Configure all eight Trusted Publishers (owner `justhamade`, repository `triad-rs`,
  workflow `release.yml`, environment `release`) and the protected `release` environment
  (required reviewer: justhamade; `v*` tags).
- [x] Merge the PR that enables the `publish` job in `.github/workflows/release.yml`
  (#101, #102). Confirm the replacement path on the next `v*` tag (the first
  release-plz release, expected `0.2.1`).
- [ ] Revoke the API token used for the 0.2.0 publish. The first Actions publish (0.2.1,
  2026-12-07) succeeded, so it can go now.
- [ ] Decide whether to retain the round-1 billing app as a permanent repository, with a
  name and visibility (optional; not a release blocker).

## Do you need CI/CD to ship a crate?

No. `cargo publish` from a laptop is a complete release process: you log in with a token, run the
command, done. Small projects often do exactly that. CI is still recommended once more than one
person can release, because it:

- runs `scripts/check.sh` and the dry run on the exact tagged commit, so you never ship from a dirty or
  stale working tree;
- keeps long-lived publish tokens off laptops. crates.io **Trusted Publishing** exchanges a GitHub
  OIDC identity for a token that expires after 30 minutes, so there is no secret to store or
  rotate (current docs: <https://crates.io/docs/trusted-publishing>; it needs the crate to exist
  already, the repository on GitHub or GitLab, and you as an owner);
- puts a human gate in front of the upload (a GitHub environment with required reviewers).

[`.github/workflows/release.yml`](../.github/workflows/release.yml) does this, together with
[`release-plz.toml`](../release-plz.toml). release-plz opens the version-and-changelog PR
and tags `vX.Y.Z`. The tag run checks that the commit is on `main` and that the tag equals
the version of every publishable crate, runs `scripts/check.sh` (fmt, clippy, tests,
denylist) and `cargo publish --workspace --dry-run --locked`, then waits for approval of
the `release` environment and publishes with Trusted Publishing
(`scripts/release_publish.py`). The flow is in [Cutting a release](#cutting-a-release).

Other tools that exist on crates.io, not set up here:

| Tool | What it does |
|---|---|
| [cargo-release](https://github.com/crate-ci/cargo-release) | Local command: bumps versions, tags, publishes, pushes. Good for a one-off manual release if release-plz is not used |
| [cargo-dist](https://github.com/axodotdev/cargo-dist) | Builds prebuilt binaries for several platforms and attaches them to a GitHub Release, with installer scripts. The right tool for shipping `cargo-triad` without a Rust toolchain |
| [cargo-binstall](https://github.com/cargo-bins/cargo-binstall) | Lets users run `cargo binstall cargo-triad` and download a prebuilt binary instead of compiling. It reads `[package.metadata.binstall]` from `Cargo.toml` (or guesses the GitHub Releases layout), so it pairs with cargo-dist. **Planned**; not configured |

For a framework whose users are Rust developers, `cargo install cargo-triad` (compile once) is
fine. Prebuilt binaries become worthwhile when people who do not have Rust installed need the tool.


## Release notes

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/)
(see [CONTRIBUTING.md](../CONTRIBUTING.md#commit-messages)). CI lints them on
every push to `main` (`.github/workflows/commitlint.yml`,
`commitlint.config.mjs`).

[release-plz](https://release-plz.dev) uses [git-cliff](https://git-cliff.org) with
`cliff.toml` to write `CHANGELOG.md` on the release PR, then creates the GitHub
Release when it tags `vX.Y.Z`. To preview locally: `git-cliff --unreleased -o CHANGELOG.md`
(git-cliff 2.10 is enough). Regenerating that file by hand is optional; do not tag or
publish from it.

## Verified

Run on 2026-12-06 on the `release/0.2.0` branch: `cargo publish --workspace --dry-run --locked` exits 0 for all eight crates, and `cargo semver-checks --baseline-version 0.1.0 --release-type patch` was run for the five crates that have a 0.1.0 baseline (`--release-type patch` forces the checks; a 0.1 to 0.2 bump skips them all). Its two crates with breaks are listed in [upgrading.md](upgrading.md). It also found that `triad-rs-runtime` and `triad-rs-http` could not be packaged on their own; both are fixed. Rerun `cargo check -p <crate> --locked` for each crate alone before publishing, since a workspace build hides missing features.

Run on 2026-12-03 with cargo 1.100.1:

- `cargo publish --workspace --dry-run --locked --allow-dirty` exits 0 and packages and verifies
  (builds from the packaged sources) all six crates, with no manifest warnings. Output ends each
  crate with `warning: aborting upload due to dry run`.
- `cargo package -p cargo-triad --list` includes the templates and the bundled skills.
- Dry runs do not check crate name ownership. Re-check the [Crate names](#crate-names)
  table immediately before publishing a new crate.
- **Verified since:** all eight crates are on crates.io at 0.2.0 (manual publish). Trusted
  Publishing is configured for those crates, and the GitHub `release` environment exists.
- **Not verified yet:** a real publish from the `release.yml` `publish` job. Do that on the
  next `v*` tag, then revoke the 0.2.0 API token.

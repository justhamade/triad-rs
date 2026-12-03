---
name: triad-cli
description: Use when running or interpreting the per-app triad-rs CLI (`cargo run -q -p <app>-triad -- describe|check|query|help`), its flags (--json, --strict, --all-results, --aggregate, --no-schemas, --no-locations), exit codes, or the JSON it prints; also for scripts/check.sh and scripts/check-docs.sh.
---

# The `<app>-triad` CLI

Each app has its own tiny binary crate (`bank-triad`, `ledger-triad`, `tasks-triad`), whose `main` calls `triad_cli::run(app(), args)`. Run it with cargo. There is **no** global `triad` or `cargo triad` command.

```sh
cargo run -q -p bank-triad -- help
```

| Command | Output | Exit |
|---|---|---|
| `describe [--json] [--aggregate NAME] [--no-schemas] [--no-locations]` | Summary, or the catalog JSON | 0, or 2 on an unknown aggregate |
| `check [--json] [--strict] [--all-results]` | `N scenarios, M failed, PASS|FAIL`, or the JSON report | 0 pass, 1 fail |
| `query list_aggregates` | `[{name, doc, persistence, commands, events}]` | 0 |
| `query uncovered_commands` | `["Agg.Cmd", …]`, or `[]` | 0 |
| `query scenarios_for AGG.COMMAND` | The scenarios as JSON (`given`, `steps[].when/ctx/then`) | 0, or 2 on an unknown name (case-sensitive) |

Exit code 2 means a usage error. Parsing is strict: unknown flags and stray arguments are errors, and the message lists valid names.

## Tips for agents

- Start with `describe --json --no-schemas` (bank: about 14 KB). Add schemas only for the one aggregate you are editing: `describe --json --aggregate X`.
- `check --json` lists only **failing** scenarios. `--all-results` (which requires `--json`) lists all of them.
- Violation kinds are a closed snake_case set. The table is in `docs/cli.md`. Handle each kind by name.
- `--no-locations` gives the committed `triad.model.json` form. **Do not** write that file by hand; use `TRIAD_UPDATE=1 cargo test -p <app> --test snapshot`.

## Repo scripts

| Script | Does | Needs |
|---|---|---|
| `scripts/check.sh` | fmt check, clippy `-D warnings`, `cargo test --workspace`, and the dependency denylist for domain crates. Prints `ALL CHECKS PASSED` | Rust |
| `scripts/check-docs.sh` | Markdown links and anchors; re-runs every `$ ` block in `docs/cli.md` and compares the output; skill frontmatter; `bash -n`/shellcheck; compose config; hadolint; terraform validate. Prints `DOCS CHECKS PASSED` | Python 3; other tools are optional (`SKIPPED`) |

Always check the **exit code** (`scripts/check.sh; echo $?`). Do not rely only on grepping the output.

## Planned (do not call)

`triad test`, `triad dev`, `triad diff`, `triad schema`, the `affected`/`path`/`explain_error` queries, and MCP. Today each of these fails with `unknown command` (exit 2).

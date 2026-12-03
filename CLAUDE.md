# CLAUDE.md

Read [AGENTS.md](AGENTS.md) first. Its rules and commands apply to Claude Code unchanged.

- **Done** means `scripts/check.sh` exits 0 and prints `ALL CHECKS PASSED`. For changes to docs or examples, `scripts/check-docs.sh` must also exit 0.
- **Ask the model, don't grep it:** `cargo run -q -p bank-triad -- describe --json --no-schemas`, `query uncovered_commands`, `query scenarios_for Agg.Cmd`, `check --json --strict`. Swap `bank` for `ledger` or `tasks`.
- **Skills:** when the triad-rs plugin is installed, the `using-triad` skill loads automatically, and `/triad-rs:new|aggregate|scenario|check|deploy` are available. Without the plugin, read `plugin/skills/*/SKILL.md` directly; they are plain Markdown.
- **Only real features.** Check [docs/status.md](docs/status.md) before you use anything. `#[derive(Model)]`, `triad dev`, MCP, property tests, simulation, OpenAPI and authentication are planned, not built.
- **Never** run anything against real AWS, push images, or apply Terraform unless the user asked for exactly that.

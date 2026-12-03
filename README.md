# triad-rs

**Write your domain model once, as ordinary Rust. It becomes the spec, the test suite, the docs and the AI's context.**

> **Status: pre-release prototype.** There are no published crates and no stable API, and authentication is not built. [docs/status.md](docs/status.md) lists exactly what **works today**, what is **written, not yet run**, and what is **planned**. Every page in this repository uses those labels.

```rust
impl Aggregate for Task {
    fn decide(&self, command: &TaskCommand, ctx: &Ctx) -> Result<Vec<TaskEvent>, TaskError> { /* pure */ }
    fn evolve(&mut self, event: &TaskEvent) { /* total */ }
    fn declaration() -> Declaration { /* commands, what they emit, which errors, HTTP status + hint */ }
}

impl Spec for Task {
    fn scenarios() -> Vec<Scenario<Self>> {
        vec![Self::scenario("Completing twice is rejected")
            .given([created("Buy milk"), TaskEvent::Completed { at_ms: 1 }])
            .when(TaskCommand::Complete)
            .then_error("task.already_done")]
    }
}
```

From that one model you get:

| Output | How | Status |
|---|---|---|
| **Tests**: every scenario runs | `triad_core::assert_passes(&app())` | works today |
| **A coverage gate**: no command, error or event without a scenario, with stubs to paste | `cargo run -q -p tasks-triad -- check --strict` | works today |
| **A catalog** for humans and agents (JSON, schemas, sliced queries) | `describe --json`, `query …` | works today |
| **An HTTP service** with problem+json errors that use your declared statuses and hints | `triad-http` + `triad-runtime` | works today |
| **Persistence**: in-memory or Postgres, event-sourced or state-stored, with an outbox | `triad-store-postgres` | works today |
| Local AWS (Ministack) | `examples/local-ministack` | works today (smoke verified manually) |
| Docker image, AWS Terraform | `examples/docker`, `examples/aws-deploy` | **written, not yet run** (validated only) |
| `#[derive(Model)]`, property tests, simulation, OpenAPI, `triad dev`, MCP | — | planned |

## Start here

1. **[Quickstart](docs/quickstart.md)** (10 min): run the gate, query the model, call a live service. Needs only Rust.
2. **[Tutorial](docs/tutorial.md)** (45 min): build `Task` from an empty crate to HTTP + Postgres. Every step was run, and the result is committed in `examples/tasks*`.
3. **[Concepts](docs/concepts.md)**: aggregates, declarations, scenarios, the gate, the catalog, the runtime.

```sh
git clone https://github.com/justhamade/triad-rs && cd triad-rs
scripts/check.sh                                  # fmt, clippy -D warnings, tests, denylist → ALL CHECKS PASSED
cargo run -q -p bank-triad -- check --strict      # 12 scenarios, 0 failed, PASS
cargo run -p bank-server                          # then: curl -X POST localhost:8080/accounts/a1/commands \
                                                  #   -d '{"Open":{"owner":"ada","overdraft_limit_cents":0}}'
```

Requirements:

- Rust stable (edition 2024). MSRV is 1.85 for the core; `bank-server` needs 1.88 because of the AWS SDK.
- Git access to this private repository.

## Run it anywhere

| Where | Guide | Verified |
|---|---|---|
| Laptop, in memory | [examples/bank-server](examples/bank-server/README.md) | yes |
| Laptop + Postgres | [docs/infra.md](docs/infra.md#postgresql) | yes, manually (PostgreSQL 17); CI job added, not yet run on GitHub |
| Laptop + Ministack (S3, SQS) | [examples/local-ministack](examples/local-ministack/README.md) | yes, manually (smoke test); CI job added, not yet run on GitHub |
| Docker Compose (app + Postgres + Ministack) | [examples/docker](examples/docker/README.md) | **written, not yet run** (config and hadolint only) |
| AWS (ECS Fargate, private RDS, ALB, SQS, S3) | [examples/aws-deploy](examples/aws-deploy/README.md) | **written, not yet run** (`terraform validate` and trivy only; never applied) |

## Working with AI agents

triad-rs is designed so that a coding agent can ask the model questions instead of grepping the code. The gate tells the agent exactly what is missing.

- [`AGENTS.md`](AGENTS.md) and [`CLAUDE.md`](CLAUDE.md) are read automatically.
- [docs/ai-agent-guide.md](docs/ai-agent-guide.md) is the full guide.
- [docs/skills.md](docs/skills.md) describes the **Claude Code plugin**: 6 skills and 5 slash commands. Install it with `/plugin marketplace add justhamade/triad-rs`.

## Repository map

| Path | What |
|---|---|
| `crates/triad-core` | The pure core: `Aggregate`, `Spec`, `App`, `Catalog`, `check` |
| `crates/triad-cli` | Per-app CLI (`describe`, `check`, `query`) |
| `crates/triad-runtime`, `triad-store-postgres`, `triad-http` | Adapters: async runtime, stores, axum routes |
| `examples/` | `bank`, `ledger`, `tasks` (domains); `*-triad` (CLIs); `bank-server`, `tasks-server`; `local-ministack`, `docker`, `aws-deploy` |
| `plugin/`, `.claude-plugin/` | Claude Code plugin and marketplace |
| `docs/` | Guides ([index](docs/README.md)), [DESIGN.md](docs/DESIGN.md), [REVIEW-LOG.md](docs/REVIEW-LOG.md) |
| `scripts/check.sh`, `scripts/check-docs.sh` | The CI gates |

## Relationship to TriadJS

triad-rs is a sibling of [TriadJS](https://github.com/justhamade/triadjs), not a port. They share the "one model, many outputs" idea and aim to share a catalog format. See [DESIGN.md §6](docs/DESIGN.md).

## License

MIT OR Apache-2.0, as declared in `Cargo.toml`. The license files have not been added yet.

---
name: using-triad
description: Use whenever the user mentions triad-rs, triad-core, `decide`/`evolve` aggregates with `Spec` scenarios, `app()` registries, `*-triad` binaries (`describe`, `check`, `query`), `triad.model.json`, or asks to build a Rust backend where the domain model is the spec, the tests and the AI context. Entry point; points to the focused sub-skills.
user_invocable: true
---

# triad-rs

triad-rs is a pre-release Rust framework. You write a domain model once:

- an **aggregate** with pure `decide`/`evolve`;
- a **declaration** of its commands, events and errors;
- **scenarios** (given/when/then).

triad-rs turns that model into a test suite, a coverage gate and a JSON catalog for agents. Adapter crates turn it into an HTTP service with Postgres persistence and an outbox.

```text
domain crate (pure, sync)            adapters (async)                    tooling
Aggregate + Spec + app()  ──▶  Runtime + Store + triad-http  ──▶  bank-server / tasks-server
        │                                                          `<app>-triad` CLI: describe/check/query
        └── check (scenarios + gate) ──▶ cargo test, scripts/check.sh
```

## Which sub-skill

| Task | Skill |
|---|---|
| Write or change an aggregate (state, commands, events, errors, declaration, invariants) | `triad-aggregate` |
| Write scenarios, fix gate failures, reach strict coverage | `triad-scenarios` |
| Use `describe` / `check` / `query`, exit codes, JSON | `triad-cli` |
| HTTP, runtime, Postgres, outbox, Ministack, Docker, Terraform/AWS | `triad-infra` |
| Which tests exist; property tests and simulation (planned) | `triad-testing-sim` |

## Golden rules

1. **Orient before you edit.** Read `app()` in `examples/<app>/src/lib.rs`, then run `cargo run -q -p <app>-triad -- describe --json --no-schemas` and `query uncovered_commands`.
2. **Domain crates are pure and synchronous.** They may not use tokio, axum, sqlx and the like; `scripts/check.sh` enforces this. Async code goes in crates marked `[package.metadata.triad] role = "adapter"`.
3. **Every command** is declared (`emits`, `errors`) and has scenarios. **Every declared error and event** is exercised (strict).
4. **Enums use serde's default external tagging.** The variant name is the wire name.
5. **Error codes** are `area.snake_case`, unique, and never `triad.*`.
6. **Never hand-edit `triad.model.json`.** Run `TRIAD_UPDATE=1 cargo test -p <app> --test snapshot`.
7. **Done means** `scripts/check.sh` exits 0 and prints `ALL CHECKS PASSED`.

## Minimal working shape

```rust
use triad_core::prelude::*;

impl Aggregate for Task {
    const NAME: &'static str = "Task";
    type Id = String;
    type Command = TaskCommand;   // enum, external tagging
    type Event = TaskEvent;       // enum
    type Error = TaskError;       // enum + DomainError::code()
    fn initial() -> Self { Self::default() }
    fn decide(&self, c: &TaskCommand, ctx: &Ctx) -> Result<Vec<TaskEvent>, TaskError> { /* pure */ }
    fn evolve(&mut self, e: &TaskEvent) { /* total */ }
    fn declaration() -> Declaration { /* commands, events, errors */ }
}
impl Spec for Task { fn scenarios() -> Vec<Scenario<Self>> { vec![/* … */] } }

pub fn app() -> App {
    App::new("tasks").runner("cargo run -q -p tasks-triad --")
        .aggregate::<Task>(Persistence::StateStored)
}
```

The full, compiling version is in `examples/tasks/src/lib.rs`, and `docs/tutorial.md` builds it step by step.

## Not built yet: do not call or import

- `#[derive(Model)]`;
- `triad test`, `triad dev`, `triad diff`, `cargo triad`;
- the `affected`, `path` and `explain_error` queries;
- MCP;
- `triad-test` (property tests) and `triad-sim`;
- projections and process managers;
- OpenAPI and AsyncAPI output;
- idempotency keys;
- authentication;
- SNS and other brokers;
- generated IaC.

If a task needs one, say so; see `docs/status.md`.

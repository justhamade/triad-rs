---
description: Scaffold a new triad-rs domain crate with its `*-triad` CLI binary and tests, inside this workspace, then run the gate.
---

Load the `using-triad` and `triad-aggregate` skills first.

Create a new triad-rs app for: $ARGUMENTS

## Steps

1. Choose a crate name `<app>` (snake_case) and an aggregate name (PascalCase). Use `examples/tasks` as the template; `docs/tutorial.md` explains every part.
2. Create `examples/<app>/Cargo.toml`. Copy `examples/tasks/Cargo.toml` and change the name and description. The dependencies are `triad-core`, `serde`, `schemars`, `thiserror` and `serde_json`, all `.workspace = true`. Do **not** add async or IO crates.
3. Write `examples/<app>/src/lib.rs`:
   - state, command, event and error types;
   - `impl Aggregate`;
   - `impl Spec` with **at least** one happy-path scenario per command;
   - `pub fn app()` with `.runner("cargo run -q -p <app>-triad --")` and the chosen `Persistence`.
4. Create `examples/<app>-triad/` (`Cargo.toml` plus `src/main.rs` calling `triad_cli::run(<app>::app(), std::env::args().skip(1))`).
5. Add both crates to `members` in the root `Cargo.toml`.
6. Add `examples/<app>/tests/spec.rs` (`triad_core::assert_passes(&<app>::app())`) and `tests/snapshot.rs`, copied from `examples/tasks/tests/snapshot.rs` with the names changed.
7. Run `cargo run -q -p <app>-triad -- check --json --strict` and fix every violation; the stubs tell you what is missing.
8. Run `TRIAD_UPDATE=1 cargo test -q -p <app> --test snapshot`.
9. Run `scripts/check.sh` and confirm that it exits 0 with `ALL CHECKS PASSED`.

Finish with a short summary: the aggregate, its commands, events and errors, the number of scenarios, and the output of `describe`.

# Changelog

All notable changes to triad-rs are documented here. This file is generated
by [git-cliff](https://git-cliff.org) from Conventional Commits. It is not
published automatically.

## [0.2.0] — not published

Breaking relative to crates.io 0.1.0. Do not `cargo publish` from this commit. Details and the database steps are in [docs/upgrading.md](docs/upgrading.md).

### Breaking

- `ExecError::Panicked` (`triad.internal`). A panic in `decide` or `evolve` is this error and saves nothing.
- `ExecError::IdempotencyMismatch` and `StoreError::IdempotencyMismatch` (`triad.idempotency_mismatch`).
- `EventDecl` has an `upcasters` field. Struct literals that listed every field need it; `EventDecl::new` does not.
- `ExecuteOptions` has an `idempotency_key` field.
- `Policy::react` takes `&PolicyContext`. `Policy` was not in the published 0.1.0 crates.
- `PostgresStore::connect` waits at most 2 seconds for a pool connection (the sqlx default was 30 seconds).
- Migrations are recorded in `triad_schema_migrations`, not `_sqlx_migrations`. A 0.1.0 database upgrades by calling `migrate()`; the old rows stay, and the idempotent SQL runs again.
- `cargo triad new` from this binary pins `=0.2.0`. That version is not on crates.io yet.

### Added

- Event upcasting, and `cargo triad check --against` for stored-event changes.
- Global `triad_log` (position, event id, actor, tenant, correlation, causation) and `read_all`.
- `project` / `reset_projection` (checkpoint, lag, rebuild) and `drive_policy`.
- Transactional idempotency keys, including the HTTP `Idempotency-Key` header.
- `schedule` / `fire_due` on the caller's clock, in memory and Postgres.
- `examples/dunning`: a subscription, a dunning process, and a trial-end timer.
- Postgres tests in CI, including migration coexistence and the 0.1.0 upgrade.

## [Unreleased]

### Bug Fixes

- **cargo-triad:** Correct the default-source e2e test


### Build

- **docker:** Add a distroless image and Compose stack for the bank example

- Include the root LICENSE when packaging each crate


### CI

- Add docs, Postgres and Ministack smoke jobs to the check workflow

- Add a Conventional Commits check and git-cliff changelog config


### Documentation

- Add the install-first guides, tutorial, discovery and migration

- Add the MIT license, matching TriadJS

- Install from the default branch; drop the docs-examples caveat

- Refresh CHANGELOG.md for the latest conventional commits


### Features

- **runtime:** Add async Store port, MemoryStore and fail-closed Runtime

- **store-postgres:** Add Postgres store with events, state rows and an outbox

- **http:** Add axum routes and problem+json errors for aggregates

- **examples:** Add bank-server, local-ministack and the tasks tutorial app

- **aws-deploy:** Add Terraform for ECS Fargate, RDS, ALB, SQS and S3

- **cargo-triad:** Add the cargo triad installable subcommand

- **plugin:** Add the Claude Code plugin with skills and slash commands


### Miscellaneous

- Add publish-ready crate metadata and a dry-run-only release workflow

- Set the workspace version to 0.1.0


### Refactor

- Rename crates to triad-rs-* so they can be published ([breaking])


### Testing

- **cargo-triad:** Expect package= in generated path dependencies



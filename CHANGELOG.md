# Changelog

All notable changes to triad-rs are documented here. This file is generated
by [git-cliff](https://git-cliff.org) from Conventional Commits. release-plz
updates it on the release PR.

## [Unreleased]

## [0.2.7] - 2026-12-29

### Build

- **deps:** Move bank-server to aws-sdk-s3 1.167 and drop the advisory ignores ([#162](https://github.com/justhamade/triad-rs/pull/162))

- **deps:** Bump the cargo group with 2 updates (thiserror 2.0.21 to 2.0.24, tokio 1.54.2 to 1.55.0) ([#160](https://github.com/justhamade/triad-rs/pull/160))

- **demo:** Move the Pawtrace demo to its own repository ([#163](https://github.com/justhamade/triad-rs/pull/163))

## [0.2.6] - 2026-12-19

### Bug Fixes

- **deps:** Restore argon2 builds and align msrv and vet ([#159](https://github.com/justhamade/triad-rs/pull/159))


### Build

- **deps:** Bump the cargo group across 1 directory with 4 updates ([#158](https://github.com/justhamade/triad-rs/pull/158))


### Testing

- **core:** Count Tap serializations per thread in typed_dispatch ([#153](https://github.com/justhamade/triad-rs/pull/153))



## [0.2.5] - 2026-12-11

### Documentation

- **patterns:** Document enum state and use it for dunning's Subscription ([#149](https://github.com/justhamade/triad-rs/pull/149))


### Features

- **runtime:** Add ProcessRunner and move Pawtrace onto it ([#146](https://github.com/justhamade/triad-rs/pull/146))


### Performance

- **core:** Dispatch commands! enums to their block without JSON ([#150](https://github.com/justhamade/triad-rs/pull/150))


### Refactor

- **core:** Deprecate blocks::cached ([#147](https://github.com/justhamade/triad-rs/pull/147))

- **bank:** Build the command and event enums with commands! and events! ([#148](https://github.com/justhamade/triad-rs/pull/148))



## [0.2.4] - 2026-12-11

0.2.4 is the first crates.io release after 0.2.2. It contains everything in 0.2.3.

### Features

- **core:** Refuse a projection row change that keeps its version ([#136](https://github.com/justhamade/triad-rs/pull/136))


### Miscellaneous Tasks

- Sync the release version and `cargo vet` exemptions that the v0.2.3 release PR merged without


## [0.2.3] - 2026-12-10

Tagged on GitHub but never published to crates.io: the release check failed because
`SECURITY.md` and the `cargo vet` exemptions still named 0.2.2. Its changes ship in 0.2.4.

### Bug Fixes

- **deps:** Bump bank-server's AWS SDK for RUSTSEC-2026-0661 ([#133](https://github.com/justhamade/triad-rs/pull/133))



## [0.2.2] - 2026-12-09

### Bug Fixes

- Act on the code-review findings in #123 to #127 ([#129](https://github.com/justhamade/triad-rs/pull/129))

- **runtime:** A projection that keeps rows now sets aside an event its upcaster cannot read. Before, the upcaster error was dropped and the old payload was folded as if it had the new shape. An `OnRequest` projection still folds the stored payload and logs a warning ([#129](https://github.com/justhamade/triad-rs/pull/129))


### Documentation

- Rustdoc examples for triad-web and the main entry points; faster variant_name ([#119](https://github.com/justhamade/triad-rs/pull/119))


### Features

- **http:** Make /_triad/x the only data explorer (ADR 0006, option C) ([#118](https://github.com/justhamade/triad-rs/pull/118))

- **core:** Name a process's command from its type, refuse a second projection block ([#130](https://github.com/justhamade/triad-rs/pull/130))

- **core:** `ReactCtx::send` is deprecated in favour of `send_command::<A, _>`, which takes the command name from the type. Process blocks that call `send` now get a deprecation warning ([#130](https://github.com/justhamade/triad-rs/pull/130))


### Performance

- **core:** Borrow the block in bind_aggregate! and bind_projection! ([#128](https://github.com/justhamade/triad-rs/pull/128))


### CI

- Attach a CycloneDX SBOM for each published crate to the GitHub Release ([#116](https://github.com/justhamade/triad-rs/pull/116))



## [0.2.1] - 2026-12-07

### Security

- Require `serde_json` 1.0.157 or later for [RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649) and [RUSTSEC-2026-0650](https://rustsec.org/advisories/RUSTSEC-2026-0650) ([#105](https://github.com/justhamade/triad-rs/pull/105))

### Bug Fixes

- **cargo-triad:** Require version artifacts to match the workspace version ([#106](https://github.com/justhamade/triad-rs/pull/106))


### CI

- Enable crates.io Trusted Publishing in `release.yml` and fix the release version check ([#101](https://github.com/justhamade/triad-rs/pull/101))
- Resume partial publishes and document crates.io 0.2.0
- Set up release-plz and dispatch Trusted Publishing on the tag ([#103](https://github.com/justhamade/triad-rs/pull/103))


### Documentation

- Finish the 0.2.0 sweep and test publish resume



## [0.2.0] — 2026-12-07

Breaking relative to crates.io 0.1.0. Published to crates.io ([docs/publishing.md](docs/publishing.md#the-020-release)). Details and the database steps are in [docs/upgrading.md](docs/upgrading.md).

### Breaking

- `ExecError::Panicked` (`triad.internal`). A panic in `decide` or `evolve` is this error and saves nothing.
- `ExecError::IdempotencyMismatch` and `StoreError::IdempotencyMismatch` (`triad.idempotency_mismatch`).
- `Declaration` and `Runtime` are no longer `UnwindSafe`. `CommandDecl`, `Declaration`, `Catalog`, `CommandModel`, `EventModel` and `CtxModel` gained public fields, so exhaustive struct literals need them ([upgrading](docs/upgrading.md)).
- `EventDecl` has an `upcasters` field. Struct literals that listed every field need it; `EventDecl::new` does not.
- `ExecuteOptions` has an `idempotency_key` field.
- `Policy::react` takes `&PolicyContext`. `Policy` was not in the published 0.1.0 crates.
- `PostgresStore::connect` waits at most 2 seconds for a pool connection (the sqlx default was 30 seconds).
- Migrations are recorded in `triad_schema_migrations`, not `_sqlx_migrations`. A 0.1.0 database upgrades by calling `migrate()`; the old rows stay, and the idempotent SQL runs again.
- `cargo triad new` from this binary pins `=0.2.0`.
- Event ids are UUIDv7 strings (they were process-local `<nanos>-<counter>`). Migration `20261204000005` dedupes old ids and adds unique indexes.
- `triad_outbox.payload` is nullable; new rows read it through `triad_log` via `log_position`. SQL that reads the outbox table directly must join the log (`pending_outbox` does).
- `LogRecord` has `recorded_at_ms`. A struct literal that named every field needs it. It is when the store recorded the event. `0` is a record rebuilt from a set-aside row.

### Not breaking against 0.1.0

`triad_web::live_stream` and the new `QueryParam` fields changed after `main` moved past 0.1.0, but `triad-rs-web`, declared queries and `QueryParam` are new in 0.2.0. The published 0.1.0 crates have none of them, so no 0.1.0 user has to migrate for these. `cargo semver-checks` against 0.1.0 reports only breaks listed above or in [docs/upgrading.md](docs/upgrading.md).

### Fixed

- `triad-rs-runtime` did not compile on its own (`tokio::select!` and `tokio::runtime::Handle` need tokio's `macros` and `rt` features, which only dev-dependencies and other workspace crates enabled). It builds standalone now. Found by `cargo semver-checks`, which builds each crate alone.
- `cargo triad new --with web` did not write `triad.ui.json`, so the generated `the_ui_manifest_is_current` test failed wherever `CI` is set. The file is now part of the scaffold.
- `triad-rs-http` included `../../triad-web/assets/datastar-1.0.4.js`, a path outside the crate, so `cargo publish` could not verify the package. The bundle is now a copy in the crate's own `assets/`, and a test keeps it identical to `triad-rs-web`'s.
- `read_all` could skip events: a transaction holding a lower `triad_log` position could commit after a reader had already moved past a higher one, so projections and policies lost those events for good (reproduced: 4 to 6 lost per 640 concurrent writes). Readers now stop at the first missing position and skip it only once Postgres can prove no open transaction could fill it: on first sight the reader takes a fresh transaction id, and skips once the oldest open transaction is newer than that id. (An earlier draft compared against the noted snapshot's `xmax`, which misses an open holder with a newer id; a test covers that order.) Writers do not take a global lock. `pg_current_xact_id()` runs before the log insert so the writer's id exists before `nextval`. The public `LOG_LOCK` constant is removed. A regression test with 16 concurrent writers never misses an event, and it fails on the next empty page once the writers have finished rather than after a long timeout. A rolled-back write leaves a hole that readers skip, and that rollback wakes them; an open transaction makes them wait, then continue after commit.
- `drive_policy` decoded log payloads without running upcasters, so a policy failed on events stored before a schema bump. It now upcasts, and `decode_record::<A>` does the same for `project` callbacks. It also writes one checkpoint per page for records that cause no effect, instead of one per record.
- Two commands with the same idempotency key could both pass the first lookup. The slower one then saw the committed state and returned a domain error instead of the stored result. It looks the key up again before returning that error.

### Added

- Declared projections (`Projection`, `ProjectionScenario`, `Lifecycle::Background` / `OnRequest`). `Lifecycle::Inline` is refused at registration: the fold does not share the command transaction. A projection runner (one advisory lock per projection across processes, taken before table changes and replay; checkpoint in the same transaction as the rows; set-aside events; wake on `Store::changes`) and two ways to change a row. Way 2 bumps `VERSION` and switches when the new rows have caught up; a typed query returns `503 triad.projection_rebuilding` until then. Way 1 (alter and replay) is off unless `TRIAD_PROJECTION_AUTO_MIGRATE=1`, column drops are a further opt-in, and a table triad did not create is never altered.
- Declared queries (`QueryDecl`): a catalog entry, a scenario, and a form on the dev dashboard. HTTP mounting is explicit (`Api::query` / `Api::query_route`, with authorize and parameter scope). `.by_key` loads one row. `examples/bank` reads `AccountBalance` through `GET /accounts/{id}/balance`.
- Event upcasting, and `cargo triad check --against` for stored-event changes.
- Global `triad_log` (position, event id, actor, tenant, correlation, causation) and `read_all`.
- `project` / `reset_projection` (checkpoint, lag, rebuild) and `drive_policy`.
- Transactional idempotency keys, including the HTTP `Idempotency-Key` header.
- `schedule` / `fire_due` on the caller's clock, in memory and Postgres.
- `examples/dunning`: a subscription, a dunning process, and a trial-end timer.
- Postgres tests in CI, including migration coexistence and the 0.1.0 upgrade.
- `#[derive(Variants)]` and `#[derive(DomainError)]` (crate `triad-rs-macros`, re-exported by `triad-core`), with `Declaration::command_docs_of`, `events_of` and `errors_of`.
- `triad_http::Api`: one builder for every aggregate route, `GET /model`, `GET /openapi.json`, and an opt-in dev dashboard at `/_triad`.
- The dev dashboard explorer at `/_triad/x` (streams, queries, projection rows, the log, and a causation trace). Migration `20261205000008` adds indexes on `triad_log` for those pages. It does not rewrite a row.
- `describe --openapi` (OpenAPI 3.1) and `describe --mermaid`; `triad_core::openapi` and `triad_core::mermaid`.
- `triad mcp` / `cargo triad mcp`: an MCP server exposing describe, check and query as tools.
- A `triad.command` tracing span around every command.
- `cargo triad add aggregate`, `cargo triad new --with http[,postgres]`, `cargo triad dev`.
- `PostgresStore::prune_published_outbox`.
- `triad-rs-web` (new crate): a server-rendered UI adapter built on Maud and Datastar. Form posts are decoded as commands with the catalog's command schema, a form contract check catches forms that drift from the model, and live views stream over SSE. Includes CSP and same-site checks and the vendored Datastar 1.0.4 bundle. `examples/bank-web` uses it, and `cargo triad new --with web` adds a web binary.
- `Store::changes`: a wake-up signal when the global log changes. `MemoryStore` signals after each write; `PostgresStore` forwards `NOTIFY` from a trigger on `triad_log`. It is only a hint: readers still catch up through `read_all`.

- `cargo triad add command AGG NAME --emits EVENT` and `cargo triad add event AGG NAME`. `cargo triad query ui_for AGG.COMMAND` (and the matching MCP tool) shows a command's web slice: its forms, pages and live routes, read from `triad.ui.json`.
- Dev dashboard: state at a version (time travel), causation traces paged past 200 events, correlation lookup, and typed query parameters (`QueryParam` carries `schema` and `id_of`).
- `triad-rs-web` multiplexes every live region on a page onto one SSE connection (`/_triad/web/live?s=...`), so a page stays under the browser's six-connections-per-host limit on HTTP/1.1. A custom shell that renders its own `<head>`/body wraps its body with `live_stream`; `triad_web::page` does it for you.
- `examples/bank-web`: a headless Playwright suite (video and trace in CI) with measured latencies in `docs/web.md`. `demo/pawtrace`: a back office (product list, edit, archive, stock and reorder, price and stock history).
- `scripts/check-previous-release.sh` and a CI job that run the latest `v*` tag's Postgres tests against the current migrations. It skips while no tag exists.

### Changed

- The dev dashboard log tab shows the projection lag, and `waiting at position N` when a reader is stopped on a gap. Set `idle_in_transaction_session_timeout` so a session left idle in a transaction cannot hold readers there forever.
- Released triad-rs migrations are checksummed (`migrations.sha256`, refreshed with `TRIAD_UPDATE=1`). `scripts/check.sh` rejects `DROP`, `RENAME`, `ALTER ... TYPE` (the `COLUMN` keyword is optional), `SET NOT NULL`, `ADD COLUMN ... NOT NULL` without `DEFAULT`, `DELETE`, `TRUNCATE`, `UPDATE ... payload`, `CREATE UNIQUE INDEX` and `ADD CONSTRAINT` in a migration added after the baseline, unless the file contains `-- triad-migration: reviewed`. See [CONTRIBUTING.md](CONTRIBUTING.md#adding-a-triad-rs-migration) and [ADR 0004](docs/adr/0004-migrations.md).

### Performance

- `Runtime::with_state_cache`: event-sourced loads read only the events since the cached version.
- Declarations are built once per runtime instead of once per stored event.
- Events are serialized once per command, and the state is serialized only when it is stored.
- Postgres writes batch all of a command's events: one statement for `triad_events`, one for `triad_log` plus `triad_outbox` (2.3× faster for a 10-event append; a 1-event append is unchanged).

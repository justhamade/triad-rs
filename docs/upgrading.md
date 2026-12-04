# Upgrading from 0.1.0 to 0.2.0

0.2.0 is a breaking release and **it is not published**. crates.io still serves 0.1.0. A `cargo-triad` built from this repository pins new projects at `=0.2.0`, which `crates.io` cannot resolve until someone publishes. Until then, `cargo triad new --version 0.1.0` keeps the published crates, and `--git` or `--path-to-triad` uses this tree.

`ExecError` and `StoreError` are exhaustive enums. A `match` that listed every variant in 0.1.0 does not compile against 0.2.0 until it handles the new ones. `EventDecl` and `ExecuteOptions` grew fields, so a struct literal that named every field does not compile; the constructors (`EventDecl::new`, `ExecuteOptions::at_version`, `retrying`, `idempotent`) do.

## Rust API

| Change | What to do |
|---|---|
| `ExecError::Panicked(String)`, code `triad.internal` | A panic in `decide` or `evolve` is this error and saves nothing. HTTP responses use a generic detail; the message stays on the error for your log. Add a match arm. |
| `ExecError::IdempotencyMismatch`, code `triad.idempotency_mismatch` | The same idempotency key was sent with a different command. HTTP 409, `Retry-After: 0`. Add a match arm. |
| `StoreError::IdempotencyMismatch` | Same condition, one layer down. `From<StoreError> for ExecError` maps it. |
| `EventDecl.upcasters` | Struct literals need the field. `EventDecl::new` sets it to an empty vec. Register steps with `upcast_from` or `upcast_renamed_from` when you bump `version`. |
| `ExecuteOptions.idempotency_key` | Struct literals need the field (`None` keeps the old behaviour). Prefer `ExecuteOptions::idempotent(key)`. |
| `Policy::react` | The second argument is `&PolicyContext` (metadata, stream id, event id, position), not `&EventMeta`. `Policy` was not in the published 0.1.0 crates; this breaks code written against main after 0.1.0. |
| `PostgresStore::connect` acquire timeout | The default is 2 seconds (`PoolConfig::acquire_timeout`). sqlx's default was 30 seconds. A saturated pool now fails fast, which is what `/readyz` needs. Pass `connect_with` or `connect_configured` to choose another budget. |
| `Store` methods for checkpoints, idempotency and timers | They have default implementations that return a store error. `MemoryStore` and `PostgresStore` implement them. A hand-written store compiles and fails only when something calls the new methods. |

`Ctx` is `#[non_exhaustive]`. The actor, tenant, correlation and causation fields added after 0.1.0 are set through `with_*` builders. Old `Ctx::new` / `Ctx::default` code still compiles.

## Events already stored

`cargo triad check --against previous.json` (and the model snapshot test) compares the current catalog with a committed one. It fails when an aggregate or event disappears, when an event is renamed without an upcaster chain, or when a new required field appears, unless `EventDecl` version increased and the registered upcasters reach that version from the previously stored version. Optional fields are not breaking. `TRIAD_UPDATE=1` refuses to overwrite a snapshot that contains a breaking event change unless `TRIAD_ACCEPT_BREAKING=1`. It also refuses when `CI` is set.

At runtime, `load` runs the same upcasters before `evolve`. A payload that cannot be brought forward is `triad.corrupt` and is not rewritten.

## Postgres

0.1.0 recorded its two migrations in sqlx's `_sqlx_migrations`. 0.2.0 records migrations in `triad_schema_migrations` and does not read or write `_sqlx_migrations`. The SQL is idempotent (`IF NOT EXISTS`, `ADD COLUMN IF NOT EXISTS`).

On a database that 0.1.0 already migrated:

1. Leave the `_sqlx_migrations` rows in place. Your application's own sqlx migrations stay there too.
2. Call `PostgresStore::migrate()` once at startup, as before. It creates `triad_schema_migrations`, re-runs the idempotent SQL (including the event-log columns and `triad_log`), and records every embedded version, including `20261203000004` (checkpoints, idempotency, timers).
3. Deploy one process at a time. `migrate` holds a session advisory lock so two starters do not create the same table at once. That lock is not sqlx's.

New columns on `triad_events` (`schema_version`, `event_id`, `actor`, `tenant`, `correlation_id`, `causation_id`) default so old rows still load. `schema_version` defaults to 1.

The pool's 2-second acquire timeout is the other operational change. A readiness check that used to wait half a minute for a connection now fails in about 2 seconds.

## What did not move

Domain crates stay synchronous. `decide` and `evolve` are still pure. Idempotency, timers, projections and policies live in the runtime and the stores, not in the aggregate. Domain errors are not cached under an idempotency key. Timer `due_ms` is your clock, the same one you put in `Ctx.now_ms`.

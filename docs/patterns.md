# Patterns the framework supports

These are the ways to build the pieces a service needs beyond one command on one aggregate.
Each one is either a small API that exists today or an explicit pattern you write yourself.
Anything not listed here is still planned; see [status.md](status.md).

## Several apps, one database

One bounded context is one [`App`](https://docs.rs/triad-rs-core/latest/triad_core/struct.App.html)
and one `Runtime`. A service that hosts several contexts constructs one runtime per app and
shares the store:

```rust
let store = Arc::new(MemoryStore::new()); // or PostgresStore, which is already Clone
let accounts = Runtime::new(&accounts::app(), Arc::clone(&store));
let billing = Runtime::new(&billing::app(), Arc::clone(&store));
```

`Arc<S>` implements `Store` when `S` does. Both runtimes write the same `triad_events`,
`triad_states`, `triad_outbox` and `triad_log` tables. `cargo triad check` in a workspace with
more than one model binary needs `-p <package>` or `--workspace`.

## Event evolution

Stored events are immutable. `cargo triad check --against triad.model.json` compares the code's
catalog with that file and fails when:

- an event variant that was in the file is gone, or
- an event gains a required field or changes a field's JSON type,

unless `EventDecl::version` moved forward and an upcaster chain reaches the new version from
the previously released one. A `#[serde(default)]` (the field is absent from the schema's
`required` list) is the other safe change and needs no version bump.

```rust
fn add_discount(mut value: Value) -> Result<Value, String> {
    let body = value.get_mut("TrialStarted").and_then(Value::as_object_mut)
        .ok_or("expected TrialStarted")?;
    body.entry("discount_pct").or_insert(json!(0));
    Ok(value)
}

EventDecl::new("TrialStarted").version(2).upcast_from(1, add_discount)
```

`upcast_from(1, f)` rewrites a payload stored at schema version 1 into version 2. The function
sees the full externally tagged JSON (`{"TrialStarted": {..}}`) and must return that shape.
A rename uses `upcast_renamed_from("Activated", 1, f)` on the new event; `f` returns JSON tagged
with the new name. Keep every historical step: rows written at version 1 stay at version 1.

The runtime applies the chain while loading and stores new events at the declared version.
A panic or a payload that still will not deserialize becomes `triad.corrupt` and nothing is
saved. State-stored rows are the current state, not a log. The same check flags a new required
field on `state_schema()`; the fix is `#[serde(default)]`, or a data migration plus
`TRIAD_ACCEPT_BREAKING=1` when regenerating the snapshot.

## Projections

A projection is a pure fold, like `evolve`: given an event, it updates one row. It does no IO
and reads no clock. Register it on the app and choose when the row is updated.

| Mode | When the row is updated |
|---|---|
| `Lifecycle::Inline` | Before the command that wrote the event returns |
| `Lifecycle::Background` | Shortly after, by the projection runner |
| `Lifecycle::OnRequest` | When a query runs, from the events; nothing is stored |

```rust
impl Projection for AccountBalance {
    const NAME: &'static str = "AccountBalance";
    fn reads() -> &'static [&'static str] {
        &["Account.Opened", "Account.Deposited", "Account.Withdrawn"]
    }
    fn key(record: &RecordedEvent) -> Option<String> {
        (record.aggregate == "Account").then(|| record.stream_id.clone())
    }
    fn apply(row: Option<Self>, record: &RecordedEvent) -> Result<Option<Self>, String> {
        // Ok(None) deletes the row. Err sets that stream aside.
    }
    fn scenarios() -> Vec<ProjectionScenario<Self>> { /* given events, then the row */ }
}

App::new("bank")
    .projection::<AccountBalance>(Lifecycle::Background);
```

The default storage is one shared JSON table, `triad_projection_rows`, created by `migrate()`.
`fn storage() -> ProjectionStorage::Table { name: "account_balances" }` asks for a table with one
column per field of the row. triad-rs creates it the first time the projection runs.

Events are upcast before `apply` sees them. A scenario is `given` events then `then_row`,
`then_absent`, or `then_error`, and `cargo triad check` runs it with no database. A projection
with no scenario fails the gate. An event in `reads` that no scenario gives is a warning.

`examples/bank` declares `AccountBalance` this way. The older `project(store, name, batch, apply)`
loop is still there for a fold that is not a declared row. It reads `read_all`, which is also
what the runner reads, and it still checkpoints in `triad_checkpoints`. Payloads in the log are
stored as written; `decode_record::<A>` runs the upcasters for that loop.

## The projection runner

`ProjectionRunner::new(&app(), store)` keeps every background projection up to date. Call
`catch_up` once, or `run` until shutdown. It wakes on `Store::changes` and polls every 2 seconds
when a notification is missed.

One process runs each projection. On Postgres that is a session advisory lock per projection,
held on a connection taken out of the pool, so the pool needs a free connection for each
background projection plus the ones that serve commands. When the holder stops, or the process
dies, the lock is released and another server's runner takes it. `MemoryStore` uses the same
rule with an in-process flag.

The rows and the checkpoint commit in one transaction. A crash rolls both back, so the event is
applied once. An event whose `apply` returns `Err` (or panics) is set aside for that stream;
later events of that stream wait behind it, and every other stream continues.
`list_set_aside`, `retry_set_aside` and `drop_set_aside` are the operations. The dev dashboard
at `/_triad` shows the position, the lag, the holder and the set-aside events.

`TRIAD_PROJECTION_AUTO_MIGRATE=0` (or `ProjectionRunner::auto_migrate(false)`) turns off the
automatic table change described below. `bank-server` starts one runner per process and reads
that variable.

Inline projections are folded by `Runtime::execute` before the command returns, and again at
the start of the next command, so a crash after the event commit is repaired by the following
call. The row write and its checkpoint are one transaction. The event insert stays in the
command transaction the store already commits; the runner does not reopen that transaction, so
it keeps working whichever way `read_all` orders the log.

## Changing a projection

Two ways, and `cargo triad check --against triad.model.json` says which one will run.

**Way 1, same version.** You change the row type and leave `VERSION` at 1. For a projection
with its own table, triad-rs compares the columns with `information_schema` and alters the
table: a new field adds a column, a removed field drops one, a type change uses
`ALTER COLUMN ... TYPE ... USING` when Postgres can cast and otherwise drops the column and
adds it again. A rename looks like a drop plus an add; a diff cannot tell them apart. Then the
log is replayed so every row is rewritten. The shared JSON table needs no `ALTER`, only the
replay. While the replay runs, some rows have the new shape.

**Way 2, bump `const VERSION`.** triad-rs builds the new version beside the old one (a new
table, or a new set of rows in the JSON table), replays from the start into that version, and
switches reads only when it has caught up. Until then, reads use the old version. The old table
is left for you to drop. `ProjectionRunner::stale_versions` lists the versions still stored.

With way 1 turned off, `check --against --no-auto-migrate` prints the SQL it would run, and the
runner refuses to start that projection until the table matches or you bump `VERSION`.

## Queries

A query names the projection it reads, its parameters, and a pure function from the rows to a
result. Register it on the aggregate's declaration (or with `App::query`).

```rust
Declaration::new().query(
    QueryDecl::new("Balance")
        .reads::<AccountBalance>()
        .param("id")
        .route("/accounts/{id}/balance")
        .select(|rows, params| { /* the row, or QueryError::NotFound */ })
        .scenario(/* given events, then the result */),
);
```

`triad-http` mounts the GET route, `describe --openapi` documents it, and the dev dashboard has
a form for each query. The gate fails a query that has no scenario. The scenario folds the
events through the projection and runs the function, with no database. There is no query bus:
`Runtime::query` and the HTTP route call the function directly.

## Commands that need data from elsewhere

`decide` cannot do IO, so a command that depends on another system (a price, a credit check, whether an email is taken) takes one of three shapes:

- **Look it up first and put it in the command.** The HTTP handler or caller fetches the price and sends `Order::AddLine { sku, unit_price_cents }`. `decide` validates what it was given, and a scenario can state "a line at 0 cents is rejected" without a fake service. Use this when the caller is trusted, or when the value is checked again later.
- **Decide, then react.** `decide` records the intent (`PaymentRequested`). A policy ([below](#process-managers-and-policies)) calls the payment provider and sends the outcome back as a command (`RecordPayment` or `RecordPaymentFailure`). Use this when the IO is slow, can fail, or must not happen twice.
- **Keep the invariant in one aggregate.** "Email must be unique" across users is a set rule. Model the set as its own aggregate (`EmailRegistry`, keyed by the normalized email) and claim the email there before creating the user.

## Process managers and policies

Two shapes, and both are driven by code in `triad-runtime`:

- **The process is an aggregate.** Dunning, a saga step, anything that must remember where it
  is: model it as its own aggregate. `decide` stays pure. The example is
  [`examples/dunning`](../examples/dunning): `Subscription` emits `PaymentFailed`, and `Dunning`
  counts distinct payment ids and emits `Escalated` on the third.
- **The reaction names the next command.** Implement `Policy`. `react` takes the source event
  and a `PolicyContext` (metadata, stream id, event id, log position) and returns `Intent`s
  (`aggregate`, `id`, command JSON). `drive_policy` deserializes each new event for
  `P::Source`, calls `react`, and awaits your `dispatch` closure. The checkpoint is written
  after every record whose dispatches returned `Ok`, including events the policy ignores, so
  lag reaches zero. A failed dispatch is retried. Dispatch with
  `ExecuteOptions::idempotent` and the event id as the key: delivery is at-least-once.

`drive_policy` does not itself call `Runtime::execute`. The closure does, which keeps a policy
from hiding a write inside `decide`. The dunning saga test
(`crates/triad-runtime/tests/dunning.rs`) runs both policies on one `MemoryStore`.

## Timers

`schedule(store, &NewTimer { id, due_ms, aggregate, stream_id, command })` stores a command
for a future logical time. `due_ms` is the caller's clock, the same clock as `Ctx.now_ms`, not
the database clock. Scheduling the same id again does nothing. `fire_due(store, now_ms,
lease_ms, limit, fire)` claims due timers whose lease has expired (`FOR UPDATE SKIP LOCKED` on
Postgres), runs `fire`, and marks a timer complete only when `fire` returns `Ok`. A crash
before completion, or a lease that expires first, delivers the timer again. Use the timer id
as the command's idempotency key. `examples/dunning` schedules `EndTrial` at `ends_ms` and the
test jumps the clock from 500 to 1000.

## Idempotency

Two layers, and they compose:

- **Inside `decide`.** The command carries a domain id (a payment id) and the state remembers
  it, emitting no events the second time. That is how `Dunning` ignores a repeated payment.
- **Around the command.** `ExecuteOptions::idempotent(key)` (HTTP: the `Idempotency-Key`
  header) stores the command's fingerprint and its result in the same transaction as the
  events or the state row. The same key and the same command return the stored events and
  state and do not append again. A different command with that key is
  `triad.idempotency_mismatch` (HTTP 409). Postgres takes a transaction advisory lock on the
  key, so two concurrent requests append once. A no-op success is stored too.

Domain errors are not stored. A rejected command can be retried with the same key after the
state changes. The fingerprint is the JSON of the command. Keys do not expire.

## Optimistic concurrency

`Runtime::execute` loads the current version and writes only if it is unchanged. A race is
`triad.conflict` (HTTP 409, `Retry-After: 0`).

- `ExecuteOptions::at_version(n)` fails with that conflict, before `decide`, when the loaded
  version is not `n`. Send it from HTTP with the `x-expected-version` header.
- `ExecuteOptions::retrying(RetryPolicy::default())` reloads and retries a race. It does not
  retry a caller-supplied expected version, and it does not retry domain errors. The sleep uses
  a Tokio timer.

State-stored aggregates conflict on the whole row, so concurrent commands to one id lose all
but one. Retry is the intended response.

## Auth and tenant on the HTTP routes

`aggregate_routes` reads unauthenticated `x-actor`, `x-tenant`, `x-correlation-id` and
`x-causation-id` headers. For a real identity:

```rust
AggregateRoute::<Subscription, PostgresStore>::new("/subscriptions")
    .authorize(|headers| {
        let tenant = /* your auth layer */;
        Ok(request_ctx(headers).with_tenant(tenant).with_actor(actor))
    })
    .map_id(|ctx, raw| Ok(format!("{}:{raw}", ctx.tenant.clone().unwrap_or_default())))
    .build()
```

`authorize` runs before `decide`. A `Problem` from it is the HTTP response. The runtime fills
`ctx.aggregate_id` from the id it was called with when the caller left it empty, and copies
`actor`, `tenant`, `correlation_id` and `causation_id` onto the stored event.

## Panics

A panic in `decide` or `evolve` inside `Runtime::execute` becomes `triad.internal` (HTTP 500
problem+json). Nothing is saved. Scenarios still report the panic as a failed scenario. The
binary must be built with `panic = unwind` (the Rust default); `panic = abort` cannot be caught.

# Unreleased (after 0.2.6)

0.2.6 is on crates.io. The [quickstart](quickstart.md) is the path that builds from those crates. This page is for installing from git when you need work on `main` that is not yet published. `cargo install --git` builds the current `main`, not a pinned commit. The repository is public.

The workspace MSRV is now Rust 1.87 because the locked RustCrypto dependencies require it.
The published 0.2.5 release declared Rust 1.85. The AWS example now requires Rust 1.94.1.

## Install the tool and the libraries from git

```sh
cargo install --git https://github.com/justhamade/triad-rs cargo-triad
cargo triad new my-app --git https://github.com/justhamade/triad-rs
cd my-app
cargo triad check
cargo triad add aggregate Invoice
cargo triad check --strict
```

`check` prints `6 scenarios, 0 failed, PASS` before `add`, and `9 scenarios, 0 failed, PASS` after it.

`cargo triad new` with no `--git` pins `version = "=0.2.6"`, which is on crates.io. Use `--git` only when you need commits that are not in that release.

A project pinned to `triad-rs-core` 0.1.0 cannot use `add`, even with this binary. The command writes `src/invoice.rs`, then the build exits 101: `cannot find derive macro 'Variants'`. `--with`, OpenAPI and `mcp` need the 0.2.0 libraries too.

On the published 0.1.0 tool, `cargo triad add aggregate Invoice` exits 2:

```text
error: unknown command `add`
```

Upgrade to 0.2.6 instead.

## What this tree adds

These features shipped in 0.2.0 and are in the crates.io release. The git install is for commits on `main` that are not in that release yet.

| Command or feature | Notes |
|---|---|
| `new --version`, `new --with http\|web`, `add aggregate\|command\|event\|component`, `dev`, `--workspace` | `cargo-triad` in this tree. `add` uses `Variants` and `DomainError`. `add command` and `add event` edit an aggregate in the `add aggregate` layout |
| Supply-chain files from `new` | `deny.toml`, `SECURITY.md`, Dependabot and GitHub Actions. Pull requests check licenses, bans and sources. A push to the default branch also checks RustSec advisories. The generated README has the commands |
| `describe --openapi`, `describe --mermaid`, `check --against`, `mcp` | the per-app `triad` binary |
| Declared projections and queries | `Lifecycle::Background` and `OnRequest`. `Inline` is refused. A version rebuild returns `503 triad.projection_rebuilding`. In-place table changes need `TRIAD_PROJECTION_AUTO_MIGRATE=1`. `check --against` uses that same switch. Each batch is a `triad.projection` span. `ProjectionRunner::stale_versions` lists leftover versions |
| Live queries | `QueryDecl::live()` then `WebApp::live_query`. The page is `GET {route}/live`. A wake re-runs the query and pushes SSE. Not a row delta |
| One live stream per page | `triad_web::page` opens one SSE connection, `GET /_triad/web/live?s=...`, for every live region on the page, and debug auto-reload rides on it. **Breaking:** `live_view`, `query_host` and a feature's page now only mark a region (`data-triad-live`); a document built without `page` must add `triad_web::live_stream(&body)` or its regions are not live. `live_query_view` is new. The per-view `/live` routes are unchanged |
| Pawtrace catalog back office | Create/edit/archive listings, variants per SKU, stock adjustments, reorder points, paginated event and price history, role checks and live shop grids. **Breaking (demo API):** `product::List` takes `price` in dollars instead of `price_cents`, plus `images` and `variant_of`; `pawtrace_web::finish` now also takes the runtime for reference validation. Product audit event payloads have version-1 upcasters; no stored payload is rewritten. See [Pawtrace](https://github.com/justhamade/triadrs-demo-pawtrace#catalog-and-inventory-back-office) |
| Version-checked forms | `CommandForm::expect_version(view.version)` adds a hidden `_triad_version` field. The command runs only at that version: a change saved since the page rendered is a conflict, the requested view is rendered again from the saved state, and the form explains it. A conflict now re-renders the view the form named, not always the main one |
| Web shutdown | `WebApp::shutdown_handle` and `triad_web::shutdown_signal`. The first Ctrl-C closes live streams so `serve` can return. A second signal exits. Default grace is 25 seconds |
| The event log | No global lock. A reader waits at a gap and skips it only when Postgres can prove the position is empty. The write benchmark has not been re-run since the lock was removed. `LogRecord::recorded_at_ms` is when the row was stored. `list_streams` is a keyset on stream id, `read_filtered`, `log_histogram` and `projection_rows_page` page the dev dashboard. A filtered page stops at an open hole, and a stream page names that hole (`waiting_at`) instead of replaying the stream. A live tail closes after two quiet minutes, and eight tails is the cap |
| Dev dashboard explorer | `/_triad/x` is the only data explorer, server-rendered (Maud, Datastar): streams, the stream timeline, events, the log, a causation trace, correlation, queries and projection rows, all deep links. Pickers come from the catalog and the store. `/_triad` is the model and teaching side: Guide, Model (with scenarios and code), the command Try composer and Components ([ADR 0006](adr/0006-one-dev-explorer.md), option C). Every data tab opens `/_triad/x`, and old `/_triad#stream/...`, `#log`, `#trace/N` links redirect there. Light and dark themes. New JSON routes `GET /_triad/streams` and `GET /_triad/projections/{name}/rows` |
| Time travel | `Runtime::load_at::<A>(&id, version)` and `Runtime::state_at(aggregate, id, version)` replay a stream's first N events with the same upcasters and `evolve` (a state-stored stream from its log records). `GET /_triad/streams/{aggregate}/{id}/at/{version}` and `?at=N` on `/_triad/x/streams/{aggregate}/{id}`. `App::state_folds` is the type-erased fold behind it |
| Traces and correlation | A trace past 200 events is paged (`GET /_triad/trace/{position}?from=N`, `next` in the body) instead of cut short. `GET /_triad/log?correlation=ID` and `?causation=EVENT_ID` look the id up in the store in pages. `/_triad/x/correlation/{id}` pages too |
| Typed query parameters | `QueryDecl::param_type::<T>`, `param_id_of` and `param_doc` (and the same on the `query` block). The catalog's `params[]` gains `schema` and `id_of` (left out when unset, so older catalogs load), OpenAPI publishes the schema, and the `/_triad` Model tab shows the type, and `/_triad/x` chooses the input from it. **Breaking:** `QueryParam` and `QueryParamModel` have new public fields, so a struct literal of either needs `schema` and `id_of` |
| `query ui_for` | `cargo triad query ui_for Account.Deposit` (and the MCP tool `ui_for`) lists the views that render a command's form, their page, `POST` and live routes, and the live queries its events reach. It reads `triad.ui.json`, written by `triad_web::assert_ui_snapshot(&web.ui_manifest(), path)` in a test; `new --with web` generates that test. Debug-build form errors also name the aggregate type and the line that registers it |
| Rustdoc examples | Every public `triad_web` item has a compiling example (`cargo test -p triad-rs-web --doc`). `Aggregate`, `Spec`, `Runtime` and `aggregate_routes` have worked examples. `triad_core::naming::variant_name` reads the variant's name from serde and skips the fields, so the runtime's span no longer serializes the whole command |
| `ReactCtx::send_command` | A process block names the command from its input type (`commands!` implements `CommandInput`), so it cannot send `"Unregistered"` or a command for the wrong aggregate. `ReactCtx::send` is deprecated. A second, different projection block for one row type in one process is a registration error instead of silently replacing the first |
| `ProcessRunner` | Runs process blocks (`Process::react`) under a checkpoint, the way `drive_policy` runs policies. `.route::<A>()` names the aggregates it may command. Each command is keyed `{process}:{event id}:{index}`, carries the cause's tenant, correlation and causation, and is retried on a conflict. A store failure stops the step without moving the checkpoint. A command that can never run is logged and listed in `ProcessStep::skipped`, not stored. Events are upcast first; one that still does not decode is listed in `ProcessStep::undecodable`. Pawtrace's driver uses it. [patterns.md](patterns.md#process-managers-and-policies) |
| Faster block aggregates and projections | `bind_aggregate!` keeps each aggregate's block in a `static` of its own (`blocks::BoundAggregate`), so `decide` and `evolve` borrow it instead of taking a process-wide lock and copying the whole block on every call. `bind_projection!` shares the installed block (`blocks::installed_projection_shared`) for `key` and `apply`. Loading a 10,000-event `bank::Account` stream without the state cache went from 166 ms to 15.5 ms (`cargo run --release -p triad-rs-runtime --example load_bench`, in-memory store, one run) |
| Typed block dispatch | `bind_aggregate!` hands a `commands!` enum's input to its block by reference (`blocks::CommandVariant`, `AggregateBlock::dispatch_typed`) instead of serializing the command and decoding it again. A hand-written command enum still goes through JSON. The `.emits()` check reads each event's variant name instead of serializing the event. One `Deposit` went from 320 ns through JSON to 31 ns typed; a hand-written `match` is 10 ns (`cargo run --release -p triad-rs-core --example dispatch_bench`, one run) |
| `blocks::cached` deprecated | Since 0.2.5. It locks the registry and copies the whole block on each call. Use `bind_aggregate!`, whose `BoundAggregate::bound_block` borrows the block instead. It still works and is not removed yet |
| Smaller fixes from a code review | A projection now sets aside an event its upcaster cannot read, instead of folding the un-upcast payload. `/_triad/source` reads the file with `tokio::fs`. `MemoryStore` builds results after its lock drops. The block registries recover from a poisoned lock instead of panicking. The dunning example keys both aggregates by a `SubscriptionId` newtype; [patterns.md](patterns.md#ids) says when a newtype id is worth it. Pawtrace parses emails into an `Email` type at every edge |
| Enum state | `examples/dunning`'s `Subscription` is an enum (`New`, `Trial { ends_ms }`, `Suspended`, `Ended`) instead of a struct with a status field. [patterns.md](patterns.md#enum-state) says when to do this and what it costs a state-stored aggregate |
| Looser commitlint | Contributors only. CI fails a commit only for a wrong or missing type, an empty summary, or a missing blank line before the body or footer (git-cliff needs it to see `BREAKING CHANGE:`). Summary case and a trailing full stop are allowed, a header past 100 characters warns, and body and footer line length are not checked. `commitlint.config.mjs`, [CONTRIBUTING.md](../CONTRIBUTING.md#commit-messages) |
| Pawtrace has its own repository | Contributors only. The demo moved from `demo/pawtrace` to [triadrs-demo-pawtrace](https://github.com/justhamade/triadrs-demo-pawtrace), history included, and builds from the published `triad-rs-*` crates. The workspace, `scripts/check.sh` and Cargo.lock no longer include it, `[profile.demo]` and the Argon2 vet exemptions went with it, and its design tokens guide moved too |
| `triad-rs-web` | published in 0.2.0. `new --with web` from crates.io; `--git` the URL above for unreleased work |
| Self-contained blocks | `triad_core::blocks`: aggregate, command, event, projection, query, process. `triad_http::endpoint` for health and other odd routes. `examples/bank` is written this way. `triad test` runs the behaviors (same gate as `check`). [ADR 0005](adr/0005-self-contained-ddd-blocks.md) |
| Bank on `events!` and `commands!` | `examples/bank` builds its event and command enums with the macros, one payload struct per variant (`AccountEvent::Opened(Opened { .. })`). The stored JSON is unchanged; `check --against` the previous model passes. The previous-release check builds the archived release in its own target directory |
| AWS example on the current SDK | `examples/bank-server` moves to aws-config 1.15, aws-sdk-s3 1.167 and aws-sdk-sqs 1.127, which needs Rust 1.94.1 for that example only. The legacy rustls 0.21 / h2 0.3 stack and crypto-bigint 0.5 leave the lockfile, so `deny.toml` has no advisory ignores left. The published crates stay on Rust 1.87 |

`cargo triad new my-api --with http` writes `src/bin/server.rs`. The published `triad-rs-http` 0.2.0 has `Api`. 0.1.0 had `aggregate_routes` only.

## Output this checkout prints

The blocks below are this repository's binary. `scripts/check-docs.sh` re-runs them. A `cargo install cargo-triad` of 0.2.6 prints the same `--version` and `new` lines when it matches this tree.

```console
$ cargo triad --version
cargo-triad 0.2.6
```

<!-- check-cwd: @tmp -->
```console
$ cargo triad new my-app
Created `my-app` in ./my-app (22 files; triad-core and triad-cli from crates.io =0.2.6).

Next:
  cd my-app
  cargo triad check
  cargo triad describe
```

That `new` (no `--git`) pins crates.io 0.2.6, which is also what the [quickstart](quickstart.md) installs. `cargo triad new my-app --version 0.1.0` writes the 0.1.0 pins; do not run `add` in that project (`Variants` is missing).

<!-- check-cwd: @my-app -->
```console
$ cargo triad check
6 scenarios, 0 failed, PASS
```

<!-- check-cwd: @my-app -->
```console
$ cargo triad describe
my-app (fnv1a64:4765d08b0319e4b3)
- Task [state_stored]: A to-do task that can be completed.
    commands: Create, Complete
    events:   Created, Completed
scenario coverage: 2/2
```

<!-- check-cwd: @my-app -->
```console
$ cargo triad query uncovered_commands
[]
```

## Branch follow-ups (#45, #16, #69, #5)

- [AWS owner decisions](infra.md#first-aws-deployment-justins-decisions-45) and the
  [release checklist](publishing.md#owner-decision-checklist-for-020-5) are documented;
  no AWS deployment or release automation is enabled.
- The [three-minute web demo](web.md#three-minute-demo-walkthrough-16) is recorded on a
  fresh `cargo triad new my-app --with web` project (0.2.2), with the scripts that re-record it
  in `scripts/demo/`. The agent step and a person's first-run timing are still open.
- Explorer consolidation is done: [ADR 0006](adr/0006-one-dev-explorer.md) option C.
  The data views exist only at `/_triad/x`, so the live-tail limits (eight tails, two
  quiet minutes) apply to the one log there is.
- The Postgres migration-table assertion now counts only `current_schema()`, so
  matching tables in other schemas do not fail the timer/checkpoint test.
- Previous-release migration CI is prepared; without release tags its compatibility
  script explicitly skips, so tagged compatibility has not yet been demonstrated.

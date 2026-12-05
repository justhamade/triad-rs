# Pawtrace port plan

Pawtrace is the triad-rs demo store: a pet shop, its back office and an inspector that shows
the event log behind both. The design is six Claude Design files in [design/project](design/project).
This plan covers the move to Rust, Leptos (SSR + hydration) and triad-rs.

**Status:** stage 0 (mock frontend) is built. Every page renders from mock data shaped like the
read models below, and every live feed is simulated in the browser as the design does it. No
domain code exists yet. **Steps 1 to 5 wait for an OK on this plan, and on the open question
in [Gaps](#gaps-in-triad-rs-and-decisions-needed) (rule 14).**

## Versions

Checked on crates.io for this stage:

| Crate | Version | Note |
| --- | --- | --- |
| `leptos` | 0.8.23 | `ssr` on the server, `hydrate` in the wasm build |
| `leptos_router` | 0.8.17 | nested routes for `/admin/*` |
| `leptos_meta` | 0.8.7 | title, fonts, theme class on `<body>` |
| `leptos_axum` | 0.8.10 | axum 0.8 integration |
| `leptos-use` | 0.20 | the umbrella crate is deprecated (every item warns, so `clippy -D warnings` fails). We use its micro-crates: `leptos-use-interval-fn`, `-timeout-fn`, `-raf-fn`, `-media-query` and `-document-visibility` |
| `cargo-leptos` | 0.3.13 | build tool |

## Crate layout

The demo is its own Cargo workspace, excluded from the root one. Leptos, wasm and the cargo-leptos
profiles therefore stay out of the framework's build and `scripts/check.sh`.

```text
demo/pawtrace/
  Cargo.toml              workspace + [[workspace.metadata.leptos]]
  design/project/         the design files (reference only)
  crates/
    app/                  stage 0: Leptos app (lib = hydrate, bin = axum server)
      src/mock.rs         stage-0 data, one function per read model
      src/components/     chrome, icons, InspectorDrawer
      src/pages/          one module per route
      style/              shared SCSS: tokens, store, admin, console, motion
    domain/               step 1+: pure aggregates, specs, projections, queries (no IO)
    read_models/          step 1+: projection row types + QueryDecls the UI renders
    server/               step 1+: adapter crate (role = "adapter"): Runtime, store, SSE, seed
```

`domain` and `read_models` are pure crates (AGENTS.md rule 11). The Leptos server functions
and SSE handlers live only in adapter code. `mock.rs` is deleted once each page reads a real query.

## Routes

| Route | Design file | Page | Theme |
| --- | --- | --- | --- |
| `/` | Main.dc.html | `HomePage` | store |
| `/product/:sku` | Product.dc.html | `ProductPage` | store |
| `/checkout` | Checkout.dc.html | `CheckoutPage` | store |
| `/orders/:id` | Order.dc.html | `OrderPage` | store |
| `/admin` (+ `finance`, `inventory`, `customers`, `analytics`) | Admin.dc.html | `AdminShell` + one tab per child route | admin |
| `/inspector` | Console.dc.html | `InspectorPage` | console |

The design switches admin tabs with buttons. Here they are nested routes, with real links and
`aria-current="page"`. That means a tab can be linked to and the back button works.

## Components

- `PageMeta`: sets the title, the theme class on `<body>` and the theme's fonts.
- `TopBar`, `Logo`, `PetNav`, `CartButton`, `SearchBox`, `StoreFooter`: store chrome.
- `InspectorDrawer` (+ `InspectorBar` slot): one shared drawer. It starts collapsed, is sticky,
  and expands upward through a `grid-template-rows` transition. Each page passes its own bar
  content and body. Admin and console restyle it through the theme class.
- Icons: `PawLogo`, `Icon`, `SearchIcon`, `CartIcon`, `PlayIcon`, `PauseIcon`.

How the design's patterns map to Leptos:

| Design | Leptos |
| --- | --- |
| `this.state` | `RwSignal` |
| `renderVals` | closures and `Memo` |
| `sc-for` | `<For>` with stable keys (log position, stream version, activity id) |
| `sc-if` | `<Show>` |
| per-state style strings | CSS classes toggled with `class:` |
| `tick-a` / `tick-b` | `flip_class(flip, "a", "b")`: the class alternates so the animation restarts |
| `setInterval` / `setTimeout` / rAF | `use_interval_fn` / `use_timeout_fn` / `use_raf_fn` |

Every animation has a `prefers-reduced-motion` fallback in `style/_motion.scss`. Under reduced
motion, the KPI count-up jumps straight to its final value.

## Domain model

Command and event names are taken from the design wherever it shows them. Names marked † are
inferred from the flow and need confirming.

### Catalog

- **Product** (`product-{sku}`). Commands: `ListProduct`, `ChangePrice`. Events: `ProductListed`, `PriceChanged`.
- **Category**†. Commands: `CreateCategory`†. Events: `CategoryCreated`†.

### Inventory

- **StockItem** (`inventory-{sku}`, on hand and reservations per warehouse). Commands:
  `ReserveStock`†, `CommitStock`, `ReleaseStock`, `ExpireReservation`† (timer).
  Events: `StockReserved`, `StockCommitted`, `StockReleased`, `ReservationExpired`, `StockReceived`†.
- Invariant: available = on hand − reserved, and it never drops below 0. An over-reservation is a domain error.

### Ordering

- **Cart** (`cart-{id}`). Commands: `AddItemToCart`, `SelectDelivery`, `RestoreCart`. Events:
  `ItemAddedToCart`, `DeliverySelected`†, `CartAbandoned` (30-minute timer), `CartRestored`.
- **Order** (`order-{n}`). Commands: `PlaceOrder`, `ConfirmOrder`, `CancelOrder`. Events:
  `OrderPlaced`, `OrderConfirmed`, `OrderPacked`†, `OrderShipped`†, `OrderCancelled`.
  `PlaceOrder` is sent with `ExecuteOptions::idempotent(key)`, so the "double click creates two
  orders" note on the checkout page holds.
- **CheckoutSaga** (`checkout-{order}`): a process-manager aggregate, as in
  [docs/patterns.md](../../docs/patterns.md#process-managers-and-policies). It records each step
  and decides the next command or the compensation:
  `PlaceOrder → CommitStock → AuthorizePayment → ConfirmOrder → CreateShipment`. On
  `PaymentDeclined` it runs `ReleaseStock → StockReleased → CancelOrder → OrderCancelled →
  RestoreCart → CartRestored`. A `Policy` per source aggregate turns each event into the next
  intent, and `drive_policy` dispatches it with the event id as the idempotency key.

### Payments

- **Payment** (`payment-{id}`). Commands: `AuthorizePayment`, `CapturePayment`, `RefundPayment`†.
  Events: `PaymentAuthorized`, `PaymentDeclined`, `PaymentCaptured`, `RefundIssued`.
- The provider sits behind a port. `decide` records `PaymentRequested`† and a policy calls the
  fake provider. Test card 4242 succeeds, and the "declined card" button picks a failing card.

### Shipping

- **Shipment** (`shipment-{id}`). Commands: `CreateShipment`, `DispatchShipment`. Events:
  `ShipmentRequested`, `ShipmentDispatched`.

### Customers

- **Customer** (`customer-{id}`). Commands: `RegisterCustomer`†, `ChangeAddress`, `AddPet`.
  Events: `CustomerRegistered`, `AddressChanged`, `PetProfileAdded`.
- **Support case**: the design shows a queue with no commands. It stays a read model fed by a
  `CaseOpened`† event until the design defines more.

### Read models

Each read model is a declared `Projection` plus a `QueryDecl` with scenarios.

| Read model | Source events | Page |
| --- | --- | --- |
| `CatalogView` | Catalog | home categories |
| `ProductDetailView` | Catalog, Inventory | product |
| `InventoryLevels` | Inventory | stock badges, product stock card, reorder queue |
| `BestSellersView` | Ordering | home best sellers, top products |
| `OrderSummaryView` | Ordering, Payments, Shipping | order page |
| `RevenueByDay` | Payments | admin revenue chart |
| `GeneralLedgerView` | Payments, Ordering, Inventory | P&L, cash and tax, journal |
| `PurchaseOrderView` | purchasing events† | purchase orders |
| `Customer360View` | Customers, Ordering | customer accounts, segments |
| `TicketQueueView` | support events† | open support cases |
| `FunnelView` | Ordering (cart → order) | conversion funnel |
| `KpiView` | most of the above | admin KPI tiles |

The console's copy says "nine read models", but the spec names twelve. Which copy is right is still to be decided.

### Live data, replay and timings

- **Live:** `Store::changes` wakes an axum SSE handler, which re-runs `Runtime::query` (or reads
  new log records for the event log) and sends the result. The page applies it to the same
  signals the mock feeds write today. Wake-ups carry no data, so a missed wake still ends on the
  current answer.
- **Order replay:** the server loads the order stream with `Store::load_events` and folds `evolve`
  up to version *n*. The page asks for *n*; the server does not trust a client fold.
- **Seed data:** a `seed` binary sends commands through `Runtime::execute`, with fixed ids and
  clock values, so the seeded log is the same on every run.
- **Inspector timings:** a `tracing` layer reads the `triad.command` and `triad.projection` spans
  for command and projection latency. `ProjectionRunner::statuses` and `folded_to` give lag.
  `reset_projection` plus the runner rebuild a read model.

## Gaps in triad-rs and decisions needed

1. **Web UI rule (AGENTS.md rule 14).** The repo says a web UI uses `triad-rs-web`: Maud
   templates plus Datastar, with forms that send commands and `WebApp::assert_forms()` in a test.
   This port uses Leptos as asked, and that conflicts with the rule. **Decision needed:** either
   (a) make the demo an explicit exception and keep its spirit (each form posts one command
   through a server function, and values are formatted through domain types), or (b) port the
   pages to `triad-rs-web`. With (a), the demo does not get `assert_forms`, `live_query` routes or
   the dev dashboard wiring, and needs its own SSE handler.
2. **No saga orchestrator.** triad-rs has process-manager aggregates, `Policy` and `drive_policy`.
   The CheckoutSaga is built from those, as in `examples/dunning`. There is no built-in
   step/compensation DSL.
3. **No load-at-version API.** `Runtime::load` returns the current state. Replay folds
   `load_events` by hand (see above).
4. **No runtime metrics.** Commands per second, events today and memory RSS are not exposed by
   triad-rs. The inspector needs its own counters (a tracing layer and `/proc/self/statm`).
5. **No rebuild progress.** A rebuild can be started and lag read, but there is no percent-done.
   The "replaying N%" bar would be computed as folded position ÷ head.
6. **Planned features stay out:** `#[derive(Model)]`, property tests, simulation, persistent
   snapshots and AsyncAPI are not built ([docs/status.md](../../docs/status.md)), and this plan
   does not use them.

## Design uncertainties

- Only one product (SKU-1042) has a detail page, and every product card links to it, as in the
  design. Any other SKU is a 404 until the catalog is seeded.
- Every timing in the design (0.31 ms, 1.8 ms, p99 2.1 ms…) is a sample. After step 5 the
  inspector shows measured values, which will differ.
- Placeholders such as `[PRODUCT PHOTO 1 of 4]`, `[CARRIER]` and `[TRACKING #]` stay placeholders.
- The design has no account, login or cart page. Auth would be an `AggregateRoute::authorize`
  hook, not an identity system.
- The admin "Period" select, "Export", "Create report" and search box do nothing in the design,
  and do nothing here.

## Build order

| Step | Content | State |
| --- | --- | --- |
| 0 | Mock frontend matching the design | **done** |
| 1 | Shells on real routes (done in step 0), workspace crates, seed binary | waiting for OK |
| 2 | Catalog, Inventory, Ordering + home and product pages from queries | |
| 3 | CheckoutSaga with compensation + order replay | |
| 4 | Payments, Shipping, Customers, ledger, admin, SSE | |
| 5 | Inspector page on real log, spans and projection status | |

Each step is done when `cargo leptos build --release` and `cargo clippy -- -D warnings` pass for
both feature sets. Each step also needs given/when/then scenarios for every aggregate and
projection, and a side-by-side check against the design at 1440 px and 390 px. Anything skipped
or stubbed gets listed.

## Stage 0: what is simulated

- The store activity feed (admin), the event log (inspector), the product page's stock
  stream, the checkout saga and the order replay all run on browser timers at the design's
  intervals (2.2 s, 1.6 s, 720 ms, 900 ms). Hidden tabs pause them.
- "Draft PO", "Rebuild", "Add to cart" and the saga buttons change local state only.
- The KPI count-up, chart, funnel and latency bars animate from fixed mock values.

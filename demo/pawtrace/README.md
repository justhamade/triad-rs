# Pawtrace

The triad-rs demo store: a storefront, a back office and an inspector that shows the event log
behind both. It uses Leptos with server-side rendering and hydration.

**Stage 0: mock frontend.** The pages match the [design](design/project) and run on mock data,
with the live feeds simulated in the browser. Domain work (aggregates, saga, projections, SSE)
follows [PORT_PLAN.md](PORT_PLAN.md).

## Run it

This directory is its own Cargo workspace, outside the triad-rs one. You need the wasm target
and cargo-leptos:

```bash
rustup target add wasm32-unknown-unknown
```

```bash
cargo install cargo-leptos --locked
```

Then, from `demo/pawtrace`:

```bash
cargo leptos watch
```

Open <http://127.0.0.1:3000>. For an optimized build, run `cargo leptos serve --release`.

| Page | Path |
| --- | --- |
| Home | `/` |
| Product | `/product/SKU-1042` |
| Checkout and saga | `/checkout` (open the drawer at the bottom) |
| Order replay | `/orders/10482` |
| Admin | `/admin`, `/admin/finance`, `/admin/inventory`, `/admin/customers`, `/admin/analytics` |
| Inspector | `/inspector` |

## Check it

```bash
cargo clippy -p pawtrace-app --all-targets --features ssr -- -D warnings
```

```bash
cargo clippy -p pawtrace-app --lib --features hydrate --target wasm32-unknown-unknown -- -D warnings
```

```bash
cargo test -p pawtrace-app --features ssr
```

```bash
cargo leptos build --release
```

## Layout

- `crates/app/src/pages/`: one module per route.
- `crates/app/src/components/`: the store chrome, icons and the shared `InspectorDrawer`.
- `crates/app/src/mock.rs`: stage-0 data, one function per read model.
- `crates/app/style/`: shared SCSS with three themes (store, admin, console) and the
  reduced-motion overrides.

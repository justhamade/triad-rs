# Pawtrace web

Pawtrace is a pet shop and its back office, built on `triad-rs-web`. Every page is rendered on
the server with Maud, and the only JavaScript in the browser is Datastar. The domain lives in
[`../pawtrace`](../pawtrace). The plan, and what changed while it was built, are in
[PORT_PLAN.md](../PORT_PLAN.md).

## Run it

```bash
cargo run -p pawtrace-web
```

Open <http://127.0.0.1:3000>. The store is in memory and comes seeded with a month of orders.
Set `PAWTRACE_SEED=0` to start empty, and `PORT` to choose another port.

| Where | What |
|---|---|
| `/` | The shop: categories, search, product pages, the cart, checkout and order history (`/account/orders`) |
| `/admin` | The back office: overview, orders, customers (CRM), inventory, purchase orders and suppliers (ERP), and analytics |
| `/_triad` | The dev dashboard (debug builds only). Its **Components** tab is the gallery at `/_triad/components` |

At checkout, card `4242 4242 4242 4242` is approved and `4000 0000 0000 0002` is declined. A
declined card cancels the order, releases the stock and puts the items back in the cart.

## How it is built

- **Components:** in `src/components/`, one file per component. Each one is a typed props
  struct, a function that returns `Markup`, and named examples, all registered in the gallery.
  Pages are built only from these components.
- **Forms:** every form is a `CommandForm` posting to a triad command route. Validation lives
  in `decide`. A rejection comes back as a Datastar patch with the message beside the field.
- **Reads:** pages read declared queries over projections (`src/read.rs`). The parts that change
  on their own are live queries or live views, and they close on `WebApp::shutdown_handle`.
- **Processes:** checkout, stock and restock are `Process` blocks in the domain.
  `src/driver.rs` runs their command intents in the web process.
- **Styles:** design tokens and the stylesheet are `assets/tokens.css` and `assets/app.css`.
  Fonts are self-hosted (`assets/fonts`), icons are inline SVG, and charts are SVG rendered on
  the server. The shop and the back office both have light and dark themes. Motion follows the
  design and sits behind `prefers-reduced-motion: no-preference`, so nothing moves when motion
  is reduced.

## Tests

```bash
cargo test -p pawtrace-web
```

This runs:

- an `insta` snapshot for every gallery example (`tests/components.rs`);
- one test per page, shop and back office (`tests/shop.rs`, `tests/admin.rs`), which renders the
  page, posts its forms and checks the page weight. Each page must stay under 50 KB of gzipped
  HTML plus CSS.

The browser suite runs separately with Playwright and Chromium:

```bash
demo/pawtrace/pawtrace-web/e2e/run.sh
```

It builds the server, starts it on a free port with a fresh seed, and runs `e2e/*.test.js`:

- axe on every gallery component page and example frame, and on every shop and back office
  page, in light and dark;
- the interactive paths: the cart, approved and declined checkout, stock limits, the theme
  toggle, a phone layout, sorting and filtering tables in place, the panels that load as they
  scroll in, live KPIs, shipping, notes and follow-ups, prices, purchase orders and suppliers.

Pass a file name to run one file, for example `run.sh admin.test.js`. It needs Node 22 and
Playwright with Chromium. axe-core is installed from `e2e/package-lock.json` on the first run.

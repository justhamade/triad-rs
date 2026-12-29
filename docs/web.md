# Web UI: server-rendered pages where forms are commands

`triad-rs-web` puts a UI on a triad app without adding a JSON API or keeping state in the
browser:

- **Views** are [Maud](https://maud.lambda.xyz) templates over your aggregate's state.
- **Forms** are commands. They post with [Datastar](https://data-star.dev). The server decodes
  them with the command's JSON Schema from the catalog and runs them through the `Runtime`.
- **Every open page updates live** over server-sent events (SSE), whichever window or process
  made the change.

The crate **works today** and is on crates.io in 0.2.0 (see [status.md](status.md)). `cargo triad new --with web` is in the published tool. Why this design: [ADR 0001](adr/0001-web-adapter-axum-maud-datastar.md).

## In 5 minutes

```sh
cargo install cargo-triad
cargo triad new my-app --with web
cd my-app
cargo run --bin web          # then open http://127.0.0.1:3000/tasks/new
```

To use work on `main` that is not yet published, install from git instead: [unreleased.md](unreleased.md).

Create a task, then open the same URL in a second window. Click **Mark done** in one window and
both windows update.

`--with web` against `version = "=0.1.0"` does not work: 0.1.0 has no `triad-rs-web`. Use 0.2.6, or `--git` for unreleased work.

Keep the gate and the app running while you edit:

```sh
cargo triad dev              # gate on every save, restarts the web app; open pages reload
```

## Three-minute demo walkthrough (#16)

Recorded on 2026-12-09 on a fresh `cargo triad new my-app --with web` project, using the
published 0.2.2 tool and crates. The fresh project has a `Task`, not the bank's `Account`, so the
rule is about task titles. The scripts in [`scripts/demo/`](../scripts/demo/) make every edit
shown here and re-record it.

**Steps 1, 2 and 4, in the terminal** ([cast](media/demo/terminal.cast), for `asciinema play`):

![Terminal: a failing scenario, the decide change that passes it, then a state rename caught by the compiler and a command rename caught by the form check](media/demo/terminal.gif)

1. **The rule first.** Add the scenario *a title longer than 80 characters is rejected*
   (`then_error("task.invalid_title")`) to `src/lib.rs`. `cargo triad check` fails:
   `expected error task.invalid_title, got events [Created { .. }]`, `7 scenarios, 1 failed`.
2. **The pure logic.** In `decide`, change `length > 200` to `length > 80`, and the error text
   and hint with it. `cargo triad check` passes: `7 scenarios, 0 failed, PASS`.
3. **The live UI.** A fresh project already has the form and the Maud view, in
   `src/bin/web/features/tasks/`, so this step runs them rather than writing them. See the
   recording below.
4. **Renames the tools catch.**
   - Rename the state field `Task.title` to `name`, and its uses in `src/lib.rs`.
     `cargo build --bin web` points at the view: `src/bin/web/features/tasks/views.rs:22` and
     `:29`, and the example state in `features/tasks/mod.rs:17`.
   - Rename the command field `Create.title` to `name`, in `src/lib.rs` only.
     `cargo test --bin web` names the form: `Task example new: form for Task.Create: input title
     is not a field of Task.Create, and required field name has no input; was title renamed to
     name?` This is a test, not a compile error, until `#[derive(Model)]` exists.

**Step 3, in two browser windows:**

![Two windows on one task: window A sends a title over 80 characters and gets the domain error, then creates the task, which appears in window B; window B marks it done, which appears in window A](media/demo/two-windows.gif)

Window A sends a title over 80 characters. The answer is the error from `decide`
(`title must be 1 to 80 characters`); the form's own limit is still 200. Then A creates the task,
and window B, open on the same URL, shows it without a reload. B marks it done, and A shows it
done. Each window is a separate browser context. The caption bar was added for the recording.

**Step 5, an AI agent,** is not recorded yet. Give the agent this prompt in the same project:

> Add a Rename command for open tasks, with the same 80-character title rule. On an open
> task's page, add a rename form, and show a warning banner when the title is within 10
> characters of the limit.

Expect it to start from the model (`cargo triad query scenarios_for Task.Create`,
`cargo triad query ui_for Task.Create`), then change `decide`, `evolve` and `declaration()`
together, add scenarios for Rename, and add the form and banner in `features/tasks/views.rs`.
The project is done when `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`,
`cargo test` and `cargo triad check --strict` all pass.

Still open on #16: the step 5 recording, and a person timing the first run from
`cargo triad new my-app --with web` to a working form and live view (under 15 minutes).

## What you get

```text
src/
  lib.rs                       the domain (pure, unchanged)
  bin/triad.rs                 the model binary (describe, check, query)
  bin/web/
    main.rs                    the web app, plus the form check test
    app.css                    your styles
    features/
      tasks/
        mod.rs                 the Feature: routes, auth, example states
        views.rs               Maud templates over `Task`
```

Each folder under `features/` is one aggregate's UI. The same team owns the aggregate and its
folder.

## A view

A view takes a `View` (the id, the state and the version) and returns markup. The forms it
renders are the commands a user can send from that state:

```rust
use triad_web::prelude::*;
use my_app::{Status, Task};

pub fn task(view: View<'_, Task>) -> Markup {
    match view.state.status {
        Status::New => {
            let create = CommandForm::new::<Task>(view.id, "Create");
            html! {
                (create.render(html! {
                    label { "Title" input name="title" required maxlength="200"; }
                    button data-attr:disabled=(busy(&create)) { "Create task" }
                }))
            }
        }
        Status::Open => {
            let complete = CommandForm::new::<Task>(view.id, "Complete");
            html! {
                h2 { (view.state.title) }
                (complete.render(html! { button { "Mark done" } }))
            }
        }
        Status::Done => html! { h2 { s { (view.state.title) } } p { "Done." } },
    }
}
```

- **Input names are the command's field names.** `Create { title }` takes `input name="title"`.
  Numbers and booleans are converted using the schema. An empty optional field is `null`. An
  unchecked checkbox is `false`.
- **A command with no fields** (`Complete`) is a form with only a button.
- **Format values through the domain.** Add a method or a type to the domain crate and call it
  from the template, for example `bank::Money` (`(account.balance())` shows `$12.34`). Do not do
  arithmetic in a template.
- **`busy(&form)`** is a signal that is `true` while that form's request is in flight. Use it to
  disable the button.
- With `#[derive(Variants)]` on the command enum, write `TaskCommand::CREATE` instead of
  `"Create"`. A typo then fails to compile.

The crate that writes templates lists `maud = "0.27"` for published triad-rs releases through 0.2.5 (`maud = "0.28"` for this checkout) in its `[dependencies]`, because `html!`
expands to `extern crate maud`. `cargo triad doctor` checks this.

## A feature

```rust
use triad_runtime::Store;
use triad_web::Feature;

pub fn feature<S: Store + 'static>() -> Feature<Task, S> {
    Feature::new(views::task)
        .example("new", Task::default())
        .example("open", Task { status: Status::Open, title: "Write a scenario".into(), completed_at_ms: None })
}
```

| Route | What it does |
|---|---|
| `GET /tasks/{id}` | The page: your view inside a live region. `.page(...)` replaces the layout around it |
| `GET /tasks/{id}/live` | SSE. It sends the view again after every change to this task. The page does not open it directly; the page's one stream does (see [Live updates](#live-updates)) |
| `POST /tasks/{id}/commands/{Variant}` | Decodes the form, runs the command, patches the page |

A block command also has its own JSON route, for example `POST /accounts/{id}/withdraw`, whose body is the command struct rather than `{"Withdraw": {..}}`. The form above does not use that route: it still posts the fields to `POST /accounts/{id}/commands/Withdraw`. Both call the same `decide`. The generic `POST /accounts/{id}/commands` route stays for clients that send the tagged envelope.

`.at("/todo")` mounts the feature under another path. Forms then use
`CommandForm::new::<Task>(id, "Create").at("/todo")`.

## More than one view of an aggregate

A page often shows one aggregate in several places, for example a cart badge in the header
and the cart itself. `Feature::view(name, f)` adds a named view next to the main one:

```rust
Feature::new(views::cart)
    .view("badge", views::badge)
    .example("empty", Cart::default())
```

| Piece | What it does |
|---|---|
| `live_view::<A>(base, id, view, version, markup)` | Puts a view on a page you render yourself, kept live from `GET {base}/{id}/live?view={name}` over the page's one stream |
| `view_frame::<A>(id, view, version, markup)` | The same frame with no stream. The view changes only when a form asks for it back |
| `named_view_id::<A>(id, view)` | The frame's element id (`cart-c1--badge`) |
| `CommandForm::view(name)` | The form gets that named view back instead of the main one. Use it for a form outside the view it changes, such as "Add to cart" on a product page |
| `CommandForm::instance(name)` | Separates forms for the same command on one page (a "Remove" button on every cart line). Each gets its own element id, error slot and idempotency key |
| `CommandForm::expect_version(view.version)` | The command runs only if the aggregate is still at the version the form was rendered at. Another writer's change since then is a conflict, not a silent overwrite. Use it on edits that replace a value (a price, a name); leave it off for changes that add up (a stock movement) |

Live views do not cost a connection each: a page holds one SSE connection for all of them
(see [Live updates](#live-updates)). Use `view_frame` for a view that should change only when
its own forms answer, not to save connections.

A form can also create a record that is not on the page yet. Give it a fresh id, ask for
a view (say `created`), and embed an empty `view_frame` of that view for the same id. The
answer fills the frame in.

A field whose schema is a `oneOf` of string constants becomes a `<select>`. This is how a
unit enum with doc comments on its variants comes through `schemars`. A `null` member makes
the choice optional.

## The app

```rust
let runtime = Arc::new(Runtime::new(&my_app::app(), MemoryStore::new()).with_state_cache(10_000));
let app = WebApp::new(runtime)
    .stylesheet(include_str!("app.css"))       // served at a content-hashed URL
    .feature(features::tasks::feature())
    .merge(other_routes)                        // your home page, or a triad-http Api under /api
    .build();
axum::serve(listener, app).await
```

`WebApp::build` also serves `/_triad/web/*`:

- the Datastar bundle (version 1.0.4, MIT, checked against its SHA-256 in a test), cached
  forever and gzipped;
- the base styles;
- in debug builds, the auto-reload script.

Nothing is loaded from a CDN.

`.favicon(include_bytes!("favicon.svg"), include_bytes!("favicon.ico"))` adds an icon: `page`
links the SVG at a content-hashed URL and the `.ico` at `/favicon.ico`. Without it, pages declare
an empty icon and `/favicon.ico` is not a route.

Swap `MemoryStore` for `PostgresStore` and nothing else changes. Live updates then use Postgres
`LISTEN`/`NOTIFY`, so a command run by another server process, or by a worker, shows on every
open page.

## What the user sees

| Outcome | On the page |
|---|---|
| Success | The view is replaced with the new state. The form clears and gets a new idempotency key |
| Double click | The second request carries the same key, so the command runs once |
| Domain error (`decide` said no) | The error's message (its `Display`) appears under the form. Debug builds add the code and the hint from the declaration |
| The form does not match the command | Release builds show "This form could not be sent. Reload the page and try again." Debug builds say which field is wrong and suggest a fix (`did you mean amount_cents?`) |
| Two writers at the same moment | The command is retried. If it still conflicts, the form says so |
| The form was rendered at an older version (`expect_version`) | Not retried. The view the form asked for is rendered again from the saved state, and the form says someone changed it |
| Store down, or a bug | A generic message. The details go to the server log |

Every command response is `200 text/event-stream`. Datastar applies only 200 responses.

## The form check

A form is a contract with the command it sends. `WebApp::assert_forms()` renders every
feature's view in every `example` state and checks each form against the catalog:

- the command exists;
- every input is a field of the command;
- every required field has an input.

`cargo triad new --with web` puts it in a test:

```rust
#[test]
fn every_form_matches_the_model() {
    super::web(runtime).assert_forms();
}
```

Rename `title` to `heading` in `TaskCommand::Create`:

- the compiler finds every Rust use;
- `cargo test` finds the form:

```text
1 form(s) do not match the model:
  - Task example `new`: form for Task.Create: input `title` is not a field of Task.Create, and required field `heading` has no input; was `title` renamed to `heading`?
```

Add an `example` for each state that shows different forms. A form that no example renders
is not checked.

`triad_web::check_forms(catalog, label, html)` checks markup you render some other way.

## Live updates

One task per `WebApp` follows the store's global log (`Store::read_all`, woken by
`Store::changes`). For each changed aggregate that someone is watching, it renders the view
once and sends it to every open page for that aggregate. A change costs one log read and one
load of the aggregate however many browsers watch it (`crates/triad-web/tests/fanout.rs`).
There is no code to write per feature: a `Feature`'s page is live, and `live_view` puts the
same view on any other page.

**One connection per page.** A live region (`live_view`, `live_query_view`, `query_host`, a
feature's page) only names its route, in a `data-triad-live` attribute. `triad_web::page`
finds them and adds one element that opens one stream for all of them:

```text
GET /_triad/web/live?s=/cart/c1/live?view=badge&s=/q/products/SKU-1/live   (URL-encoded)
```

The server opens each `s` route inside the process with the browser's headers, so
`authorize` and `scope` run as they do for that route alone, and merges the events. Each
event already targets its element by id. A route that refuses (unknown view, denied, not a
`/live` path) is left out and that region stays as rendered; the rest stay live. One stream
carries at most 32 regions. In debug builds the same stream is the auto-reload channel:
there is no second connection for `/_triad/web/reload` (the route still answers).

A page you build without `triad_web::page` calls `triad_web::live_stream(&body)` and puts
the result in `<body>`. A Datastar patch that adds live regions to an open page can also patch
that element (id `triad-live`) with `live_stream` of the new page; the browser reopens the
stream with the new set. The per-view `/live` routes are unchanged, so a client that opens
them directly keeps working.

Why: over HTTP/1.1 a browser allows six connections per site. One stream per live view used
them up with two or three tabs open, and the next page load or form post waited in the
browser's queue (DevTools shows it as Stalled). With one stream per page, six tabs fit, and
Datastar closes the stream while a tab is hidden and reopens it when the tab is shown again.
HTTP/2 removes the limit altogether; see [infra.md](infra.md) for running behind a load
balancer or proxy that speaks it to the browser.

That connection is:

- gzipped, with a flush after every event;
- sent with `x-accel-buffering: no`, so proxies pass events straight through;
- kept open with a comment every 15 s.

Datastar reconnects after a drop, and also after the server closes the stream (shutdown, a
deploy): the page opens it with `retry: 'always'`. The first events after a reconnect are
the current views.

That connection does not end while the tab is open. `axum::serve` waits for every connection
on shutdown, so a future that only listens for Ctrl-C never finishes, and a second Ctrl-C
does nothing because the first one already fired. Take `WebApp::shutdown_handle` and pass
`triad_web::shutdown_signal` to `with_graceful_shutdown` (as `examples/bank-web` and
`cargo triad new --with web` do). The first Ctrl-C or SIGTERM closes every live stream,
including the page streams that carry dev auto-reload, and `serve` then returns. The
process exits 0 once `main` returns.

`shutdown_signal` may still end the process itself. A second Ctrl-C or SIGTERM exits
immediately (status 130 after SIGINT, 143 after SIGTERM). If connections or later cleanup
are still running when the grace elapses, it exits with the code of the first signal. The
grace starts when that signal arrives, so work `main` does after `serve` returns (flushing
a relay, closing a pool) counts against the same budget. The default is 25 seconds
(`shutdown_signal_for` takes another duration). On Windows only Ctrl-C is handled.

A store with no global log (`read_all` not implemented) serves pages and forms, but they are
not live. A warning is logged.

A lost `triad.conflict` replaces the view (the named view the form asked for, if any) with
the state that was saved. The values just
typed are discarded. If that state still shows the form, the message goes in the form's
error slot. If the form is gone, the message is placed at the top of the view.

## Live queries

A declared query marked `.live()` can push its answer the same way. The page renders
[`query_host`](../crates/triad-web/src/lib.rs) (or `live_query_view`, which takes the answer as
rendered now) for the query's route plus `/live`; the page's one stream carries it. One task per
app wakes on `Store::changes` — a log append, and again when a projection batch commits —
re-runs `Runtime::query`, and sends the markup through the same SSE writer. The wake is not a
row. If one is missed, or two arrive as one, the next run reads the rows as they are now, so
the page ends current. A reconnect's first event is that current answer.

The same `WebApp::shutdown_handle` that ends a live view ends a live query. The first Ctrl-C
or SIGTERM closes both, so an open balance tab does not keep `serve` running.

`examples/bank-web` draws the account balance from the `Balance` query this way, and runs a
`ProjectionRunner` so the row exists. The forms on the same page stay the aggregate's live view.

```rust
WebApp::new(runtime).live_query_rendered(
    QueryRoute::new("Balance"),
    |element_id, _params, result| {
        let text = result
            .as_ref()
            .map(|row| row.to_string())
            .unwrap_or_default();
        html! { div id=(element_id) { (text) } }
    },
);
```

`QueryDecl::live()` records that the query can be subscribed to. The route exists only after
`WebApp::live_query` or `live_query_rendered`. Those take a [`QueryRoute`](../crates/triad-http/src/api.rs),
so `authorize` and `scope` run on every connection before the subscription is keyed. The element
id comes from `query_element_id`, and the path from `live_query_path`. A parameter the query
does not declare is rejected.

## Security

- **Content-Security-Policy** on every response. Scripts come only from this origin. It allows
  `'unsafe-eval'`, which Datastar needs to evaluate `data-*` expressions. The full value is
  `triad_web::CONTENT_SECURITY_POLICY`.
- **CSRF check:** a POST must carry `Datastar-Request: true`, which a cross-site `<form>`
  cannot send. When an `Origin` header is present, it must match `Host`. Other requests get
  403.
- **Authentication** is a hook, as in triad-http:
  - `Feature::authorize(|headers| -> Result<Ctx, Denied>)` builds the `Ctx` from your session;
  - `Feature::map_id` scopes ids to the signed-in tenant.

  The default reads the unauthenticated `x-actor` header.
- Templates escape every value. `Html::from_already_escaped` (Maud 0.28) or `PreEscaped` (0.27) bypasses that; keep it for markup
  you control.

## Component gallery

A component is a plain function from a typed props struct to `Markup`. Its examples sit next to
it, and a `Gallery` lists the components. Debug builds serve it at `/_triad/components`, and the
`/_triad` dashboard shows a **Components** tab when it is there. Release builds mount nothing.

```rust
use triad_web::gallery::{Component, Gallery};

pub fn component() -> Component<BadgeProps> {
    Component::new("badge", badge)
        .group("Base")
        .notes("Short status text. Pair the colour with words.")
        .example("ok", BadgeProps { label: "In stock".into(), tone: Tone::Ok })
        .example("warn", BadgeProps { label: "Low stock".into(), tone: Tone::Warn })
}

WebApp::new(runtime).gallery(Gallery::new().component(component()))
```

Each component page renders every example in its own `<iframe>`. That gives real media queries
and no style leaks. The page also has:

- a props panel whose controls come from the props' JSON Schema, so the server renders the
  component again on every change;
- light and dark themes, and mobile, tablet and desktop widths;
- a Rust usage snippet and the notes.

The props derive `Serialize`, `Deserialize`, `JsonSchema`, `Debug` and `Clone`. The props panel
builds its controls from that schema, the same way forms are decoded into commands:

| Schema type | Control |
|---|---|
| enum of strings | `<select>`, with a "(none)" option when the field is an `Option` |
| boolean | checkbox |
| string | text input |
| integer, number | number input (`step="1"` for integers) |
| anything else (a nested struct, a list) | read-only, showing the example's value |

A component only ever sees its typed props, never a map of strings.

### Why a builder

| Option | Verdict |
|---|---|
| **Builder** (`Component::new(name, fn).example(..)`) | **Chosen.** The same shape as `Feature` and the ADR 0005 blocks. The examples sit beside the function, rustfmt and rust-analyzer work on it, and no component needs a type of its own |
| A trait (`impl Component for Button`) | A marker type per component and more lines, for nothing gained |
| An attribute proc macro | ADR 0005 already rejects these: rustfmt does not format them, completion breaks, and examples do not fit in an attribute |
| Auto-registration (`inventory`, `linkme`) | Implicit and linker-dependent. An explicit list can be searched, and `cargo triad add component` edits it |

The same declarations drive tests:

- `Gallery::examples()` renders every example for `insta` snapshots (`snapshot_name()`,
  `pretty()`);
- `Gallery::frame_html(..)` returns the exact document a browser loads, for page-weight and
  accessibility checks.

`cargo triad add component <name>` writes a component with two examples and a snapshot test
([cli.md](cli.md#cargo-triad-add-component)).

Fonts and images go through `WebApp::asset(path, bytes, content_type)`, which caches them for a
year. Put a version in the path. Pages, JSON and problem+json are gzipped when the browser accepts
it.

Pawtrace's tokens (colour for the shop, the back office and dark, type, spacing, radii, shadows,
motion and focus) are listed in [Pawtrace's design-tokens.md](https://github.com/justhamade/triadrs-demo-pawtrace/blob/main/docs/design-tokens.md).

## Testing contract

Pawtrace holds every component and page to these rules. `triad-rs-web` gives you the hooks; the
checks live in the app, so copy the ones you want.

| Rule | How it is checked |
|---|---|
| Every gallery example has a snapshot | An `insta` test over `Gallery::examples()` (`pawtrace-web/tests/components.rs`) |
| No accessibility violations, in light and dark | Playwright runs axe-core on every gallery component page and example frame and on every shop and back office page, with the tags `wcag2a`, `wcag2aa`, `wcag21a`, `wcag21aa`, `wcag22aa` and `best-practice` (`e2e/lib.js`, `e2e/axe.test.js`). Any violation fails the run. This suite is run by hand, not by `scripts/check.sh` |
| Under 50 KB of HTML plus CSS per page, gzipped | A Rust test per page (`PAGE_BUDGET` in `pawtrace-web/tests/support/mod.rs`, called from `tests/shop.rs` and `tests/admin.rs`). Gallery frames have no budget test; `Gallery::frame_html(..)` returns the document to weigh if you want one |
| No WASM, and Datastar is the only JavaScript in the app's pages | The Content Security Policy (`CONTENT_SECURITY_POLICY`, `script-src 'self' 'unsafe-eval'`) allows scripts from the app's own origin only, with no inline scripts, and the Playwright tests fail on any script error. Dev-only pages load their own scripts: gallery frames load `frame.js`, and `/_triad` serves `dashboard.js` (ADR 0006). Nothing tests the list of `<script>` tags itself |
| First paint never waits on a client fetch | Every page is complete in the server's response. A live query or live view renders its current answer in that HTML, then subscribes. The admin e2e test checks that the overview's panels are in the first response |

## Teaching pages

A page that explains how the app works should show the app's own code, so it cannot drift
from what runs. `triad_web::teach` does that in three parts:

- `region(src, name)` takes the code between `// region: name` and `// endregion`, the markers
  rust-analyzer folds on, and removes the indentation they share;
- `rust(code)` highlights it as `Markup` with `<span class="hl-…">` (keywords `hl-k`, strings
  `hl-s`, comments `hl-c`, numbers `hl-n`, types `hl-t`, functions `hl-f`, macros `hl-m`,
  attributes `hl-a`, lifetimes `hl-l`); you style the classes;
- `flow(id, stages)` draws the request → command → decide → log → processes and projections →
  queries → live pages diagram with some stages highlighted. Copy `FLOW_CSS` into your stylesheet
  and set the `--flow-*` colors.

```rust
use triad_web::teach;

const CART: &str = include_str!("../../domain/src/cart.rs");

let code = teach::region(CART, "add-item").expect("cart.rs marks `add-item`");
html! {
    pre { code { (teach::rust(&code)) } }
    (teach::flow("add-item", &[teach::Stage::Decide, teach::Stage::Log]))
}
```

Add a test that every region the page names is found, so moving or renaming the code fails the
build instead of leaving the page wrong. Mount teaching pages in debug builds only. The dev
dashboard's Guide is one walkthrough at `/_triad/x/guide`. `Api::walkthrough` points that entry
at the app's own page, and `Api::dashboard_link` adds a nav link only for a path the app has.
`/_triad#guide` and `/_triad#tour` redirect there. The component gallery is still framed: send
`FRAMEABLE_CONTENT_SECURITY_POLICY` on `/_triad/components`, because the default policy forbids
framing.

Pawtrace's walkthrough is the worked example: [`pawtrace-web/src/tour.rs`](https://github.com/justhamade/triadrs-demo-pawtrace/blob/main/pawtrace-web/src/tour.rs) serves
`/_triad/tour` (the guide, then the journeys) under `triad_http::explorer_banner`: the same
header and `Explorer / Tour` breadcrumbs as every other `/_triad` page, not the shop header.

## Writing your own events

`triad_web::sse` writes Datastar's `datastar-patch-elements` and `datastar-patch-signals`
events, for streams you build yourself:

```rust
use triad_web::sse::{Mode, PatchElements};

let event = PatchElements::new("<li>new</li>").selector("#list").mode(Mode::Append).to_event();
```

Signals are for UI state only (an open panel, a preview). Domain data travels as HTML.

## Example

[`examples/bank-web`](../examples/bank-web) is an account page with a live balance. It has
deposit and withdraw forms, and amounts are formatted by `bank::Money`. Its tests cover:

- the form check;
- open → deposit → overdraft → rejected withdrawal;
- the JSON API and dev dashboard mounted next to it. `/_triad` shows the model (scenarios,
  code, the Try composer) and `/_triad/x` is the data explorer, server-rendered like the rest
  of this crate ([ADR 0006](adr/0006-one-dev-explorer.md)). It lists streams, projection rows
  and the log without asking for an id you could not have known. Query Run and command Try
  still go through the application's route, so `authorize` and `scope` apply.

Its browser suite (`e2e/*.test.js`, Playwright 1.65.2, headless Chromium) opens an account,
deposits, sees the balance change in a second window, sees a business error next to the form,
and counts one live stream per tab. Each window records a video and a trace. The check
workflow runs it (job `bank-web-e2e`) and uploads them.

```sh
cargo run -p bank-web                                  # http://127.0.0.1:3000
examples/bank-web/e2e/run.sh                           # browser suite (or the cargo test below)
cargo test -p bank-web --test browser -- --ignored     # same suite, ignored by default
```

## Measured

`examples/bank-web/e2e/bench.sh` runs a release build in headless Chromium, browser and server
on one host. Times start when the browser sends the POST. "Account view" is the aggregate's
live view; "balance" is the live `Balance` query over a projection, so it also waits for the
projection runner. Fan-out: N tabs on one account, one deposit, the time until the last tab
shows it (10 rounds; 30 for the round trips). Measured 2026-12-06 on an 8-vCPU Linux VM, local
Postgres 17.12, Chromium 159.0.8154.6 (Playwright 1.65.2, browser revision 1255).
Each tab uses an isolated browser context; timings use a DOM mutation observer and
Playwright request timing, with millisecond clock resolution and no warm-up discarded.
p50 / p95 in ms:

| | memory, cache on | memory, cache off | Postgres, cache on | Postgres, cache off |
|---|---|---|---|---|
| POST, request to response | 1.3 / 1.7 | 1.3 / 1.7 | 2.8 / 6.0 | 3.0 / 6.2 |
| POST to account view, same tab | 13.9 / 14.6 | 13.3 / 14.1 | 13.7 / 28.0 | 13.9 / 17.3 |
| POST to balance, same tab | 13.2 / 14.6 | 14.1 / 15.0 | 14.5 / 15.3 | 13.7 / 15.0 |
| Fan-out, 10 tabs: last tab | 13.7 / 20.1 | 13.3 / 14.5 | 14.1 / 22.2 | 14.9 / 15.2 |
| Fan-out, 25 tabs: last tab | 14.3 / 19.7 | 13.0 / 14.6 | 14.0 / 15.4 | 15.5 / 17.6 |
| Fan-out, 50 tabs: last tab | 18.3 / 21.1 | 15.7 / 17.7 | 24.4 / 33.9 | 22.3 / 27.5 |

These are local end-to-end samples, not isolated server timings or a throughput limit.
The POST includes transport and browser scheduling; visible updates also include SSE,
DOM patching and, for Balance, the projection runner. The first and last tab timings are
printed by the script; they do not establish which part of that path causes the difference.

The state cache (`Runtime::with_state_cache`, `TRIAD_STATE_CACHE=0` turns it off in bank-web)
shows no consistent advantage in this short-stream sample (at most 61 events per account).
These runs do not measure its benefit for long streams. Fan-out includes the cost of running
up to 50 browser contexts on the same machine as the server. Ten fan-out rounds make p95
the maximum sample; treat the tail numbers as descriptive, not a stable latency guarantee.

## Limits

- **Lists:** a list page reads a projection ([patterns.md](patterns.md)). It does not load
  every aggregate. `Feature` covers one aggregate per page; render list pages with `page(...)`
  in your own route.
- **Field types:** nested objects and lists cannot come from a form. Split them into simple
  fields or separate commands.
- **Uploads:** multipart forms are refused with a clear message.
- **Time travel and `ui_for`:** the dev dashboard's stream page (`/_triad/x/streams/{aggregate}/{id}?at=N`)
  replays the state at any version. `cargo triad query ui_for Account.Deposit` lists the
  views that render a command's form and their live routes, from `triad.ui.json`
  (`WebApp::ui_manifest` and `assert_ui_snapshot` in a test; see [cli.md](cli.md)).
- **Load:** the numbers above are one machine, one account and up to 50 tabs. Many accounts,
  many servers behind a load balancer, and long streams have not been measured.

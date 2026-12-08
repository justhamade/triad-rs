# ADR 0006: One dev explorer, or two

- **Status:** Accepted: option C (decided 2026-12-06, built 2026-12-08). `/_triad` is the
  model and teaching surface; `/_triad/x` is the only data explorer.
- **Date:** 2026-12-06
- **Issues:** [#41](https://github.com/justhamade/triad-rs/issues/41) (the data explorer),
  [#69](https://github.com/justhamade/triad-rs/issues/69) (review of the #57 redesign, "Second
  explorer, against ADR 0001").

## Why

The dev dashboard has two explorers over the same data, and both are mounted by
`Api::dev_dashboard()`:

| | `/_triad` (#57) | `/_triad/x` (#55) |
|---|---|---|
| How it is built | One page, routed by the URL hash, drawn by `dashboard.js` (about 1,500 lines, 106 KB) from the JSON routes under `/_triad/*` | Server-rendered Maud pages in `explore.rs` and `explore_view.rs`, with the vendored Datastar for the live tail |
| What only it has | The Model tab (scenarios as given/when/then with their code), the command Try composer, process, projection and query pages, Tour and Components frames, the event page's effect timings, the trace's flow summary | Log and Events filtered and searched **on the server** (`read_filtered`, `log_facets`, `log_histogram`), the capped live tail (eight tails, two quiet minutes), the correlation page, the find page |
| Filters on the log | In the browser, on the loaded part of the log (the last 200 positions, plus the events of a correlation in the link) | In the store, over the whole log, in pages |
| Tests | Rust tests for the JSON routes; `e2e/event-view.mjs` runs `dashboard.js` in Node with a fake DOM; `e2e/explorer.mjs` is a by-hand Playwright walk | Rust tests render the pages (`tests/explore.rs`) |

[ADR 0001](0001-web-adapter-axum-maud-datastar.md) says the UI is built on the server and the
browser receives HTML. `/_triad/x` follows it; `/_triad` is the exception, and the #69 review
asks to decide whether that exception stays.

The cost of keeping both is concrete. In the #41 and #13 work on this branch, time travel, paged
traces and typed query parameters were each built twice (a JSON route plus `dashboard.js`, and a
Maud page), with two sets of tests. Hole handling, paging and tail limits live in two places,
and a fix to one does not reach the other.

## Options

### A. Keep only the server-rendered explorer, at `/_triad`

Port what only `/_triad` has into Maud pages (Model, Try, process/projection/query pages, Tour
and Components frames), serve them at `/_triad`, keep `/_triad/*` JSON routes only where a tool
uses them, and delete `dashboard.js`.

- **For:** follows ADR 0001; one set of limits (holes, paging, tails) and one set of tests, all in
  Rust; filters and search scale to the whole log; no Node or browser needed to test it; the page
  weight is what the server sends.
- **Against:** the largest change. The Try composer builds a JSON body from the command's JSON
  Schema; in Maud that becomes a form per command (triad-rs-web already decodes forms with the
  catalog's schema, so the pieces exist, but `/_triad` serves apps without the web crate too).
  Instant client-side filtering of the loaded page is lost (each filter is a request). Links to
  `/_triad#...` (docs, bookmarks, the `#try=` links) need redirects.

### B. Keep only the hash-routed explorer, at `/_triad`

Move the server-side filtering into JSON routes (`/_triad/log` already takes `correlation` and
`causation`; add type, stream, actor, tenant, time, search and facets), have `dashboard.js` call
them, port the correlation and find pages, and delete `/_triad/x`.

- **For:** keeps the richer interactive UI that exists today; no port of the Model or Try views;
  the JSON routes are reusable by other tools (an MCP client, a CLI).
- **Against:** contradicts ADR 0001 for this surface; it needs an ADR 0001 amendment that says
  dev-only tools may be client-rendered. `dashboard.js` keeps growing, and its tests need Node
  (and a browser for anything beyond the fake DOM). The capped tail and hole handling must be
  reimplemented in JS against JSON.

### C. Keep both, with separate jobs

`/_triad` is the model and teaching surface: Guide, Model, Try, process/projection/query pages,
Tour, Components. `/_triad/x` is the only data explorer: streams, stream timeline and time
travel, events, log, trace, correlation, queries, projection rows. The data tabs in
`dashboard.js` become links into `/_triad/x`, and their JS is deleted.

- **For:** removes the duplicated data views (the part with limits and paging) without porting
  the composer; data browsing follows ADR 0001; a smaller change than A.
- **Against:** two navigation styles and two shells remain (the shared `explorer_shell` header
  helps); the data views lose client-side instant filtering; the Model page still needs JS.

### D. Keep both as they are

- **For:** no work now.
- **Against:** every explorer feature is built and tested twice; the two drift (the #69 findings
  are an example); the docs must describe both.

## What each option needs from the owner

- A or C: confirm that a server round trip per filter is fine for a dev tool.
- B: amend ADR 0001 to allow client-rendered dev tools.
- Any option: whether `/_triad/x` URLs (and `/_triad#...` hashes) must keep working after the
  change, which decides how many redirects to keep.

## Decision

**Option C**, chosen by the owner on 2026-12-06
([#41](https://github.com/justhamade/triad-rs/issues/41), [#69](https://github.com/justhamade/triad-rs/issues/69)).

- `/_triad` keeps Guide, Model (aggregates with their commands, events, errors, invariants and
  scenarios; process, projection and query pages), the command Try composer and the Components
  frame. `dashboard.js` draws only these.
- `/_triad/x` is the only data explorer: streams, the stream timeline and time travel, the event
  page, Events, Log, Trace, correlation, find, queries and projection rows. Holes, paging and
  the live-tail limits (eight tails, two quiet minutes) exist once, in Rust.
- Every data tab in the shared header (`explorer_shell`) opens `/_triad/x`, from any page.
  `Tabs::Explorer` and `Tabs::Pages` now give the same links; the parameter stays so callers
  compile.
- Old links keep working. An old hash on `/_triad` (`#streams`, `#stream/Agg/id?at=N`,
  `#event/N`, `#events`, `#log?...`, `#trace/N`, `#trace=N`, `#queries/Name`,
  `#projections/Name`) is replaced by the same view under `/_triad/x` (`dataTarget` in
  `dashboard.js`, tested in `chrome.rs`). `#event/N` opens the trace at position N, because the
  server's event page takes an event id. `/_triad#try=Agg/Cmd/id` still opens the composer.
- The JSON routes under `/_triad/*` (`/_triad/streams`, `/_triad/log`, `/_triad/trace/{position}`,
  `/_triad/projections/{name}/rows`, ...) stay: Try's id list reads `/_triad/streams`, and other
  tools can use them.
- A filter on a data page is a server round trip, which is fine for a dev tool. The loaded page
  is no longer filtered instantly in the browser.

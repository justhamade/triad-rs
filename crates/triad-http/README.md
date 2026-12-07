# triad-rs-http

The library is imported as `triad_http`.

axum routes for triad aggregates (`POST /{base}/{id}/commands`, `GET /{base}/{id}`, `GET /model`, `GET /openapi.json`) with `application/problem+json` errors.

```rust,ignore
let app = triad_http::Api::new(runtime)
    .aggregate::<Account>()   // /accounts/{id}/commands, /accounts/{id}
    .dev_dashboard()          // /_triad, for local development only
    .build();
```

Part of triad-rs. 0.2.0 is on crates.io, including `Api`, OpenAPI and the dev dashboard (0.1.0 had `aggregate_routes`, `GET /model` and problem+json). The source is https://github.com/justhamade/triad-rs.

License: MIT.

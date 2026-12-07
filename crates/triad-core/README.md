# triad-rs-core

The library is imported as `triad_core` (`use triad_core::…`).

Pure `decide`/`evolve` aggregates, declarations, given/when/then scenarios, the registry and the machine-readable model catalog, plus OpenAPI 3.1 and Mermaid output from it. `#[derive(Variants)]` and `#[derive(DomainError)]` (default `derive` feature) declare names, error codes, HTTP statuses and hints once. No async, no IO. The crate documentation has a complete, tested example.

Part of triad-rs. 0.2.1 is on crates.io. The source is https://github.com/justhamade/triad-rs. `cargo install cargo-triad` can `new`, `add`, `dev`, `--with`, `doctor`, `describe`, `check` and `query`. A 0.1.0 pin cannot compile `add`.

License: MIT.

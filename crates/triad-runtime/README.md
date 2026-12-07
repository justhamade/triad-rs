# triad-rs-runtime

The library is imported as `triad_runtime`.

Async `Runtime` that executes aggregates against a `Store` port, with an in-memory store. Fails closed on undeclared events/errors and invariant breaks.

Part of triad-rs. 0.2.1 is on crates.io, including projections, policies, timers, the state cache and the global log (0.1.0 had `Runtime`, `MemoryStore`, the `Store` port and an outbox). The source is https://github.com/justhamade/triad-rs.

License: MIT.

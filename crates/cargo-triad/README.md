# cargo-triad

`cargo triad` scaffolds a triad-rs project and runs its model gate.

Published today (crates.io 0.2.0):

```sh
cargo install cargo-triad
cargo triad new my-app
cd my-app
cargo triad add aggregate Invoice
cargo triad check --strict
```

`new` with no `--git` pins `=0.2.0` from crates.io. `--version 0.1.0` writes the previous crates; a 0.1.0 pin cannot compile `add` (`Variants` is not in that crate). `--git` uses this repository when you need work that is not yet published:

```sh
cargo install --git https://github.com/justhamade/triad-rs cargo-triad
cargo triad new my-app --git https://github.com/justhamade/triad-rs
```

License: MIT.

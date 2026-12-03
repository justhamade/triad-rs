---
description: Interview the user about a vague idea, write the domain notes under docs/domain/, then scaffold a triad-rs project, add stub scenarios and run the gate.
---

Load the `triad-discovery` skill first, then `using-triad`. Load `triad-aggregate` and `triad-scenarios` when you start writing the model.

The idea (in the user's words; may be vague): $ARGUMENTS

## Steps

1. Follow the `triad-discovery` workflow: ask one topic at a time (frame, events, glossary, aggregates and invariants, policies and read models, persistence, contexts, examples), summarise, and get a yes before moving on.
2. Write `docs/domain/glossary.md`, `events.md` and `aggregates.md` from the skill's templates. Mark policies and read models **planned**. Park unanswered questions as hot spots; do not guess.
3. Show the three files and wait for approval.
4. Run `cargo triad new <name>` (install the tool first if `cargo triad --version` fails; do not clone triad-rs), `cd <name>`, and write the aggregate and declaration.
5. Run `cargo triad check` to get the stub scenarios, replace them with scenarios from the approved examples, and loop on `cargo triad check --json --strict` until it exits 0. Then run `cargo test`.

Finish with: the aggregates and their persistence, the scenario count, what is parked as hot spots, and what is planned (not built).

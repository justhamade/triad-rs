---
description: Run the triad-rs gate and the repository checks, then fix failures by violation kind.
---

Load the `triad-cli` skill first, and `triad-scenarios` or `triad-aggregate` when fixing.

Scope (an app name, or empty for all): $ARGUMENTS

## Steps

1. For each app in scope (`bank`, `ledger`, `tasks`, or the one named), run `cargo run -q -p <app>-triad -- check --json --strict`.
2. Group `violations[]` by `kind` and fix them:
   - `command_without_scenario`, `todo_scenario_name`, `*_never_exercised`, `*_never_emitted` → add or rename scenarios;
   - `command_not_declared`, `event_not_declared`, `declared_without_variant`, `dangling_reference`, `error_declaration_mismatch` → fix `declaration()` (stubs are attached);
   - `scenario_failed` → read `message` and `source`, and fix the code or the expectation;
   - `invalid_error_code`, `reserved_error_code`, `duplicate_*`, `invalid_name` → rename.
3. Run `scripts/check.sh; echo "exit $?"`. It must print `ALL CHECKS PASSED` and `exit 0`. On failure, the first failing step (fmt, clippy, tests or the denylist) is printed above the exit line.
4. If docs or examples changed, also run `scripts/check-docs.sh; echo "exit $?"`.

Report what failed, what you changed, and the final exit codes.

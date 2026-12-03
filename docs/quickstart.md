# Quickstart (10 minutes)

The goal: run the gate, ask the model questions, and send commands to a live service. You need only Rust: no database, no Docker, no AWS.

Everything on this page **works today**. All of the output below was produced by actually running these commands on 2026-12-03.

## 0. Prerequisites

- Rust stable via [rustup](https://rustup.rs). The repo pins `stable` in `rust-toolchain.toml`.
  - MSRV is 1.85 for the core.
  - `bank-server` needs 1.88+ because of the AWS SDK.
- Git access to `github.com/justhamade/triad-rs` (private for now).

```sh
git clone https://github.com/justhamade/triad-rs
cd triad-rs
```

## 1. Run everything the CI runs

```sh
scripts/check.sh
```

This runs `cargo fmt --check`, `clippy -D warnings`, every test, and the dependency denylist. The last line should be:

```text
ALL CHECKS PASSED
```

The first run compiles the AWS SDK and takes a few minutes.

## 2. Look at the model

The bank example registers one aggregate. Every app has its own tiny `triad` binary (`bank-triad`), so the commands look like this:

```console
$ cargo run -q -p bank-triad -- describe
bank (fnv1a64:884fa0dd74f57143)
- Account [event_sourced]: A customer's bank account. The balance may go negative down to the overdraft limit.
    commands: Open, Deposit, Withdraw
    events:   Opened, Deposited, Withdrawn
scenario coverage: 3/3
```

## 3. Run the gate

```console
$ cargo run -q -p bank-triad -- check --strict
12 scenarios, 0 failed, PASS
```

Exit codes: `0` pass, `1` gate failed, `2` usage error.

## 4. Ask questions the way an agent would

```console
$ cargo run -q -p bank-triad -- query uncovered_commands
[]
```

`[]` means every command has a scenario. Two more you will use:

```sh
cargo run -q -p bank-triad -- query scenarios_for Account.Withdraw
cargo run -q -p bank-triad -- describe --json --no-schemas    # the whole model as JSON
```

`--json` output is meant for tools; [cli.md](cli.md) shows each format.

## 5. Run it as a service

```sh
cargo run -p bank-server
```

With no `DATABASE_URL`, it uses an in-memory store and says so in its JSON log. In a second terminal:

```sh
curl -s -X POST localhost:8080/accounts/acc-1/commands \
  -H 'content-type: application/json' \
  -d '{"Open":{"owner":"ada","overdraft_limit_cents":0}}'
curl -s -X POST localhost:8080/accounts/acc-1/commands \
  -H 'content-type: application/json' -d '{"Deposit":{"amount_cents":500}}'
curl -s -X POST localhost:8080/accounts/acc-1/commands \
  -H 'content-type: application/json' -d '{"Withdraw":{"amount_cents":9999}}'
curl -s localhost:8080/accounts/acc-1
```

The rejected withdrawal comes back as `422 application/problem+json`. The status and the hint come from the aggregate's declaration, and `error` is the serialized domain error, so the hint's `available_cents` is a real field:

```json
{"code":"account.insufficient_funds","detail":"withdrawing 9999 exceeds available 500","error":{"InsufficientFunds":{"available_cents":500,"requested_cents":9999}},"hint":"Retry with an amount <= available_cents in the error.","status":422,"title":"Unprocessable Entity","type":"about:blank"}
```

Stop the server with Ctrl-C (it shuts down gracefully).

## Where next

| You want to… | Read |
|---|---|
| Build your own aggregate step by step | [tutorial.md](tutorial.md) |
| Understand the moving parts | [concepts.md](concepts.md) |
| Use Postgres, Ministack, Docker or AWS | [infra.md](infra.md) |
| Let Claude Code or another agent do the work | [ai-agent-guide.md](ai-agent-guide.md), [skills.md](skills.md) |
| Know what's real and what's not | [status.md](status.md) |

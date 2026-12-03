# Skills for AI coding agents

triad-rs ships a **Claude Code plugin** in [`plugin/`](../plugin). It follows the same layout as the [TriadJS plugin](https://github.com/justhamade/triadjs/tree/main/plugin). Skills are Markdown files with frontmatter. An agent loads one when the task matches its description, so the agent only reads what the task needs.

The skills describe **only commands that work today**. Each one lists what is planned so the agent does not invent it.

## Skills

| Skill | Load it when… |
|---|---|
| [`using-triad`](../plugin/skills/using-triad/SKILL.md) | Anything about triad-rs: the entry point, the golden rules and a map of the other skills |
| [`triad-aggregate`](../plugin/skills/triad-aggregate/SKILL.md) | Writing or changing an aggregate: state, commands, events, errors, `decide`/`evolve`, the declaration, invariants |
| [`triad-scenarios`](../plugin/skills/triad-scenarios/SKILL.md) | Writing scenarios (given/when/then), reading gate failures, strict coverage |
| [`triad-cli`](../plugin/skills/triad-cli/SKILL.md) | `describe`, `check`, `query`; exit codes; the JSON shapes |
| [`triad-infra`](../plugin/skills/triad-infra/SKILL.md) | Runtime, stores, HTTP, Postgres, Ministack, Docker, Terraform |
| [`triad-testing-sim`](../plugin/skills/triad-testing-sim/SKILL.md) | The test layers that exist today and what to use until property tests and simulation are built |

## Slash commands

| Command | Does |
|---|---|
| `/triad-rs:new` | Scaffold a new domain crate, a `*-triad` binary and tests, then run the gate |
| `/triad-rs:aggregate` | Add an aggregate to an app, or a command to an aggregate |
| `/triad-rs:scenario` | Add scenarios for a command until `check --strict` passes |
| `/triad-rs:check` | Run the gate and `scripts/check.sh`, and fix the failures by kind |
| `/triad-rs:deploy` | Walk through local, Ministack, Docker or AWS. It never applies to AWS without explicit approval |

## Installing

**Claude Code, from this repository** (it is a marketplace, like TriadJS):

```text
/plugin marketplace add justhamade/triad-rs
/plugin install triad-rs@triad-rs
```

The repository is private, so Claude Code needs git access to it.

**Local clone (plugin development):**

```sh
ln -s "$PWD/plugin" ~/.claude/plugins/triad-rs
```

**Other agents** (Codex, Cursor, …): no plugin system is needed.

- They read [`AGENTS.md`](../AGENTS.md) at the repository root.
- Point them at [ai-agent-guide.md](ai-agent-guide.md).
- The `SKILL.md` files are plain Markdown, so you can also paste or reference them directly.

**Not verified:** installing the plugin into Claude Code. The files follow the TriadJS plugin's structure and their frontmatter is checked by `scripts/check-docs.sh`, but no Claude Code session has loaded them yet.

## Keeping skills honest

When a feature moves from planned to working:

1. Update [status.md](status.md).
2. Update the skill that covers it, with a real command and real output.
3. Run `scripts/check-docs.sh`. It checks links, the skill frontmatter (`name` and `description`) and that every skill is listed on this page.

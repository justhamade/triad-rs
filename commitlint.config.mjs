/** Conventional Commits for triad-rs. Used by the commitlint CI workflow and locally. */
export default {
  extends: ["@commitlint/config-conventional"],
  rules: {
    // Types: feat, fix, docs, style, refactor, perf, test, build, ci, chore, revert.
    "type-enum": [
      2,
      "always",
      [
        "feat",
        "fix",
        "docs",
        "style",
        "refactor",
        "perf",
        "test",
        "build",
        "ci",
        "chore",
        "revert",
      ],
    ],
    // Known scopes; a missing or new scope is a warning so the list can grow.
    "scope-enum": [
      1,
      "always",
      [
        "core",
        "cli",
        "runtime",
        "store-postgres",
        "http",
        "cargo-triad",
        "examples",
        "docker",
        "aws-deploy",
        "plugin",
        "docs",
        "ci",
        // Dependabot commit titles use these (`build(deps):`, `ci(deps):`).
        "deps",
        "deps-dev",
      ],
    ],
    // git-cliff and release-plz need the type (cliff.toml groups by it) and the
    // blank lines (without them a `BREAKING CHANGE:` footer is not parsed and the
    // bump is too small). Those stay errors; the rest is style.
    // Any case in the summary ("docs: ADR 12 ..." is fine).
    "subject-case": [0],
    // A trailing full stop is allowed.
    "subject-full-stop": [0],
    // A long header warns. Body and footer line length (Dependabot's release-note
    // links) are not checked.
    "header-max-length": [1, "always", 100],
    "body-max-line-length": [0],
    "footer-max-line-length": [0],
    "body-leading-blank": [2, "always"],
    "footer-leading-blank": [2, "always"],
  },
};

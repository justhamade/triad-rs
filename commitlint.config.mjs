/** Conventional Commits for triad-rs. Used by the commitlint CI workflow and locally. */
export default {
  extends: ["@commitlint/config-conventional"],
  // Dependabot writes its own messages (`build(deps):`, `ci(deps):`, long link
  // lines). Skip them rather than fail a pull request nobody can reword.
  ignores: [(message) => message.includes("Signed-off-by: dependabot[bot]")],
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
    // Only the type has to be right: git-cliff and release-plz group commits by
    // it (cliff.toml). The rest is style, so it warns or is off.
    // Any case in the summary ("docs: ADR 12 ..." is fine).
    "subject-case": [0],
    // A trailing full stop is allowed.
    "subject-full-stop": [0],
    // Long headers, bodies and footers (Dependabot's release-note links) warn.
    "header-max-length": [1, "always", 100],
    "body-max-line-length": [0],
    "footer-max-line-length": [0],
    "body-leading-blank": [1, "always"],
    "footer-leading-blank": [1, "always"],
  },
};

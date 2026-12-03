//! `cargo triad new <name>`: write a standalone project from the embedded templates.

use std::fs;
use std::path::{Path, PathBuf};

/// Default git source for `triad-core` / `triad-cli` until the crates are published.
pub const DEFAULT_GIT: &str = "https://github.com/justhamade/triad-rs";

/// Where the generated project gets `triad-core` and `triad-cli` from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A git dependency, optionally pinned (`branch`, `tag` or `rev`).
    Git {
        /// Repository URL.
        url: String,
        /// `(key, value)` such as `("branch", "main")`.
        pin: Option<(String, String)>,
    },
    /// Local checkout of triad-rs (used by tests and CI; hidden flag).
    Path(PathBuf),
    /// A crates.io version requirement.
    Version(String),
}

impl Source {
    fn dependency(&self, name: &str) -> String {
        match self {
            Self::Git { url, pin } => match pin {
                Some((k, v)) => format!("{name} = {{ git = \"{url}\", {k} = \"{v}\" }}"),
                None => format!("{name} = {{ git = \"{url}\" }}"),
            },
            Self::Path(root) => {
                format!(
                    "{name} = {{ path = \"{}\" }}",
                    root.join("crates").join(name).display()
                )
            }
            Self::Version(v) => format!("{name} = \"{v}\""),
        }
    }

    fn describe(&self) -> String {
        match self {
            Self::Git { url, pin } => match pin {
                Some((k, v)) => format!("git {url} ({k} {v})"),
                None => format!("git {url}"),
            },
            Self::Path(root) => format!("path {}", root.display()),
            Self::Version(v) => format!("crates.io {v}"),
        }
    }
}

/// Skills copied into `.claude/skills/` of every new project (kept in sync with
/// `plugin/skills` by `scripts/sync-cargo-triad-templates.sh` and a test).
pub const SKILLS: &[(&str, &str)] = &[
    (
        "triad-aggregate",
        include_str!("../templates/skills/triad-aggregate/SKILL.md"),
    ),
    (
        "triad-cli",
        include_str!("../templates/skills/triad-cli/SKILL.md"),
    ),
    (
        "triad-discovery",
        include_str!("../templates/skills/triad-discovery/SKILL.md"),
    ),
    (
        "triad-infra",
        include_str!("../templates/skills/triad-infra/SKILL.md"),
    ),
    (
        "triad-migration",
        include_str!("../templates/skills/triad-migration/SKILL.md"),
    ),
    (
        "triad-scenarios",
        include_str!("../templates/skills/triad-scenarios/SKILL.md"),
    ),
    (
        "triad-testing-sim",
        include_str!("../templates/skills/triad-testing-sim/SKILL.md"),
    ),
    (
        "using-triad",
        include_str!("../templates/skills/using-triad/SKILL.md"),
    ),
];

const FILES: &[(&str, &str)] = &[
    ("Cargo.toml", include_str!("../templates/Cargo.toml.tmpl")),
    ("src/lib.rs", include_str!("../templates/src/lib.rs.tmpl")),
    (
        "src/bin/triad.rs",
        include_str!("../templates/src/bin/triad.rs.tmpl"),
    ),
    (
        "tests/spec.rs",
        include_str!("../templates/tests/spec.rs.tmpl"),
    ),
    ("AGENTS.md", include_str!("../templates/AGENTS.md.tmpl")),
    ("CLAUDE.md", include_str!("../templates/CLAUDE.md.tmpl")),
    ("README.md", include_str!("../templates/README.md.tmpl")),
    (".gitignore", include_str!("../templates/gitignore.tmpl")),
];

/// Names that would shadow crates the project depends on, or std crates.
const RESERVED: &[&str] = &[
    "triad",
    "triad-core",
    "triad-cli",
    "std",
    "core",
    "alloc",
    "test",
    "serde",
    "schemars",
    "thiserror",
];

/// Validates a package name for `cargo triad new`.
///
/// # Errors
/// Returns a message when the name is empty, too long, not `[a-z][a-z0-9_-]*`, or reserved.
pub fn validate_name(name: &str) -> Result<(), String> {
    let mut chars = name.chars();
    let first = chars.next().ok_or("the project name is empty")?;
    if !first.is_ascii_lowercase() {
        return Err(format!(
            "`{name}`: a project name starts with a lowercase letter (a-z)"
        ));
    }
    if let Some(bad) = name
        .chars()
        .find(|c| !(c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-' || *c == '_'))
    {
        return Err(format!(
            "`{name}`: `{bad}` is not allowed; use lowercase letters, digits, `-` and `_`"
        ));
    }
    if name.len() > 64 {
        return Err(format!("`{name}`: at most 64 characters"));
    }
    if RESERVED.contains(&name) {
        return Err(format!(
            "`{name}` is reserved (it would clash with a dependency); pick another name"
        ));
    }
    Ok(())
}

/// Replaces the `{{placeholders}}` of a template.
#[must_use]
pub fn render(template: &str, name: &str, deps: &str) -> String {
    template
        .replace("{{name}}", name)
        .replace("{{ident}}", &name.replace('-', "_"))
        .replace("{{deps}}", deps)
}

/// Writes the project into `dir` (which must not exist).
///
/// # Errors
/// Filesystem errors, or `dir` already exists.
pub fn write_project(dir: &Path, name: &str, source: &Source) -> Result<Vec<PathBuf>, String> {
    if dir.exists() {
        return Err(format!(
            "`{}` already exists; choose another name or remove it",
            dir.display()
        ));
    }
    let deps = format!(
        "{}\n{}",
        source.dependency("triad-core"),
        source.dependency("triad-cli")
    );
    let mut written = Vec::new();
    let mut put = |relative: String, content: String| -> Result<(), String> {
        let path = dir.join(&relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        fs::write(&path, content).map_err(|e| format!("{}: {e}", path.display()))?;
        written.push(PathBuf::from(relative));
        Ok(())
    };
    for (relative, template) in FILES {
        put((*relative).to_owned(), render(template, name, &deps))?;
    }
    for (skill, body) in SKILLS {
        put(
            format!(".claude/skills/{skill}/SKILL.md"),
            (*body).to_owned(),
        )?;
    }
    Ok(written)
}

/// Usage text for `cargo triad new --help`.
pub const NEW_HELP: &str = "\
cargo triad new: create a standalone triad-rs project

USAGE
  cargo triad new <name> [source options]

NAME is a lowercase Rust package name (letters, digits, `-` or `_`, starting with a letter).
It is created as ./<name>; an existing directory is never overwritten.

Source options: where the new project gets `triad-core` and `triad-cli`:
  --git URL                  default: https://github.com/justhamade/triad-rs
  --branch B | --tag T | --rev SHA
                             pin the git dependency (default: the repository's default branch)
  --version VERSION          crates.io version, once the crates are published (planned: not yet)
";

/// `cargo triad new <name> [options]`.
///
/// # Errors
/// Usage errors and filesystem errors, as a message for the user.
pub fn run(args: &[String]) -> Result<u8, String> {
    let mut name: Option<String> = None;
    let mut git = DEFAULT_GIT.to_owned();
    let mut pin: Option<(String, String)> = None;
    let mut path = std::env::var_os("TRIAD_RS_PATH").map(PathBuf::from);
    let mut version: Option<String> = None;
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print!("{NEW_HELP}");
        return Ok(0);
    }
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let mut value = |flag: &str| -> Result<String, String> {
            iter.next()
                .cloned()
                .ok_or_else(|| format!("`{flag}` needs a value"))
        };
        match arg.as_str() {
            "--git" => git = value("--git")?,
            "--branch" | "--tag" | "--rev" => {
                pin = Some((arg.trim_start_matches('-').to_owned(), value(arg)?));
            }
            "--version" => version = Some(value("--version")?),
            "--path-to-triad" => path = Some(PathBuf::from(value("--path-to-triad")?)),
            flag if flag.starts_with('-') => return Err(format!("unknown option `{flag}`")),
            other if name.is_none() => name = Some(other.to_owned()),
            other => return Err(format!("unexpected argument `{other}`")),
        }
    }
    let name =
        name.ok_or("usage: cargo triad new <name> [--git URL [--branch B]] [--version V]")?;
    validate_name(&name)?;
    let source = match (path, version) {
        (Some(root), _) => {
            let root = root
                .canonicalize()
                .map_err(|e| format!("--path-to-triad {}: {e}", root.display()))?;
            if !root.join("crates/triad-core/Cargo.toml").exists() {
                return Err(format!(
                    "{} is not a triad-rs checkout (crates/triad-core is missing)",
                    root.display()
                ));
            }
            Source::Path(root)
        }
        (None, Some(v)) => Source::Version(v),
        (None, None) => Source::Git { url: git, pin },
    };
    let dir = PathBuf::from(&name);
    let written = write_project(&dir, &name, &source)?;
    println!(
        "Created `{name}` in ./{name} ({} files; triad-core and triad-cli from {}).",
        written.len(),
        source.describe()
    );
    println!("\nNext:\n  cd {name}\n  cargo triad check\n  cargo triad describe");
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_validated() {
        assert!(validate_name("my-app").is_ok());
        assert!(validate_name("shop_2").is_ok());
        for bad in ["", "My-App", "2fast", "my app", "triad-core", "test", "a/b"] {
            assert!(validate_name(bad).is_err(), "{bad}");
        }
        assert!(validate_name(&"a".repeat(65)).is_err());
    }

    #[test]
    fn placeholders_are_replaced() {
        let out = render("{{name}} {{ident}}\n{{deps}}", "my-app", "x = 1");
        assert_eq!(out, "my-app my_app\nx = 1");
    }

    #[test]
    fn dependency_lines_follow_the_source() {
        let git = Source::Git {
            url: "https://example.com/r".into(),
            pin: Some(("rev".into(), "abc".into())),
        };
        assert_eq!(
            git.dependency("triad-core"),
            r#"triad-core = { git = "https://example.com/r", rev = "abc" }"#
        );
        assert_eq!(
            Source::Version("0.1".into()).dependency("triad-cli"),
            r#"triad-cli = "0.1""#
        );
        assert!(
            Source::Path(PathBuf::from("/x"))
                .dependency("triad-core")
                .contains(r#"path = "/x/crates/triad-core""#)
        );
    }
}

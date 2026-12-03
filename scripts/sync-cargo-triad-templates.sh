#!/usr/bin/env bash
# Copies plugin/skills/*/SKILL.md into crates/cargo-triad/templates/skills/ so that
# `cargo triad new` can embed them (a published crate cannot reach outside its own directory).
# A test in crates/cargo-triad checks that the copies are identical to the plugin skills.
set -euo pipefail
cd "$(dirname "$0")/.."
rm -rf crates/cargo-triad/templates/skills
for dir in plugin/skills/*/; do
  name="$(basename "$dir")"
  mkdir -p "crates/cargo-triad/templates/skills/$name"
  cp "$dir/SKILL.md" "crates/cargo-triad/templates/skills/$name/SKILL.md"
done
echo "synced $(ls plugin/skills | wc -l) skills; update SKILLS in crates/cargo-triad/src/scaffold.rs if the list changed"

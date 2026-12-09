#!/usr/bin/env bash
# The terminal half of the #16 demo (steps 1, 2 and 4), as recorded in docs/web.md.
#
# Run it in a fresh, committed `cargo triad new my-app --with web` project with `cargo-triad` on
# PATH. Build once first so the recording does not show a cold build. To record:
#
#   asciinema rec --cols 118 --rows 32 -i 2 -c "path/to/terminal.sh" terminal.cast
#
# Every edit is a real edit to the project. Steps 1 and 2 are committed; the broken edits in
# step 4 are reverted with `git checkout` before the next one.
set -u
export CARGO_TERM_COLOR=always

say() { printf '\n\033[1;36m# %s\033[0m\n' "$*"; sleep 1.2; }
type_cmd() {
  printf '\033[1;32m$\033[0m '
  local s="$*"
  for ((i = 0; i < ${#s}; i++)); do printf '%s' "${s:i:1}"; sleep 0.025; done
  printf '\n'
  sleep 0.3
}
run() { type_cmd "$*"; eval "$*"; sleep 1.5; }

clear
say "A fresh project from the published tool: cargo triad new my-app --with web"
run "cargo triad --version"

# ---- 1. The business rule first -------------------------------------------------------
say "1. Write the rule first: a title longer than 80 characters is rejected"
python3 - <<'EOF'
import pathlib
p = pathlib.Path("src/lib.rs"); s = p.read_text()
anchor = '            Self::scenario("Creating an existing task is rejected")'
new = '''            Self::scenario("A title longer than 80 characters is rejected")
                .when(C::Create {
                    title: "x".repeat(81),
                })
                .then_error("task.invalid_title"),
'''
assert anchor in s
p.write_text(s.replace(anchor, new + anchor, 1))
EOF
run "git diff -U1 src/lib.rs"
run "cargo triad check 2>&1 | grep -E 'FAIL|scenarios|expected|got' | head -8"

# ---- 2. The pure logic ------------------------------------------------------------------
say "2. Change the pure logic in decide: no database, no HTTP, no async"
sed -i 's/if length == 0 || length > 200 {/if length == 0 || length > 80 {/; s/title must be 1 to 200 characters/title must be 1 to 80 characters/; s/Send a title of 1 to 200 characters./Send a title of 1 to 80 characters./; s/(1 to 200 characters)/(1 to 80 characters)/; s/or longer than 200 characters/or longer than 80 characters/' src/lib.rs
run "git diff -U0 src/lib.rs | grep -E '^[-+] .*(200|80)' | grep -v repeat"
run "cargo triad check 2>&1 | tail -2"
git add -A && git -c user.name=demo -c user.email=demo@example.com commit -qm "Titles are at most 80 characters"

# ---- 4. Rename something and let the tools catch it ----------------------------------------
say "4a. Rename a state field (Task.title -> Task.name). The compiler points at the view"
sed -i 's/    pub title: String,/    pub name: String,/; s/self\.title\.clone_from(title)/self.name.clone_from(title)/; s/|t| t\.title == "Buy milk"/|t| t.name == "Buy milk"/' src/lib.rs
run "cargo build -q --bin web 2>&1 | grep -E 'error\\[|-->' | head -6"
run "git checkout -q -- . && echo restored"

say "4b. Rename a command field (Create.title -> Create.name). The form check names the form"
python3 - <<'EOF'
import pathlib, re
p = pathlib.Path("src/lib.rs"); s = p.read_text()
s = s.replace('''    Create {
        /// What needs doing (1 to 80 characters).
        title: String,''', '''    Create {
        /// What needs doing (1 to 80 characters).
        name: String,''')
s = s.replace("(Status::New, TaskCommand::Create { title }) =>", "(Status::New, TaskCommand::Create { name: title }) =>")
s = re.sub(r"C::Create \{\n(\s+)title:", r"C::Create {\n\1name:", s)
p.write_text(s)
EOF
run "cargo test -q --bin web 2>&1 | grep -E 'do not match|form for|FAILED' | grep -v assert_forms | head -4"
run "git checkout -q -- . && echo restored"

say "Done. The browser half (step 3) is the two-window recording."
sleep 2

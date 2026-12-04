#!/usr/bin/env python3
"""Reject a new triad-rs migration that is not safe for a rolling upgrade.

A new file under crates/triad-store-postgres/migrations/ may add tables, columns
and indexes. DROP, RENAME, ALTER COLUMN ... TYPE and UPDATE ... payload are
refused unless the file carries this comment, which marks the second release of
a two-release removal (see CONTRIBUTING.md):

    -- triad-migration: reviewed

Migrations that already existed when this check was added are the baseline.
The checksum test refuses edits to them; this script does not re-judge their
SQL. Every later file is checked, including after its checksum is recorded.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MIGRATIONS = ROOT / "crates" / "triad-store-postgres" / "migrations"
MARKER = "-- triad-migration: reviewed"

# Files present when the additive check landed. Do not add new names here.
BASELINE = {
    "20261203000001_triad_store.sql",
    "20261203000002_outbox_claim.sql",
    "20261203000003_event_log.sql",
    "20261203000004_followers.sql",
    "20261204000005_event_ids_and_outbox.sql",
    "20261204000006_log_notify.sql",
}

# (pattern, label). Applied to SQL with comments removed, one statement at a time.
PATTERNS = (
    (re.compile(r"\bDROP\b", re.I), "DROP"),
    (re.compile(r"\bRENAME\b", re.I), "RENAME"),
    (re.compile(r"\bALTER\s+COLUMN\b.*\bTYPE\b", re.I | re.S), "ALTER COLUMN ... TYPE"),
    (re.compile(r"\bUPDATE\b.*\bpayload\b", re.I | re.S), "UPDATE ... payload"),
)


def strip_comments(sql: str) -> str:
    sql = re.sub(r"/\*.*?\*/", " ", sql, flags=re.S)
    return re.sub(r"--.*?$", " ", sql, flags=re.M)


def violations(sql: str) -> list[str]:
    """Names of forbidden constructs in `sql`, comments ignored."""
    body = strip_comments(sql)
    found: list[str] = []
    for statement in body.split(";"):
        for pattern, label in PATTERNS:
            if pattern.search(statement) and label not in found:
                found.append(label)
    return found


def self_test() -> None:
    assert violations("ALTER TABLE t DROP COLUMN c") == ["DROP"]
    assert violations("DROP TRIGGER IF EXISTS t ON triad_log") == ["DROP"]
    assert violations("ALTER TABLE t RENAME COLUMN a TO b") == ["RENAME"]
    assert violations("ALTER TABLE t ALTER COLUMN a TYPE text") == ["ALTER COLUMN ... TYPE"]
    assert violations("UPDATE triad_events SET payload = '{}'") == ["UPDATE ... payload"]
    assert violations("ALTER TABLE t ADD COLUMN IF NOT EXISTS a INT") == []
    assert violations("CREATE INDEX IF NOT EXISTS i ON t (a)") == []
    assert violations("-- DROP TABLE t\nCREATE TABLE t (a INT)") == []
    assert violations("/* RENAME */ CREATE TABLE t (a INT)") == []
    # The marker is a comment, so it does not itself count as SQL.
    assert MARKER.startswith("-- ")


def check() -> list[str]:
    errors = []
    files = sorted(MIGRATIONS.glob("*.sql"))
    if not files:
        return [f"no migrations found in {MIGRATIONS}"]
    for path in files:
        name = path.name
        text = path.read_text()
        if MARKER in text or name in BASELINE:
            continue
        found = violations(text)
        if found:
            errors.append(
                f"{path.relative_to(ROOT)}: non-additive SQL ({', '.join(found)}). "
                "Add a new forward-only migration, or, for the second release of a "
                f"two-release removal, put `{MARKER}` in the file after review."
            )
    return errors


def main() -> int:
    self_test()
    errors = check()
    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1
    print(f"migration SQL is additive ({len(list(MIGRATIONS.glob('*.sql')))} files)")
    return 0


if __name__ == "__main__":
    sys.exit(main())

//! The committed `triad.model.json` must match the code. On mismatch the failure is a structural
//! diff. A breaking stored-event change, or a projection whose row type changed without a higher
//! version, is called out separately, and `TRIAD_UPDATE=1` refuses to record it.
//! Regenerate with `TRIAD_UPDATE=1 cargo test -p pawtrace --test snapshot`.

use std::path::Path;

#[test]
fn committed_model_matches_the_code() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("triad.model.json");
    triad_core::assert_model_snapshot(
        &pawtrace::app().catalog(),
        &path,
        "cargo run -q -p pawtrace-triad -- describe --json --no-locations > demo/pawtrace/pawtrace/triad.model.json",
    );
}

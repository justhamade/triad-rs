//! Pawtrace: a pet shop and its back office, as a pure domain.

use triad_core::App;

/// The application: every aggregate, projection, query and process.
#[must_use]
pub fn app() -> App {
    App::new("pawtrace")
}

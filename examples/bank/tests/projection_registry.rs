//! One projection block per row type per process. Its own test binary, because it installs a
//! second block for `AccountBalance` on purpose.

use bank::{AccountBalance, account_balance};
use triad_core::App;

#[test]
fn a_second_different_block_for_one_row_type_is_a_registration_error() {
    let first = bank::app();
    assert_eq!(first.catalog().registration_errors, Vec::<String>::new());
    // Building the app again installs the same block: not a conflict.
    let again = bank::app();
    assert_eq!(again.catalog().registration_errors, Vec::<String>::new());

    let other = App::new("other").projection_block(account_balance().doc("A different fold."));
    let errors = other.catalog().registration_errors;
    assert!(
        errors.iter().any(|error| error.contains(
            "projection `AccountBalance` is already installed in this process with a different block"
        )),
        "{errors:?}"
    );
    // The first block is still the one the row folds with.
    assert_eq!(
        <AccountBalance as triad_core::Projection>::doc(),
        "One row per account: owner, balance and overdraft limit."
    );
}

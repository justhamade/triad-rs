//! Follow-ups: one row per scheduled call or email.

use triad_core::blocks::{Projection, projection};
use triad_core::prelude::*;

use crate::follow_up::{Completed, FollowUpEvent, Scheduled};

/// A follow-up as the CRM lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FollowUpRow {
    /// Customer.
    pub customer_id: String,
    /// Due date, `YYYY-MM-DD`.
    pub due_on: String,
    /// What to do.
    pub note: String,
    /// Who scheduled it.
    pub owner: String,
    /// Done.
    pub done: bool,
    /// What happened.
    pub outcome: String,
}

/// One row per follow-up.
pub fn follow_up_view() -> Projection<FollowUpRow> {
    projection::<FollowUpRow>("FollowUpView")
        .doc("One row per follow-up: customer, due date, note and outcome.")
        .lifecycle(Lifecycle::Background)
        .on::<Scheduled, _>(|row, e| {
            row.customer_id.clone_from(&e.customer_id);
            row.due_on.clone_from(&e.due_on);
            row.note.clone_from(&e.note);
            row.owner.clone_from(&e.owner);
        })
        .on::<Completed, _>(|row, e| {
            row.done = true;
            row.outcome.clone_from(&e.outcome);
        })
        .behaviors(|scenario| {
            vec![
                scenario("a follow-up scheduled and done")
                    .given::<crate::follow_up::FollowUp>(
                        "fu_1",
                        FollowUpEvent::from(Scheduled {
                            customer_id: "cus_1".into(),
                            due_on: "2026-12-12".into(),
                            note: "Call".into(),
                            owner: "Sam".into(),
                        }),
                    )
                    .given::<crate::follow_up::FollowUp>(
                        "fu_1",
                        FollowUpEvent::from(Completed {
                            outcome: "Happy".into(),
                            at_ms: 1,
                        }),
                    )
                    .then_row(
                        "fu_1",
                        FollowUpRow {
                            customer_id: "cus_1".into(),
                            due_on: "2026-12-12".into(),
                            note: "Call".into(),
                            owner: "Sam".into(),
                            done: true,
                            outcome: "Happy".into(),
                        },
                    ),
            ]
        })
}

triad_core::bind_projection!(FollowUpRow, "FollowUpView", 1);

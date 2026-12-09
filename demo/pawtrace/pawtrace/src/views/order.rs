//! Orders: one row per order, with its steps.

use triad_core::blocks::{Projection, projection};
use triad_core::prelude::*;

use crate::order::{
    Cancelled, Delivered, OrderEvent, OrderStatus, Paid, Placed, Shipped, placed_from, sample_place,
};
use crate::payment::{Approved, Declined, PaymentEvent, PaymentStatus, Requested, TimedOut};
use crate::shared::{Delivery, Line};

/// One step of an order's life, for the timeline.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Step {
    /// What happened.
    pub label: String,
    /// The event behind it (`Order.Placed`).
    pub event: String,
    /// When.
    pub at_ms: i64,
}

/// An order with its payment, as the customer and the back office see it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct OrderRow {
    /// Where it is.
    pub status: OrderStatus,
    /// The cart it came from.
    pub cart_id: String,
    /// Customer.
    pub customer_id: String,
    /// Full name.
    pub name: String,
    /// Email.
    pub email: String,
    /// Street address.
    pub address: String,
    /// City.
    pub city: String,
    /// Postal code.
    pub postal_code: String,
    /// Delivery choice.
    pub delivery: Delivery,
    /// Lines.
    pub lines: Vec<Line>,
    /// Sum of lines, in cents.
    pub subtotal_cents: u64,
    /// Shipping, in cents.
    pub shipping_cents: u64,
    /// Total, in cents.
    pub total_cents: u64,
    /// Card's last four digits.
    pub card_last4: String,
    /// Payment result.
    pub payment: PaymentStatus,
    /// Why it was declined or cancelled.
    pub problem: Option<String>,
    /// Carrier, once shipped.
    pub carrier: Option<String>,
    /// When it was placed.
    pub placed_at: i64,
    /// When it was paid.
    pub paid_at: Option<i64>,
    /// Every step so far.
    pub steps: Vec<Step>,
}

fn step(row: &mut OrderRow, label: &str, event: &str, at_ms: i64) {
    row.steps.push(Step {
        label: label.into(),
        event: event.into(),
        at_ms,
    });
}

/// One row per order: the order and its payment (same stream id).
pub fn order_view() -> Projection<OrderRow> {
    projection::<OrderRow>("OrderView")
        .doc("One row per order: lines, totals, address, payment and every step with its time.")
        .lifecycle(Lifecycle::Background)
        .on::<Placed, _>(|row, e| {
            row.status = OrderStatus::Placed;
            row.cart_id.clone_from(&e.cart_id);
            row.customer_id.clone_from(&e.customer_id);
            row.name.clone_from(&e.name);
            row.email.clone_from(&e.email);
            row.address.clone_from(&e.address);
            row.city.clone_from(&e.city);
            row.postal_code.clone_from(&e.postal_code);
            row.delivery = e.delivery;
            row.lines.clone_from(&e.lines);
            row.subtotal_cents = e.subtotal_cents;
            row.shipping_cents = e.shipping_cents;
            row.total_cents = e.subtotal_cents + e.shipping_cents;
            row.card_last4.clone_from(&e.card_last4);
            row.placed_at = e.at_ms;
            step(row, "Order placed", "Order.Placed", e.at_ms);
        })
        // region: tour-order-fold
        .on::<Requested, _>(|row, e| {
            row.payment = PaymentStatus::Requested;
            step(row, "Awaiting approval", "Payment.Requested", e.at_ms);
        })
        .on::<Approved, _>(|row, e| {
            row.payment = PaymentStatus::Approved;
            step(row, "Card approved", "Payment.Approved", e.at_ms);
        })
        .on::<Declined, _>(|row, e| {
            row.payment = PaymentStatus::Declined;
            row.problem = Some(e.reason.clone());
            step(row, "Card declined", "Payment.Declined", e.at_ms);
        })
        .on::<TimedOut, _>(|row, e| {
            row.payment = PaymentStatus::TimedOut;
            row.problem = Some("The card provider did not answer in time.".into());
            step(row, "Payment timed out", "Payment.TimedOut", e.at_ms);
        })
        .on::<Paid, _>(|row, e| {
            row.status = OrderStatus::Paid;
            row.paid_at = Some(e.at_ms);
            step(row, "Paid", "Order.Paid", e.at_ms);
        })
        .on::<Cancelled, _>(|row, e| {
            row.status = OrderStatus::Cancelled;
            // Keep a specific payment failure; cancellation fills in only a missing reason.
            row.problem.get_or_insert_with(|| e.reason.clone());
            step(
                row,
                if e.retry {
                    "Cancelled, cart reopened"
                } else {
                    "Cancelled, stock released"
                },
                "Order.Cancelled",
                e.at_ms,
            );
        })
        // endregion
        .on::<Shipped, _>(|row, e| {
            row.status = OrderStatus::Shipped;
            row.carrier = Some(e.carrier.clone());
            step(
                row,
                &format!("Shipped with {}", e.carrier),
                "Order.Shipped",
                e.at_ms,
            );
        })
        .on::<Delivered, _>(|row, e| {
            row.status = OrderStatus::Delivered;
            step(row, "Delivered", "Order.Delivered", e.at_ms);
        })
        .behaviors(|scenario| {
            let placed: OrderEvent = placed_from(&sample_place(), 10).into();
            let paid: OrderEvent =
                crate::order::sample_paid(sample_place().lines, 6_499, 12).into();
            let mut expected = order_row_placed();
            expected.status = OrderStatus::Delivered;
            expected.payment = PaymentStatus::Approved;
            expected.paid_at = Some(12);
            expected.carrier = Some("Canada Post".into());
            expected.steps = vec![
                Step {
                    label: "Order placed".into(),
                    event: "Order.Placed".into(),
                    at_ms: 10,
                },
                Step {
                    label: "Card approved".into(),
                    event: "Payment.Approved".into(),
                    at_ms: 11,
                },
                Step {
                    label: "Paid".into(),
                    event: "Order.Paid".into(),
                    at_ms: 12,
                },
                Step {
                    label: "Shipped with Canada Post".into(),
                    event: "Order.Shipped".into(),
                    at_ms: 13,
                },
                Step {
                    label: "Delivered".into(),
                    event: "Order.Delivered".into(),
                    at_ms: 14,
                },
            ];
            let mut declined = order_row_placed();
            declined.status = OrderStatus::Cancelled;
            declined.payment = PaymentStatus::Declined;
            declined.problem = Some("Card issuer declined the charge".into());
            declined.steps = vec![
                Step {
                    label: "Order placed".into(),
                    event: "Order.Placed".into(),
                    at_ms: 10,
                },
                Step {
                    label: "Card declined".into(),
                    event: "Payment.Declined".into(),
                    at_ms: 11,
                },
                Step {
                    label: "Cancelled, cart reopened".into(),
                    event: "Order.Cancelled".into(),
                    at_ms: 12,
                },
            ];
            vec![
                scenario("an order paid, shipped and delivered")
                    .given::<crate::order::Order>("ord_1", placed.clone())
                    .given::<crate::payment::Payment>(
                        "ord_1",
                        PaymentEvent::from(Approved {
                            amount_cents: 6_499,
                            card_last4: "4242".into(),
                            at_ms: 11,
                        }),
                    )
                    .given::<crate::order::Order>("ord_1", paid)
                    .given::<crate::order::Order>(
                        "ord_1",
                        OrderEvent::from(Shipped {
                            carrier: "Canada Post".into(),
                            at_ms: 13,
                        }),
                    )
                    .given::<crate::order::Order>(
                        "ord_1",
                        OrderEvent::from(Delivered { at_ms: 14 }),
                    )
                    .then_row("ord_1", expected),
                scenario("cancellation preserves the specific payment decline reason")
                    .given::<crate::order::Order>("ord_1", placed.clone())
                    .given::<crate::payment::Payment>(
                        "ord_1",
                        PaymentEvent::from(Declined {
                            amount_cents: 6_499,
                            card_last4: "0002".into(),
                            reason: "Card issuer declined the charge".into(),
                            at_ms: 11,
                        }),
                    )
                    .given::<crate::order::Order>(
                        "ord_1",
                        OrderEvent::from(Cancelled {
                            cart_id: "cart_1".into(),
                            reason: "Card declined".into(),
                            retry: true,
                            lines: Vec::new(),
                            at_ms: 12,
                        }),
                    )
                    .then_row("ord_1", declined),
                scenario("cancellation supplies a reason when there is no payment failure")
                    .given::<crate::order::Order>("ord_1", placed.clone())
                    .given::<crate::order::Order>(
                        "ord_1",
                        OrderEvent::from(Cancelled {
                            cart_id: "cart_1".into(),
                            reason: "Customer requested cancellation".into(),
                            retry: false,
                            lines: Vec::new(),
                            at_ms: 11,
                        }),
                    )
                    .then_row("ord_1", {
                        let mut row = order_row_placed();
                        row.status = OrderStatus::Cancelled;
                        row.problem = Some("Customer requested cancellation".into());
                        row.steps.push(Step {
                            label: "Cancelled, stock released".into(),
                            event: "Order.Cancelled".into(),
                            at_ms: 11,
                        });
                        row
                    }),
                scenario("a payment can be awaiting approval or timed out")
                    .given::<crate::order::Order>("ord_2", placed)
                    .given::<crate::payment::Payment>(
                        "ord_2",
                        PaymentEvent::from(Requested {
                            amount_cents: 6_499,
                            card_last4: "0003".into(),
                            at_ms: 11,
                        }),
                    )
                    .given::<crate::payment::Payment>(
                        "ord_2",
                        PaymentEvent::from(TimedOut {
                            amount_cents: 6_499,
                            card_last4: "0003".into(),
                            at_ms: 40,
                        }),
                    )
                    .then_row("ord_2", {
                        let mut row = order_row_placed();
                        row.payment = PaymentStatus::TimedOut;
                        row.problem = Some("The card provider did not answer in time.".into());
                        row.steps.push(Step {
                            label: "Awaiting approval".into(),
                            event: "Payment.Requested".into(),
                            at_ms: 11,
                        });
                        row.steps.push(Step {
                            label: "Payment timed out".into(),
                            event: "Payment.TimedOut".into(),
                            at_ms: 40,
                        });
                        row
                    }),
            ]
        })
}

/// The order row right after the sample order is placed at 10 ms.
#[must_use]
pub fn order_row_placed() -> OrderRow {
    let p = sample_place();
    OrderRow {
        status: OrderStatus::Placed,
        cart_id: p.cart_id,
        customer_id: p.customer_id,
        name: p.name,
        email: p.email,
        address: p.address,
        city: p.city,
        postal_code: p.postal_code,
        delivery: p.delivery,
        lines: p.lines,
        subtotal_cents: p.subtotal_cents,
        shipping_cents: p.shipping_cents,
        total_cents: p.subtotal_cents + p.shipping_cents,
        card_last4: p.card_last4,
        payment: PaymentStatus::New,
        problem: None,
        carrier: None,
        placed_at: 10,
        paid_at: None,
        steps: vec![Step {
            label: "Order placed".into(),
            event: "Order.Placed".into(),
            at_ms: 10,
        }],
    }
}

triad_core::bind_projection!(OrderRow, "OrderView", 1);

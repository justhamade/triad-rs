//! Customers: one row per customer for the CRM.

use triad_core::blocks::{Projection, projection};
use triad_core::prelude::*;

use crate::customer::Registered as CustomerRegistered;
use crate::customer::{
    AddressRemoved, AddressSaved, CustomerEvent, NoteAdded, ProfileUpdated, PurchaseRecorded,
};

/// A note on a customer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Note {
    /// The note.
    pub body: String,
    /// Who wrote it.
    pub author: String,
    /// When.
    pub at_ms: i64,
}

/// A customer as the CRM shows them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CustomerRow {
    /// Account name, or the latest order's for a guest.
    pub name: String,
    /// Account email, or the latest order's for a guest.
    pub email: String,
    /// City from the latest order, or the first order's for a registered account.
    pub city: String,
    /// Paid orders.
    pub orders: u32,
    /// Lifetime spend, in cents.
    pub spent_cents: u64,
    /// First paid order.
    pub first_order_at: i64,
    /// Latest paid order.
    pub last_order_at: i64,
    /// Order ids, oldest first.
    pub order_ids: Vec<String>,
    /// Notes, oldest first.
    pub notes: Vec<Note>,
    /// Signed up, not only a guest checkout.
    pub registered: bool,
    /// Phone, possibly empty.
    pub phone: String,
    /// Address book.
    pub addresses: Vec<crate::customer::Address>,
}

/// One row per customer.
pub fn customer_view() -> Projection<CustomerRow> {
    projection::<CustomerRow>("CustomerView")
        // 2: #115 reworded the row's field docs. The schema hash includes them, so without a new
        // version a database from 0.2.1 keeps version 1 and every query answers "updating".
        .version(2)
        .doc("One row per customer: contact details, orders, lifetime spend and notes.")
        .lifecycle(Lifecycle::Background)
        .on::<PurchaseRecorded, _>(|row, e| {
            // Checkout details fill in a guest. A registered account keeps its own profile,
            // the same rule as the Customer aggregate.
            if !row.registered || row.name.is_empty() {
                row.name.clone_from(&e.name);
            }
            if !row.registered || row.email.is_empty() {
                row.email.clone_from(&e.email);
            }
            if !row.registered || row.city.is_empty() {
                row.city.clone_from(&e.city);
            }
            row.orders += 1;
            row.spent_cents = row.spent_cents.saturating_add(e.total_cents);
            if row.first_order_at == 0 {
                row.first_order_at = e.at_ms;
            }
            row.last_order_at = e.at_ms;
            row.order_ids.push(e.order_id.clone());
        })
        .on::<CustomerRegistered, _>(|row, e| {
            row.registered = true;
            row.name.clone_from(&e.name);
            row.email.clone_from(&e.email);
        })
        .on::<ProfileUpdated, _>(|row, e| {
            row.name.clone_from(&e.name);
            row.email.clone_from(&e.email);
            row.phone.clone_from(&e.phone);
        })
        .on::<AddressSaved, _>(|row, e| {
            if e.address.default {
                for address in &mut row.addresses {
                    address.default = false;
                }
            }
            if let Some(existing) = row.addresses.iter_mut().find(|a| a.id == e.address.id) {
                *existing = e.address.clone();
            } else {
                row.addresses.push(e.address.clone());
            }
        })
        .on::<AddressRemoved, _>(|row, e| {
            row.addresses.retain(|a| a.id != e.address_id);
        })
        .on::<NoteAdded, _>(|row, e| {
            row.notes.push(Note {
                body: e.body.clone(),
                author: e.author.clone(),
                at_ms: e.at_ms,
            })
        })
        .behaviors(|scenario| {
            vec![
                scenario("two purchases and a note")
                    .given::<crate::customer::Customer>(
                        "cus_1",
                        CustomerEvent::from(PurchaseRecorded {
                            order_id: "ord_1".into(),
                            name: "Maya Chen".into(),
                            email: "maya@example.com".into(),
                            city: "Vancouver".into(),
                            total_cents: 6_499,
                            at_ms: 10,
                        }),
                    )
                    .given::<crate::customer::Customer>(
                        "cus_1",
                        CustomerEvent::from(PurchaseRecorded {
                            order_id: "ord_2".into(),
                            name: "Maya Chen".into(),
                            email: "maya@example.com".into(),
                            city: "Burnaby".into(),
                            total_cents: 1_000,
                            at_ms: 20,
                        }),
                    )
                    .given::<crate::customer::Customer>(
                        "cus_1",
                        CustomerEvent::from(NoteAdded {
                            body: "Prefers grain-free".into(),
                            author: "Sam".into(),
                            at_ms: 30,
                        }),
                    )
                    .then_row(
                        "cus_1",
                        CustomerRow {
                            name: "Maya Chen".into(),
                            email: "maya@example.com".into(),
                            city: "Burnaby".into(),
                            orders: 2,
                            spent_cents: 7_499,
                            first_order_at: 10,
                            last_order_at: 20,
                            order_ids: vec!["ord_1".into(), "ord_2".into()],
                            notes: vec![Note {
                                body: "Prefers grain-free".into(),
                                author: "Sam".into(),
                                at_ms: 30,
                            }],
                            registered: false,
                            phone: String::new(),
                            addresses: vec![],
                        },
                    ),
                scenario("a purchase does not overwrite a registered profile")
                    .given::<crate::customer::Customer>(
                        "cus_7",
                        CustomerEvent::from(CustomerRegistered {
                            name: "Maya Chen".into(),
                            email: "maya@example.com".into(),
                            at_ms: 1,
                        }),
                    )
                    .given::<crate::customer::Customer>(
                        "cus_7",
                        CustomerEvent::from(ProfileUpdated {
                            name: "Maya C.".into(),
                            email: "maya.c@example.com".into(),
                            phone: String::new(),
                        }),
                    )
                    .given::<crate::customer::Customer>(
                        "cus_7",
                        CustomerEvent::from(PurchaseRecorded {
                            order_id: "ord_1".into(),
                            name: "Maya C.".into(),
                            email: "maya.c@example.com".into(),
                            city: "Vancouver".into(),
                            total_cents: 1_000,
                            at_ms: 10,
                        }),
                    )
                    .given::<crate::customer::Customer>(
                        "cus_7",
                        CustomerEvent::from(PurchaseRecorded {
                            order_id: "ord_2".into(),
                            name: "Gift for Sam".into(),
                            email: "sam@example.com".into(),
                            city: "Burnaby".into(),
                            total_cents: 2_000,
                            at_ms: 20,
                        }),
                    )
                    .then_row(
                        "cus_7",
                        CustomerRow {
                            name: "Maya C.".into(),
                            email: "maya.c@example.com".into(),
                            city: "Vancouver".into(),
                            orders: 2,
                            spent_cents: 3_000,
                            first_order_at: 10,
                            last_order_at: 20,
                            order_ids: vec!["ord_1".into(), "ord_2".into()],
                            notes: vec![],
                            registered: true,
                            phone: String::new(),
                            addresses: vec![],
                        },
                    ),
                scenario("a profile and an address")
                    .given::<crate::customer::Customer>(
                        "cus_9",
                        CustomerEvent::from(CustomerRegistered {
                            name: "Ada".into(),
                            email: "ada@example.com".into(),
                            at_ms: 1,
                        }),
                    )
                    .given::<crate::customer::Customer>(
                        "cus_9",
                        CustomerEvent::from(ProfileUpdated {
                            name: "Ada Lovelace".into(),
                            email: "ada@example.com".into(),
                            phone: "604".into(),
                        }),
                    )
                    .given::<crate::customer::Customer>(
                        "cus_9",
                        CustomerEvent::from(AddressSaved {
                            address: crate::customer::Address {
                                id: "addr_1".into(),
                                label: "Home".into(),
                                line: "1 Main".into(),
                                city: "Vancouver".into(),
                                postal_code: "V5K 0A1".into(),
                                default: true,
                            },
                        }),
                    )
                    .given::<crate::customer::Customer>(
                        "cus_9",
                        CustomerEvent::from(AddressRemoved {
                            address_id: "addr_1".into(),
                        }),
                    )
                    .then_row(
                        "cus_9",
                        CustomerRow {
                            name: "Ada Lovelace".into(),
                            email: "ada@example.com".into(),
                            registered: true,
                            phone: "604".into(),
                            ..CustomerRow::default()
                        },
                    ),
            ]
        })
}

triad_core::bind_projection!(CustomerRow, "CustomerView", 2);

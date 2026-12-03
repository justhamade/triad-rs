//! Integration tests against a real PostgreSQL. Skipped (pass trivially, with a note on
//! stderr) unless `TRIAD_TEST_DATABASE_URL` is set, so `cargo test` stays green without a DB:
//!
//! ```sh
//! TRIAD_TEST_DATABASE_URL=postgres://triad@localhost:5432/triad cargo test -p triad-store-postgres
//! ```

use std::num::NonZeroU64;
use std::sync::atomic::{AtomicU32, Ordering};

use bank::{Account, AccountCommand};
use ledger::{Ledger, LedgerCommand};
use triad_core::Ctx;
use triad_runtime::{NewEvent, Runtime, Store, StoreError};
use triad_store_postgres::PostgresStore;

async fn store() -> Option<PostgresStore> {
    let Ok(url) = std::env::var("TRIAD_TEST_DATABASE_URL") else {
        eprintln!("skipped: set TRIAD_TEST_DATABASE_URL to run Postgres integration tests");
        return None;
    };
    let store = PostgresStore::connect(&url).await.expect("connect");
    store.migrate().await.expect("migrate");
    Some(store)
}

/// A stream id unique to this test run.
fn unique(prefix: &str) -> String {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!(
        "{prefix}-{nanos}-{}",
        COUNTER.fetch_add(1, Ordering::SeqCst)
    )
}

fn event(n: u64) -> NewEvent {
    NewEvent {
        event_type: "Deposited".into(),
        payload: serde_json::json!({ "Deposited": { "amount_cents": n } }),
    }
}

#[tokio::test]
async fn append_load_and_conflict() {
    let Some(store) = store().await else { return };
    let id = unique("acc");
    assert_eq!(
        store
            .append_events("Account", &id, 0, &[event(1), event(2)])
            .await
            .unwrap(),
        2
    );
    let loaded = store.load_events("Account", &id).await.unwrap();
    assert_eq!(loaded.iter().map(|e| e.version).collect::<Vec<_>>(), [1, 2]);
    let stale = store
        .append_events("Account", &id, 1, &[event(3)])
        .await
        .unwrap_err();
    assert!(matches!(stale, StoreError::Conflict { expected: 1 }));
}

#[tokio::test]
async fn concurrent_writers_one_wins() {
    let Some(store) = store().await else { return };
    let id = unique("race");
    let (first, second) = ([event(1)], [event(2)]);
    let (a, b) = tokio::join!(
        store.append_events("Account", &id, 0, &first),
        store.append_events("Account", &id, 0, &second),
    );
    let wins = [a.is_ok(), b.is_ok()].iter().filter(|ok| **ok).count();
    assert_eq!(wins, 1, "exactly one writer may win: {a:?} {b:?}");
    assert_eq!(store.load_events("Account", &id).await.unwrap().len(), 1);
}

#[tokio::test]
async fn runtime_round_trip_for_both_persistence_modes() {
    let Some(store) = store().await else { return };
    let bank_rt = Runtime::new(&bank::app(), store.clone());
    let id = unique("bank");
    let open = AccountCommand::Open {
        owner: "alice".into(),
        overdraft_limit_cents: 0,
    };
    bank_rt
        .execute::<Account>(&id, &open, &Ctx::default())
        .await
        .unwrap();
    let deposit = AccountCommand::Deposit {
        amount_cents: NonZeroU64::new(250).unwrap(),
    };
    let done = bank_rt
        .execute::<Account>(&id, &deposit, &Ctx::default())
        .await
        .unwrap();
    assert_eq!((done.version, done.state.balance_cents), (2, 250));

    let ledger_rt = Runtime::new(&ledger::app(), store.clone());
    let lid = unique("ledger");
    let record = LedgerCommand::Record {
        memo: "x".into(),
        amount_cents: 5,
    };
    ledger_rt
        .execute::<Ledger>(&lid, &record, &Ctx::default())
        .await
        .unwrap();
    let second = ledger_rt
        .execute::<Ledger>(&lid, &record, &Ctx::default())
        .await
        .unwrap();
    assert_eq!((second.version, second.state.total_cents), (2, 10));
    let row = store.load_state("Ledger", &lid).await.unwrap().unwrap();
    assert_eq!(row.0, 2);
}

#[tokio::test]
async fn outbox_is_written_with_the_change_and_can_be_marked() {
    let Some(store) = store().await else { return };
    let id = unique("outbox");
    store
        .append_events("Account", &id, 0, &[event(9)])
        .await
        .unwrap();
    let pending = store.pending_outbox(10_000).await.unwrap();
    let mine: Vec<_> = pending.iter().filter(|m| m.stream_id == id).collect();
    assert_eq!(mine.len(), 1);
    store.mark_published(&[mine[0].id]).await.unwrap();
    let after = store.pending_outbox(10_000).await.unwrap();
    assert!(after.iter().all(|m| m.stream_id != id));
}

#[tokio::test]
async fn a_separate_password_is_applied_to_the_url() {
    let Ok(url) = std::env::var("TRIAD_TEST_DATABASE_URL") else {
        eprintln!("skipped: set TRIAD_TEST_DATABASE_URL to run Postgres integration tests");
        return;
    };
    // The local test server uses trust auth, so any password is accepted; this checks parsing
    // and that the options path connects at all.
    let store = PostgresStore::connect_with_password(&url, Some("p@ss/w:rd?"))
        .await
        .expect("connect");
    store.ping().await.expect("ping");
    assert!(
        PostgresStore::connect_with_password("not a url", None)
            .await
            .is_err()
    );
}

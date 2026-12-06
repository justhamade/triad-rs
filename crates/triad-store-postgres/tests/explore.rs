//! Stream listing and filtered log reads against PostgreSQL.

use std::sync::atomic::{AtomicU32, Ordering};

use triad_runtime::{LogFilter, NewEvent, Store, StreamQuery};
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

fn unique(prefix: &str) -> String {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!(
        "{prefix}-{nanos}-{}",
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

fn event(name: &str, note: &str) -> NewEvent {
    NewEvent {
        event_type: name.into(),
        payload: serde_json::json!({ name: { "note": note } }),
    }
}

#[tokio::test]
async fn postgres_lists_streams_and_filters_the_log() {
    let Some(store) = store().await else {
        return;
    };
    let aggregate = unique("Explorer");
    let first = unique("s");
    let second = unique("s");
    store
        .append_events(
            &aggregate,
            &first,
            0,
            &[event("Opened", "one"), event("Deposited", "needle")],
        )
        .await
        .unwrap();
    store
        .append_events(&aggregate, &second, 0, &[event("Opened", "two")])
        .await
        .unwrap();
    store
        .save_state(&aggregate, "state-only", 0, &serde_json::json!({}), &[])
        .await
        .unwrap();

    let mut query = StreamQuery::new(&aggregate);
    query.limit = 10;
    let page = store.list_streams(&query).await.unwrap();
    let ids: Vec<_> = page.iter().map(|row| row.id.as_str()).collect();
    assert!(ids.contains(&first.as_str()), "{ids:?}");
    assert!(ids.contains(&second.as_str()), "{ids:?}");
    assert!(ids.contains(&"state-only"), "{ids:?}");
    let opened = page.iter().find(|row| row.id == first).unwrap();
    assert_eq!(opened.version, 2);
    assert_eq!(store.stream_version(&aggregate, &first).await.unwrap(), 2);
    assert_eq!(
        store.stream_version(&aggregate, "s").await.unwrap(),
        0,
        "a substring of a stream id is not that stream"
    );
    assert_eq!(opened.last_event.as_deref(), Some("Deposited"));
    assert!(opened.updated_at_ms > 0);

    query.search = "state".into();
    let found = store.list_streams(&query).await.unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, "state-only");

    let deposited = store
        .read_filtered(&LogFilter {
            aggregate: Some(aggregate.clone()),
            event_type: Some("Deposited".into()),
            search: Some("needle".into()),
            limit: 10,
            ..LogFilter::default()
        })
        .await
        .unwrap();
    assert_eq!(deposited.len(), 1);
    assert_eq!(deposited[0].stream_id, first);
    assert!(deposited[0].recorded_at_ms > 0);

    let chart = store
        .log_histogram(
            &LogFilter {
                aggregate: Some(aggregate.clone()),
                ..LogFilter::default()
            },
            4,
        )
        .await
        .unwrap();
    assert_eq!(
        chart.buckets.iter().map(|bucket| bucket.count).sum::<u64>(),
        3,
        "state-only has no log row"
    );

    let facets = store.log_facets().await.unwrap();
    assert!(facets.actors.len() <= 200);
}

/// The page is the next ids after `after_id`, not every stream in the aggregate sorted afterwards.
#[tokio::test]
async fn postgres_stream_list_is_a_keyset() {
    let Some(store) = store().await else {
        return;
    };
    let aggregate = unique("Keyset");
    for (id, count) in [("m", 1), ("a", 1), ("z", 8)] {
        let events: Vec<_> = (0..count).map(|n| event("Noted", &n.to_string())).collect();
        store
            .append_events(&aggregate, id, 0, &events)
            .await
            .unwrap();
    }
    store
        .save_state(&aggregate, "state-only", 0, &serde_json::json!({}), &[])
        .await
        .unwrap();

    let mut query = StreamQuery::new(&aggregate);
    query.limit = 1;
    let mut seen = Vec::new();
    loop {
        let page = store.list_streams(&query).await.unwrap();
        assert!(page.len() <= 1, "{page:?}");
        let Some(row) = page.first() else { break };
        seen.push((row.id.clone(), row.version, row.last_event.clone()));
        query.after_id.clone_from(&row.id);
        assert!(seen.len() < 8, "the keyset did not stop");
    }
    let ids: Vec<_> = seen.iter().map(|(id, _, _)| id.as_str()).collect();
    assert_eq!(ids, ["a", "m", "state-only", "z"], "{seen:?}");
    assert_eq!(
        seen[3].1, 8,
        "z's version is its event count, not the page size"
    );
    assert_eq!(seen[2].2, None, "a state row with no log event");
}

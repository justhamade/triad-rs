//! `cargo run -p pawtrace-web`, then open http://127.0.0.1:3000.
//!
//! An in-memory store, seeded with a month of history (set `PAWTRACE_SEED=0` to start empty).
//! The projection runner and the process driver run beside the web server and stop with it.

use std::sync::Arc;

use pawtrace_web::{driver, seed};
use triad_runtime::{MemoryStore, ProjectionRunner, Runtime};
use triad_web::shutdown_signal;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();
    let store = Arc::new(MemoryStore::new());
    let runtime =
        Arc::new(Runtime::new(&pawtrace::app(), Arc::clone(&store)).with_state_cache(10_000));
    if std::env::var("PAWTRACE_SEED").as_deref() != Ok("0") {
        let started = std::time::Instant::now();
        seed::seed(&runtime, driver::now_ms())
            .await
            .map_err(std::io::Error::other)?;
        tracing::info!(
            elapsed_ms = started.elapsed().as_millis(),
            "seeded a month of history"
        );
    }
    let port = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000_u16);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    tracing::info!("pawtrace on http://127.0.0.1:{port} (in-memory store)");
    let web = pawtrace_web::app(Arc::clone(&runtime));
    let shutdown = web.shutdown_handle();

    let runner_stop = shutdown.clone();
    let projections = Arc::clone(&store);
    tokio::spawn(async move {
        let runner = ProjectionRunner::new(&pawtrace::app(), projections);
        let _ = runner
            .run(Box::pin(async move { runner_stop.cancelled().await }))
            .await;
    });
    tokio::spawn(driver::run(Arc::clone(&runtime), shutdown.clone()));

    axum::serve(listener, web.build())
        .with_graceful_shutdown(shutdown_signal(shutdown))
        .await
}

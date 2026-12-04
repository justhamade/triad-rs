//! `cargo run -p bank-web`, then open http://127.0.0.1:3000.

use std::sync::Arc;

use triad_runtime::{MemoryStore, ProjectionRunner, Runtime};

#[tokio::main]
async fn main() -> std::io::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();
    let store = Arc::new(MemoryStore::new());
    let runtime = Arc::new(Runtime::new(&bank::app(), Arc::clone(&store)).with_state_cache(10_000));
    let projections = Arc::clone(&store);
    tokio::spawn(async move {
        let runner = ProjectionRunner::new(&bank::app(), projections);
        // Runs until the process stops. A projection commit wakes the live Balance query.
        let _ = runner.run(Box::pin(std::future::pending::<()>())).await;
    });
    let port = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000_u16);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    tracing::info!("bank-web on http://127.0.0.1:{port} (in-memory store)");
    axum::serve(listener, bank_web::router(runtime))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
}

//! `cargo run -p tasks-server`, then
//! `curl -X POST localhost:3000/tasks/t1/commands -d '{"Create":{"title":"Buy milk"}}'`.

use std::sync::Arc;

use tasks::Task;
use triad_http::{aggregate_routes, model_routes};
use triad_runtime::{MemoryStore, Runtime};

#[tokio::main]
async fn main() -> std::io::Result<()> {
    // The registry decides what is allowed: persistence, commands, events, errors.
    let runtime = Arc::new(Runtime::new(&tasks::app(), MemoryStore::new()));
    let app = aggregate_routes::<Task, MemoryStore>("/tasks")
        .merge(model_routes())
        .with_state(runtime);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    println!("listening on http://127.0.0.1:3000");
    axum::serve(listener, app).await
}

//! Reading the model: a query's result, typed.

use serde::de::DeserializeOwned;
use serde_json::Value;
use triad_http::Shared;
use triad_runtime::Store;

/// A live query's value, typed; `None` when there is none or it does not fit `T`.
#[must_use]
pub fn parse<T: DeserializeOwned>(value: Option<Value>) -> Option<T> {
    value.and_then(|v| serde_json::from_value(v).ok())
}

/// Runs a query and types its result; `None` when it fails (logged) or does not fit `T`.
pub async fn query<T: DeserializeOwned, S: Store + 'static>(
    runtime: &Shared<S>,
    name: &str,
    params: Value,
) -> Option<T> {
    match runtime.query(name, &params).await {
        Ok(value) => serde_json::from_value(value)
            .map_err(|e| tracing::warn!(query = name, %e, "query result did not parse"))
            .ok(),
        Err(e) => {
            tracing::debug!(query = name, %e, "query found nothing");
            None
        }
    }
}

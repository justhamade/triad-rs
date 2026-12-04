//! Stopping a server that has live views open.
//!
//! A live view is an SSE response that does not end while the browser tab is open. `axum::serve`
//! waits for every connection during graceful shutdown, so a future that only listens for one
//! Ctrl-C never finishes, and a second Ctrl-C does nothing because that future already resolved.
//!
//! [`WebApp::shutdown_handle`](crate::WebApp::shutdown_handle) is the signal those streams watch.
//! [`shutdown_signal`] resolves on the first Ctrl-C or SIGTERM, triggers it, and exits the process
//! if a second signal arrives or connections are still open after [`SHUTDOWN_TIMEOUT`].

use std::time::Duration;

use tokio::sync::watch;

/// How long [`shutdown_signal`] waits for connections to finish before exiting the process.
pub const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);

/// Tells every live stream of one [`WebApp`](crate::WebApp) to end.
///
/// Clone it: the app and [`shutdown_signal`] share one signal. [`trigger`](Self::trigger) is what
/// a test calls instead of sending Ctrl-C.
///
/// ```
/// use triad_web::Shutdown;
///
/// let shutdown = Shutdown::new();
/// assert!(!shutdown.is_triggered());
/// shutdown.trigger();
/// assert!(shutdown.is_triggered());
/// ```
#[derive(Clone, Debug)]
pub struct Shutdown {
    tx: watch::Sender<bool>,
}

impl Default for Shutdown {
    fn default() -> Self {
        Self::new()
    }
}

impl Shutdown {
    /// A signal that has not fired.
    #[must_use]
    pub fn new() -> Self {
        let (tx, _) = watch::channel(false);
        Self { tx }
    }

    /// End every live stream watching this signal.
    ///
    /// The value sticks, so a stream that connects after this still ends at once. `watch::send`
    /// would drop it when nothing is listening yet.
    pub fn trigger(&self) {
        self.tx.send_replace(true);
    }

    /// Whether [`trigger`](Self::trigger) has run.
    #[must_use]
    pub fn is_triggered(&self) -> bool {
        *self.tx.borrow()
    }

    /// Resolves when [`trigger`](Self::trigger) has run.
    ///
    /// Pass this to `axum::serve(...).with_graceful_shutdown(...)` in tests. Production code uses
    /// [`shutdown_signal`], which also handles a second Ctrl-C.
    pub async fn cancelled(&self) {
        let mut rx = self.subscribe();
        if *rx.borrow() {
            return;
        }
        loop {
            if rx.changed().await.is_err() {
                return;
            }
            if *rx.borrow() {
                return;
            }
        }
    }

    pub(crate) fn subscribe(&self) -> watch::Receiver<bool> {
        self.tx.subscribe()
    }
}

/// Resolves on the first Ctrl-C or SIGTERM, after [`Shutdown::trigger`].
///
/// A spawned task then waits for a second Ctrl-C or SIGTERM, and for [`SHUTDOWN_TIMEOUT`].
/// Either one exits the process with status 130 and a one-line warning, so a connection that
/// ignored the signal cannot leave `axum::serve` waiting. When shutdown finishes first, the
/// process exits normally and that task is dropped.
///
/// ```no_run
/// use std::sync::Arc;
///
/// use bank::Account;
/// use triad_runtime::{MemoryStore, Runtime};
/// use triad_web::maud::html;
/// use triad_web::{Feature, WebApp};
///
/// # async fn run() -> std::io::Result<()> {
/// let runtime = Arc::new(Runtime::new(&bank::app(), MemoryStore::new()));
/// let web = WebApp::new(runtime).feature(Feature::<Account, _>::new(|view| {
///     html! { p { (view.state.balance_cents) } }
/// }));
/// let shutdown = web.shutdown_handle();
/// let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
/// axum::serve(listener, web.build())
///     .with_graceful_shutdown(triad_web::shutdown_signal(shutdown))
///     .await
/// # }
/// ```
pub async fn shutdown_signal(shutdown: Shutdown) {
    match Listeners::install() {
        Ok(mut listeners) => {
            listeners.recv().await;
            tracing::info!("shutting down");
            shutdown.trigger();
            tokio::spawn(async move {
                tokio::select! {
                    _ = listeners.recv() => {
                        tracing::warn!("second signal, exiting");
                        std::process::exit(130);
                    }
                    _ = tokio::time::sleep(SHUTDOWN_TIMEOUT) => {
                        tracing::warn!("shutdown timed out after 5s, exiting");
                        std::process::exit(130);
                    }
                }
            });
        }
        Err(error) => {
            tracing::warn!(%error, "signal handlers were not installed; waiting for Ctrl-C only");
            let _ = tokio::signal::ctrl_c().await;
            tracing::info!("shutting down");
            shutdown.trigger();
            tokio::spawn(async {
                tokio::time::sleep(SHUTDOWN_TIMEOUT).await;
                tracing::warn!("shutdown timed out after 5s, exiting");
                std::process::exit(130);
            });
        }
    }
}

/// Ctrl-C and SIGTERM, as a stream that can fire more than once.
struct Listeners {
    #[cfg(unix)]
    interrupt: tokio::signal::unix::Signal,
    #[cfg(unix)]
    terminate: tokio::signal::unix::Signal,
    #[cfg(not(unix))]
    _private: (),
}

impl Listeners {
    fn install() -> std::io::Result<Self> {
        #[cfg(unix)]
        {
            use tokio::signal::unix::{SignalKind, signal};
            Ok(Self {
                interrupt: signal(SignalKind::interrupt())?,
                terminate: signal(SignalKind::terminate())?,
            })
        }
        #[cfg(not(unix))]
        {
            // `ctrl_c` can be registered once. A second press is the timeout's job.
            Ok(Self { _private: () })
        }
    }

    async fn recv(&mut self) {
        #[cfg(unix)]
        {
            tokio::select! {
                result = self.interrupt.recv() => {
                    if result.is_none() {
                        std::future::pending::<()>().await;
                    }
                }
                result = self.terminate.recv() => {
                    if result.is_none() {
                        std::future::pending::<()>().await;
                    }
                }
            }
        }
        #[cfg(not(unix))]
        {
            let _ = tokio::signal::ctrl_c().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn trigger_wakes_cancelled() {
        let shutdown = Shutdown::new();
        let waiting = shutdown.clone();
        let task = tokio::spawn(async move { waiting.cancelled().await });
        shutdown.trigger();
        tokio::time::timeout(Duration::from_secs(1), task)
            .await
            .expect("cancelled resolved")
            .unwrap();
        assert!(shutdown.is_triggered());
    }
}

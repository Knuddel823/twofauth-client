use std::future::Future;
use std::sync::OnceLock;

use tokio::runtime::Runtime;

static RUNTIME: OnceLock<Runtime> = OnceLock::new();

pub fn runtime() -> &'static Runtime {
    RUNTIME.get_or_init(|| Runtime::new().expect("Failed to create the shared Tokio runtime"))
}

/// Runs a future on the shared Tokio runtime.
///
/// The returned future can be awaited from the GTK main loop
/// (e.g. inside `glib::spawn_future_local`). Returns `None` if the task
/// panicked or was cancelled.
pub async fn run<F, T>(future: F) -> Option<T>
where
    F: Future<Output = T> + Send + 'static,
    T: Send + 'static,
{
    runtime().spawn(future).await.ok()
}

/// Runs blocking work (file I/O, keyring access) on the Tokio blocking pool.
///
/// The returned future can be awaited from the GTK main loop. Returns `None`
/// if the task panicked.
pub async fn run_blocking<F, T>(work: F) -> Option<T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    runtime().spawn_blocking(work).await.ok()
}

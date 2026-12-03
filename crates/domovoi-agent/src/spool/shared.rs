//! The spool shared between the tasks that fill it and the link that drains it.

use domovoi_core::Signal;
use tokio::sync::{Mutex, MutexGuard, Notify};

use super::Spool;
use crate::error::StateError;

/// The spool shared by the scheduler, which fills it, and the link, which drains it.
#[derive(Debug)]
pub struct SharedSpool {
    spool: Mutex<Spool>,
    notify: Notify,
}

impl SharedSpool {
    /// Shares `spool`.
    #[must_use]
    pub fn new(spool: Spool) -> Self {
        Self {
            spool: Mutex::new(spool),
            notify: Notify::new(),
        }
    }

    /// Spools a batch and wakes the link to send it.
    pub async fn push(&self, signals: Vec<Signal>) -> Result<u64, StateError> {
        let seq = self.spool.lock().await.push(signals)?;
        self.notify.notify_one();
        Ok(seq)
    }

    /// Locks the spool.
    pub async fn lock(&self) -> MutexGuard<'_, Spool> {
        self.spool.lock().await
    }

    /// Waits until a batch was pushed since the last wake-up.
    pub async fn pushed(&self) {
        self.notify.notified().await;
    }
}

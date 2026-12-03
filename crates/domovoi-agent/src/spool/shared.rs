//! The spool shared between the tasks that fill it and the link that drains it.
//!
//! A push or an ack (append, `fsync`, rename) runs through [`off_worker`], so on the agent's
//! multi-threaded runtime it never stalls an async worker. The spool's lock stays held while
//! the write runs, which keeps batches on disk in sequence order; it is never held across an
//! await on that write.

use domovoi_core::Signal;
use tokio::sync::{Mutex, MutexGuard, Notify};

use super::Spool;
use crate::error::StateError;
use crate::fs_atomic::off_worker;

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
        let mut spool = self.spool.lock().await;
        let seq = off_worker(|| spool.push(signals))?;
        drop(spool);
        self.notify.notify_one();
        Ok(seq)
    }

    /// Forgets every batch up to and including `up_to`, as [`Spool::ack`] does.
    pub async fn ack(&self, up_to: u64) -> Result<(), StateError> {
        let mut spool = self.spool.lock().await;
        off_worker(|| spool.ack(up_to))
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

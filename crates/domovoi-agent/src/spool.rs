//! The signal spool: every batch is on disk before it is sent, until the hub acknowledges it.
//!
//! - `spool.jsonl` holds one `{batch_seq, signals}` batch per line, oldest first. A push
//!   appends one line and leaves `spool.json` alone, since the line carries its `batch_seq`.
//! - `spool.json` holds the next sequence number, the dropped-signal count and the highest
//!   acknowledged sequence number, so `batch_seq` keeps rising across restarts even when the
//!   spool is empty. A file from before the acknowledged number was recorded still reads.
//! - An acknowledgement saves `spool.json` and leaves the acknowledged lines in the file; a
//!   reopening skips them. The file is compacted only once those lines outweigh the waiting
//!   ones, or truncated once nothing waits, so draining a backlog does not rewrite it per ack.
//! - When the spool is full ([`MAX_BATCHES`] or [`MAX_BYTES`]), the oldest firing signals
//!   with info severity go first, then whole oldest batches. Resolved signals are kept
//!   ahead of whole batches, since losing one would leave an incident open. It then shrinks to
//!   three quarters of each cap, so the pushes that follow append again instead of each
//!   rewriting the whole file.
//! - A push that fails leaves no trace of its batch: the file is put back the way it was and
//!   the batch's sequence number is reused. If the file cannot be put back, the failure is
//!   logged; that batch may then be sent once after a restart, never by this process.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use domovoi_core::{Severity, Signal, SignalStatus};
use serde::{Deserialize, Serialize};

use crate::error::StateError;
use crate::fs_atomic::{read_optional, write_atomic};

mod faults;
mod shared;
mod write;

pub use shared::SharedSpool;

use faults::{FAULT, Stage};

/// The spool file under the state directory.
pub const SPOOL_FILE: &str = "spool.jsonl";
/// The spool's sequence and counters under the state directory.
pub const SPOOL_META_FILE: &str = "spool.json";
/// Most batches the spool keeps.
pub const MAX_BATCHES: usize = 10_000;
/// Most bytes the spool keeps.
pub const MAX_BYTES: usize = 8 * 1024 * 1024;
const MODE: u32 = 0o600;

/// One batch of signals as sent in `signals`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Batch {
    /// Its sequence number, rising by one per batch for the agent's lifetime.
    pub batch_seq: u64,
    /// Its signals.
    pub signals: Vec<Signal>,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
struct Meta {
    next_seq: u64,
    dropped: u64,
    /// The highest acknowledged `batch_seq`; lines up to it are skipped on reopening.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    acked_through: Option<u64>,
}

/// Signal batches waiting for the hub's acknowledgement.
#[derive(Debug)]
pub struct Spool {
    dir: PathBuf,
    batches: VecDeque<(Batch, usize)>,
    /// Bytes of the waiting batches' lines.
    bytes: usize,
    /// Bytes of acknowledged or unreadable lines still in the file.
    dead: usize,
    meta: Meta,
    max_batches: usize,
    max_bytes: usize,
    /// Write stages a test injects failures into; never set in a normal build.
    #[cfg(test)]
    faults: faults::Faults,
}

fn line(batch: &Batch, path: &Path) -> Result<String, StateError> {
    let mut text = serde_json::to_string(batch).map_err(|e| StateError::new(path, e))?;
    text.push('\n');
    Ok(text)
}

fn droppable(signal: &Signal) -> bool {
    signal.status() == SignalStatus::Firing && signal.severity() == Severity::Info
}

/// Three quarters of a cap: what a full spool shrinks back to.
fn low_watermark(cap: usize) -> usize {
    cap - cap / 4
}

impl Spool {
    /// Opens the spool in `state_dir`, reading what an earlier run left. Unreadable lines and
    /// lines the hub already acknowledged are skipped.
    pub fn open(state_dir: &Path) -> Result<Self, StateError> {
        let path = state_dir.join(SPOOL_FILE);
        let meta_path = state_dir.join(SPOOL_META_FILE);
        let mut meta: Meta = match read_optional(&meta_path)? {
            Some(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
            None => Meta::default(),
        };
        let mut batches = VecDeque::new();
        let mut bytes = 0;
        let mut dead = 0;
        if let Some(raw) = read_optional(&path)? {
            for text in String::from_utf8_lossy(&raw).lines() {
                let size = text.len() + 1;
                match serde_json::from_str::<Batch>(text) {
                    Ok(batch) => {
                        meta.next_seq = meta.next_seq.max(batch.batch_seq + 1);
                        if meta
                            .acked_through
                            .is_some_and(|acked| batch.batch_seq <= acked)
                        {
                            dead += size;
                        } else {
                            bytes += size;
                            batches.push_back((batch, size));
                        }
                    }
                    Err(err) => {
                        dead += size;
                        tracing::warn!(%err, "skipping an unreadable spool line");
                    }
                }
            }
        }
        Ok(Self {
            dir: state_dir.to_owned(),
            batches,
            bytes,
            dead,
            meta,
            max_batches: MAX_BATCHES,
            max_bytes: MAX_BYTES,
            #[cfg(test)]
            faults: faults::Faults::default(),
        })
    }

    /// The same spool with other caps, for tests and small hosts.
    #[must_use]
    pub fn with_limits(mut self, max_batches: usize, max_bytes: usize) -> Self {
        self.max_batches = max_batches.max(1);
        self.max_bytes = max_bytes;
        self
    }

    fn path(&self) -> PathBuf {
        self.dir.join(SPOOL_FILE)
    }

    fn save_meta(&self) -> Result<(), StateError> {
        let path = self.dir.join(SPOOL_META_FILE);
        if self.fail_here(Stage::SaveMeta) {
            return Err(StateError::new(&path, FAULT));
        }
        let bytes = serde_json::to_vec(&self.meta).map_err(|e| StateError::new(&path, e))?;
        write_atomic(&path, &bytes, MODE)
    }

    fn over(&self) -> bool {
        self.batches.len() > self.max_batches || self.bytes > self.max_bytes
    }

    fn above_low_watermark(&self) -> bool {
        self.batches.len() > low_watermark(self.max_batches)
            || self.bytes > low_watermark(self.max_bytes)
    }

    /// Once over a cap, drops signals until the spool is back to its low watermark; returns
    /// whether anything was dropped.
    fn shrink(&mut self) -> Result<bool, StateError> {
        if !self.over() {
            return Ok(false);
        }
        let path = self.path();
        let mut changed = false;
        while self.above_low_watermark() {
            let oldest_info = self
                .batches
                .iter()
                .position(|(b, _)| b.signals.iter().any(droppable));
            let Some(index) = oldest_info else { break };
            let (batch, size) = &mut self.batches[index];
            let before = batch.signals.len();
            batch.signals.retain(|s| !droppable(s));
            self.meta.dropped += (before - batch.signals.len()) as u64;
            let new_size = if batch.signals.is_empty() {
                0
            } else {
                line(batch, &path)?.len()
            };
            self.bytes = self.bytes - *size + new_size;
            *size = new_size;
            if new_size == 0 {
                self.batches.remove(index);
            }
            changed = true;
        }
        while self.above_low_watermark() && self.batches.len() > 1 {
            if let Some((batch, size)) = self.batches.pop_front() {
                self.meta.dropped += batch.signals.len() as u64;
                self.bytes -= size;
                changed = true;
            }
        }
        Ok(changed)
    }

    /// Adds a batch of `signals` and returns its sequence number.
    ///
    /// A successful push leaves the batch on disk. A failed one leaves no batch in memory, gives
    /// its sequence number back for the next push, and puts the spool file back the way it was,
    /// so a reopening never sees it. When that undo itself fails, the failure is logged: the
    /// live spool still never sends the batch, but a restart may read it and send it once.
    pub fn push(&mut self, signals: Vec<Signal>) -> Result<u64, StateError> {
        let path = self.path();
        let seq = self.meta.next_seq;
        let batch = Batch {
            batch_seq: seq,
            signals,
        };
        let text = line(&batch, &path)?;
        self.meta.next_seq += 1;
        self.bytes += text.len();
        self.batches.push_back((batch, text.len()));
        if let Err(err) = self.write(&path, &text) {
            self.rollback(seq);
            return Err(err);
        }
        Ok(seq)
    }

    /// Forgets the batch a failed push added and gives its sequence number back. Batches
    /// `shrink` dropped during the same push are not restored in memory: they are still on disk,
    /// or were lost with a rewrite the failed push could not undo, and a restart decides.
    fn rollback(&mut self, seq: u64) {
        if self
            .batches
            .back()
            .is_some_and(|(last, _)| last.batch_seq == seq)
            && let Some((_, size)) = self.batches.pop_back()
        {
            self.bytes -= size;
        }
        self.meta.next_seq = seq;
    }

    /// Forgets every batch up to and including `up_to`.
    ///
    /// The acknowledgement is recorded in `spool.json` before the file is touched, and the file
    /// is compacted only when its acknowledged lines outweigh the waiting ones. When saving the
    /// record fails, the batches are still forgotten here, and a restart may send them once more.
    pub fn ack(&mut self, up_to: u64) -> Result<(), StateError> {
        let mut last = None;
        while self
            .batches
            .front()
            .is_some_and(|(b, _)| b.batch_seq <= up_to)
        {
            if let Some((batch, size)) = self.batches.pop_front() {
                self.bytes -= size;
                self.dead += size;
                last = Some(batch.batch_seq);
            }
        }
        let Some(last) = last else { return Ok(()) };
        self.meta.acked_through = Some(self.meta.acked_through.map_or(last, |a| a.max(last)));
        self.save_meta()?;
        if self.dead > self.bytes {
            self.compact()?;
        }
        Ok(())
    }

    /// The waiting batches with a sequence number above `after`, oldest first.
    #[must_use]
    pub fn pending_after(&self, after: Option<u64>) -> Vec<Batch> {
        self.batches
            .iter()
            .filter(|(b, _)| after.is_none_or(|seq| b.batch_seq > seq))
            .map(|(b, _)| b.clone())
            .collect()
    }

    /// How many batches are waiting.
    #[must_use]
    pub fn len(&self) -> usize {
        self.batches.len()
    }

    /// Whether no batch is waiting.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.batches.is_empty()
    }

    /// How many signals were dropped because the spool was full, over the agent's lifetime.
    #[must_use]
    pub fn dropped(&self) -> u64 {
        self.meta.dropped
    }
}

#[cfg(test)]
mod tests;

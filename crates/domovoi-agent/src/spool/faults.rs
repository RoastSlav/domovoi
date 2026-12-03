//! Test-only write failures for the spool: which stage fails, and the hooks that ask.

use super::Spool;

/// The reason a test-injected write failure reports. It is never raised in a normal build.
pub(super) const FAULT: &str = "injected write failure";

/// The stages of a spool write a test can make fail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    /// Opening the spool file for append.
    Open,
    /// After part of the batch line reached the file.
    Append,
    /// After the whole batch line reached the file, before it was flushed.
    Sync,
    /// Saving `spool.json`.
    SaveMeta,
    /// Reading the spool file before rewriting it.
    Snapshot,
    /// Undoing a failed write, by truncation or by putting the previous file back.
    Restore,
}

/// Stages a test wants to fail. They are consumed as they are reached, so the next write works.
#[cfg(test)]
#[derive(Debug, Default)]
pub(super) struct Faults {
    queued: std::cell::Cell<[Option<Stage>; 2]>,
    /// How many times the whole spool file was rewritten.
    pub(super) rewrites: std::cell::Cell<usize>,
}

#[cfg(test)]
impl Faults {
    /// Fails `stages`, at most two, in the order they are reached.
    fn set(&self, stages: &[Stage]) {
        let mut queued = [None; 2];
        for (slot, stage) in queued.iter_mut().zip(stages) {
            *slot = Some(*stage);
        }
        self.queued.set(queued);
    }

    /// Whether `stage` is queued, forgetting it so it fails only once.
    fn take(&self, stage: Stage) -> bool {
        let mut queued = self.queued.get();
        let Some(index) = queued.iter().position(|queued| *queued == Some(stage)) else {
            return false;
        };
        queued[index] = None;
        self.queued.set(queued);
        true
    }
}

impl Spool {
    /// Whether a test asked `stage` to fail, consuming it so the next write succeeds.
    #[cfg(test)]
    pub(super) fn fail_here(&self, stage: Stage) -> bool {
        self.faults.take(stage)
    }

    /// Failures are only injected in tests.
    #[cfg(not(test))]
    pub(super) fn fail_here(&self, _stage: Stage) -> bool {
        false
    }

    /// Fails `stages` on the next writes. Only built for tests.
    #[cfg(test)]
    pub(super) fn inject(&self, stages: &[Stage]) {
        self.faults.set(stages);
    }

    /// Counts a whole-file rewrite, so tests can check how often one happens.
    #[cfg(test)]
    pub(super) fn count_rewrite(&self) {
        self.faults.rewrites.set(self.faults.rewrites.get() + 1);
    }

    /// Rewrites are only counted in tests.
    #[cfg(not(test))]
    pub(super) fn count_rewrite(&self) {}
}

//! The output allowance a model has shown it needs.
//!
//! A reasoning model spends part of its output allowance thinking, so a small first allowance
//! can end every turn early and send it again with more. Once a turn of a model had to grow,
//! later turns of the same model start at the larger allowance. The memory lives as long as the
//! triage service, so a settings change starts it afresh.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use domovoi_core::ports::LlmProvider;

/// What each provider and model needed, by `id/model`.
#[derive(Debug, Default)]
pub(crate) struct Learned(Mutex<BTreeMap<String, u32>>);

fn key(provider: &dyn LlmProvider) -> String {
    format!("{}/{}", provider.id(), provider.model().unwrap_or(""))
}

impl Learned {
    /// What a turn of `provider` starts with: `configured`, or more when it needed more.
    pub(crate) fn start(&self, provider: &dyn LlmProvider, configured: u32) -> u32 {
        let seen = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key(provider))
            .copied()
            .unwrap_or(0);
        configured.max(seen)
    }

    /// Records that `provider` ran out of room below `needed`.
    pub(crate) fn raise(&self, provider: &dyn LlmProvider, needed: u32) {
        let mut seen = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = seen.entry(key(provider)).or_insert(0);
        *entry = (*entry).max(needed);
    }
}

//! A record of which conditions keep opening and clearing before they confirm.
//!
//! A pending incident that resolves before it was confirmed is deleted (it never alerted),
//! which is the right call once, but a condition that does it again and again is a real
//! finding: something is failing every other run. The manager notes each drop here; the hub
//! turns the ones that repeat into an advisory.

use std::collections::BTreeMap;
use std::sync::Mutex;

use domovoi_core::{CheckKey, Fingerprint, HostId, Incident, TargetKey};
use jiff::{SignedDuration, Timestamp};

/// How far back drops count towards flapping.
pub const FLAP_WINDOW: SignedDuration = SignedDuration::from_hours(24);
/// How many drops inside [`FLAP_WINDOW`] make a condition flapping.
pub const FLAP_THRESHOLD: usize = 3;
/// Most conditions kept; the quietest are forgotten first.
const MAX_TRACKED: usize = 512;

/// A condition that opened and cleared before confirming, several times in a day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flapping {
    /// The host.
    pub host: HostId,
    /// The check.
    pub check: CheckKey,
    /// What it was checked on, if anything.
    pub target: Option<TargetKey>,
    /// How many times it was dropped in the last [`FLAP_WINDOW`].
    pub drops: usize,
}

struct Entry {
    host: HostId,
    check: CheckKey,
    target: Option<TargetKey>,
    drops: Vec<Timestamp>,
}

/// The shared log of dropped pending incidents, by fingerprint.
#[derive(Default)]
pub struct FlapLog {
    entries: Mutex<BTreeMap<Fingerprint, Entry>>,
}

impl std::fmt::Debug for FlapLog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FlapLog").finish_non_exhaustive()
    }
}

impl FlapLog {
    /// Notes that the pending `incident` was dropped at `now`.
    pub(crate) fn record(&self, incident: &Incident, now: Timestamp) {
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let cutoff = now.checked_sub(FLAP_WINDOW).unwrap_or(now);
        if entries.len() >= MAX_TRACKED {
            entries.retain(|_, e| e.drops.last().is_some_and(|at| *at >= cutoff));
        }
        if entries.len() >= MAX_TRACKED {
            return;
        }
        let entry = entries
            .entry(incident.fingerprint())
            .or_insert_with(|| Entry {
                host: incident.host(),
                check: incident.check().clone(),
                target: incident.target().cloned(),
                drops: Vec::new(),
            });
        entry.drops.retain(|at| *at >= cutoff);
        entry.drops.push(now);
    }

    /// The conditions dropped at least [`FLAP_THRESHOLD`] times within [`FLAP_WINDOW`] of `now`.
    #[must_use]
    pub fn flapping(&self, now: Timestamp) -> Vec<Flapping> {
        let entries = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let cutoff = now.checked_sub(FLAP_WINDOW).unwrap_or(now);
        entries
            .values()
            .filter_map(|e| {
                let drops = e.drops.iter().filter(|at| **at >= cutoff).count();
                (drops >= FLAP_THRESHOLD).then(|| Flapping {
                    host: e.host,
                    check: e.check.clone(),
                    target: e.target.clone(),
                    drops,
                })
            })
            .collect()
    }
}

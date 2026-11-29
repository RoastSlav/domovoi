//! The "running since" marker of the leak self-test and the state the helper reports from it.
//!
//! The test runs in the background after the agent starts, so the helper tells the agent (which
//! tells the hub) whether it is running, passed or failed. The marker is a file in the helper's
//! state directory, written under the state lock when a real run starts and removed when it
//! ends. A marker never opens the gate: the gate is computed from the stored result alone.

use std::path::Path;

use domovoi_core::containment::{
    FirewallSelftestState, SelftestKey, SelftestResult, SelftestRun, Verdict, selftest_state,
};
use jiff::Timestamp;

use super::{read_result, write_result};
use crate::state::{LockGuard, WriteFaults, write_atomic_locked};

/// The marker's file name in the helper's state directory.
pub const RUN_FILE: &str = "nft-selftest-run.json";

/// The marker of a run in progress, or `None` when there is none or it cannot be read.
#[must_use]
pub fn read_marker(dir: &Path) -> Option<SelftestRun> {
    let text = std::fs::read_to_string(dir.join(RUN_FILE)).ok()?;
    serde_json::from_str(&text).ok()
}

/// Records that a run started at `since`, under the held lock.
pub fn start_marker(guard: &LockGuard<'_>, dir: &Path, since: Timestamp) -> Result<(), String> {
    let text = serde_json::to_vec(&SelftestRun { since }).map_err(|e| e.to_string())?;
    write_atomic_locked(guard, dir, RUN_FILE, &text, 0o600, WriteFaults::default())
        .map_err(|e| e.to_string())
}

/// Removes the marker. A marker that is already gone is fine.
pub fn clear_marker(_guard: &LockGuard<'_>, dir: &Path) {
    let _ = std::fs::remove_file(dir.join(RUN_FILE));
}

/// What the self-test is doing, from the marker and the stored result for `kernel`.
#[must_use]
pub fn state(dir: &Path, kernel: &str, now: Timestamp) -> FirewallSelftestState {
    selftest_state(
        read_result(dir).as_ref(),
        read_marker(dir).as_ref(),
        kernel,
        now,
    )
}

/// The result stored when a run could not finish: an inconclusive one carrying why, so the
/// state reads as failed with a reason instead of as never started. It blocks like any
/// inconclusive result.
#[must_use]
pub fn fault_result(key: SelftestKey, why: &str, at: Timestamp) -> SelftestResult {
    let inconclusive = || Verdict::Inconclusive {
        reason: why.to_owned(),
    };
    SelftestResult {
        key,
        hosts: inconclusive(),
        prefixes: Some(inconclusive()),
        ran_at: at,
        replacements: 0,
        control_leak_ratio: 0.0,
    }
}

/// Stores `result` and removes the marker, both under the held lock.
pub fn finish(guard: &LockGuard<'_>, dir: &Path, result: &SelftestResult) -> Result<(), String> {
    let written = write_result(guard, dir, result);
    clear_marker(guard, dir);
    written
}

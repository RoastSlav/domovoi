//! `checks.json`: each check's own state, and which targets the agent last saw firing.
//!
//! The firing memory sits beside each check's state rather than inside it, so it can never
//! collide with a key the check uses itself.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use domovoi_checks::framework::CheckState;
use domovoi_core::CheckKey;
use serde::{Deserialize, Serialize};

use crate::error::StateError;
use crate::fs_atomic::{off_worker, read_optional, write_atomic};

/// The check state file under the state directory.
pub const CHECKS_FILE: &str = "checks.json";
const MODE: u32 = 0o600;

/// The target recorded for observations that have none.
pub const NO_TARGET: &str = "";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Contents {
    #[serde(default)]
    states: BTreeMap<CheckKey, CheckState>,
    #[serde(default)]
    firing: BTreeMap<CheckKey, BTreeSet<String>>,
}

/// What the store holds, and whether it differs from what was last written.
#[derive(Debug, Default)]
struct Inner {
    contents: Contents,
    dirty: bool,
}

/// Check states and firing memory, shared by the scheduler and `run_check`.
///
/// [`CheckStore::save`] writes only when something changed since the last write, so a run
/// that leaves every state as it was costs no write and no `fsync`.
#[derive(Debug)]
pub struct CheckStore {
    path: PathBuf,
    inner: Mutex<Inner>,
    /// Held for a whole save, so two saves never share the temporary file.
    writing: Mutex<()>,
}

impl CheckStore {
    /// Opens `checks.json` in `state_dir`; a missing or unreadable file starts empty.
    pub fn open(state_dir: &Path) -> Result<Self, StateError> {
        let path = state_dir.join(CHECKS_FILE);
        let inner = match read_optional(&path)? {
            Some(bytes) => match serde_json::from_slice(&bytes) {
                Ok(contents) => Inner {
                    contents,
                    dirty: false,
                },
                Err(err) => {
                    tracing::warn!(%err, "check state is unreadable; starting over");
                    // The next save replaces the unreadable file.
                    Inner {
                        contents: Contents::default(),
                        dirty: true,
                    }
                }
            },
            None => Inner::default(),
        };
        Ok(Self {
            path,
            inner: Mutex::new(inner),
            writing: Mutex::new(()),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A copy of `key`'s state, empty for a check that never ran.
    #[must_use]
    pub fn state(&self, key: &CheckKey) -> CheckState {
        self.lock()
            .contents
            .states
            .get(key)
            .cloned()
            .unwrap_or_default()
    }

    /// Stores `key`'s state after a run.
    pub fn put_state(&self, key: &CheckKey, state: CheckState) {
        let mut inner = self.lock();
        if inner.contents.states.get(key) != Some(&state) {
            inner.contents.states.insert(key.clone(), state);
            inner.dirty = true;
        }
    }

    /// The targets of `key` that were firing after its last run.
    #[must_use]
    pub fn firing(&self, key: &CheckKey) -> BTreeSet<String> {
        self.lock()
            .contents
            .firing
            .get(key)
            .cloned()
            .unwrap_or_default()
    }

    /// Records the targets of `key` that are firing now.
    pub fn set_firing(&self, key: &CheckKey, targets: BTreeSet<String>) {
        let mut inner = self.lock();
        let changed = if targets.is_empty() {
            inner.contents.firing.remove(key).is_some()
        } else if inner.contents.firing.get(key) == Some(&targets) {
            false
        } else {
            inner.contents.firing.insert(key.clone(), targets);
            true
        };
        inner.dirty |= changed;
    }

    /// Writes everything to `checks.json` atomically, when anything changed since the last
    /// write. A failed write leaves the store marked as changed, so the next save retries.
    pub fn save(&self) -> Result<(), StateError> {
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let bytes = {
            let mut inner = self.lock();
            if !inner.dirty {
                return Ok(());
            }
            let bytes =
                serde_json::to_vec(&inner.contents).map_err(|e| StateError::new(&self.path, e))?;
            inner.dirty = false;
            bytes
        };
        let written = write_atomic(&self.path, &bytes, MODE);
        if written.is_err() {
            self.lock().dirty = true;
        }
        written
    }

    /// [`CheckStore::save`] for async callers: on the agent's multi-threaded runtime the write
    /// and its `fsync` never stall an async worker (see [`off_worker`]).
    pub fn save_off_worker(&self) -> Result<(), StateError> {
        off_worker(|| self.save())
    }
}

#[cfg(test)]
mod tests {
    use domovoi_core::CheckKey;

    use super::{CHECKS_FILE, CheckStore};

    fn key() -> CheckKey {
        CheckKey::parse("test.check").unwrap()
    }

    #[test]
    fn a_save_with_nothing_changed_does_not_rewrite_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CHECKS_FILE);
        let store = CheckStore::open(dir.path()).unwrap();
        store.put_state(&key(), store.state(&key()));
        store.set_firing(&key(), ["a".to_owned()].into());
        store.save().unwrap();
        assert!(path.exists());

        // The same values again change nothing, so the save writes nothing.
        std::fs::remove_file(&path).unwrap();
        store.put_state(&key(), store.state(&key()));
        store.set_firing(&key(), ["a".to_owned()].into());
        store.save().unwrap();
        assert!(!path.exists(), "an unchanged store is not written");

        // A real change is written.
        store.set_firing(&key(), ["b".to_owned()].into());
        store.save().unwrap();
        let reopened = CheckStore::open(dir.path()).unwrap();
        assert_eq!(reopened.firing(&key()), ["b".to_owned()].into());
    }

    #[test]
    fn a_failed_save_is_retried_by_the_next_one() {
        let dir = tempfile::tempdir().unwrap();
        let store = CheckStore::open(dir.path()).unwrap();
        store.set_firing(&key(), ["a".to_owned()].into());
        // A directory where the file belongs makes the rename fail.
        std::fs::create_dir(dir.path().join(CHECKS_FILE)).unwrap();
        assert!(store.save().is_err());
        std::fs::remove_dir(dir.path().join(CHECKS_FILE)).unwrap();
        store.save().unwrap();
        let reopened = CheckStore::open(dir.path()).unwrap();
        assert_eq!(reopened.firing(&key()), ["a".to_owned()].into());
    }
}

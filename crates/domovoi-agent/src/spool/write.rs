//! How the spool reaches the disk: appends, whole-file rewrites, compaction and the undo of a
//! failed push.

use std::io::Write;
use std::path::Path;

use super::faults::{FAULT, Stage};
use super::{MODE, Spool, line};
use crate::error::StateError;
use crate::fs_atomic::{read_optional, write_atomic};

impl Spool {
    /// Writes the batch just added, or puts the file back when that fails.
    pub(super) fn write(&mut self, path: &Path, text: &str) -> Result<(), StateError> {
        // Over its limits `shrink` changes the batches, and a new file has to be created whole,
        // so both go through `write_rewritten`; everything else appends one line.
        if self.shrink()? || !path.exists() {
            self.write_rewritten(path)?;
            // The rewrite left out every acknowledged line.
            self.dead = 0;
            Ok(())
        } else {
            self.write_appended(path, text)
        }
    }

    /// Appends one line. `spool.json` is left alone: the line carries its own `batch_seq`,
    /// which a reopening reads back. Once anything may have reached the file, every failure
    /// truncates it back to its length before the append.
    fn write_appended(&self, path: &Path, text: &str) -> Result<(), StateError> {
        let before = std::fs::metadata(path)
            .map_err(|e| StateError::new(path, e))?
            .len();
        // Opening the file writes nothing, so a failure up to here needs no undo.
        if self.fail_here(Stage::Open) {
            return Err(StateError::new(path, FAULT));
        }
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|e| StateError::new(path, e))?;
        let filled = self.fill(&mut file, path, text);
        drop(file);
        if let Err(err) = filled {
            self.truncate_to(path, before);
            return Err(err);
        }
        Ok(())
    }

    /// Writes the batch line and flushes it. A failure may leave part of the line in the file.
    fn fill(&self, file: &mut std::fs::File, path: &Path, text: &str) -> Result<(), StateError> {
        if self.fail_here(Stage::Append) {
            let half = text.len() / 2;
            let _ = file.write_all(&text.as_bytes()[..half]);
            return Err(StateError::new(path, FAULT));
        }
        file.write_all(text.as_bytes())
            .map_err(|e| StateError::new(path, e))?;
        if self.fail_here(Stage::Sync) {
            return Err(StateError::new(path, FAULT));
        }
        file.sync_data().map_err(|e| StateError::new(path, e))
    }

    /// Replaces the whole file with the batches in memory, then saves the metadata.
    ///
    /// The file's current bytes are read first, because they are the only way back when the
    /// metadata cannot be saved. An unreadable file aborts the push before anything is rewritten:
    /// the rewrite never starts without a valid snapshot.
    fn write_rewritten(&self, path: &Path) -> Result<(), StateError> {
        let previous = if self.fail_here(Stage::Snapshot) {
            Err(StateError::new(path, FAULT))
        } else {
            read_optional(path)
        }?;
        self.rewrite()?;
        if let Err(err) = self.save_meta() {
            self.restore(path, previous.as_deref());
            return Err(err);
        }
        Ok(())
    }

    /// Replaces the file with the batches in memory, leaving out acknowledged lines.
    pub(super) fn rewrite(&self) -> Result<(), StateError> {
        self.count_rewrite();
        let path = self.path();
        let mut text = String::with_capacity(self.bytes);
        for (batch, _) in &self.batches {
            text.push_str(&line(batch, &path)?);
        }
        write_atomic(&path, text.as_bytes(), MODE)
    }

    /// Drops the acknowledged lines from the file: truncates it when nothing is waiting, and
    /// rewrites it otherwise. `spool.json` already records the acknowledgement, so a crash at
    /// any point leaves a file whose acknowledged lines a reopening skips.
    pub(super) fn compact(&mut self) -> Result<(), StateError> {
        if self.batches.is_empty() {
            self.count_rewrite();
            let path = self.path();
            let truncated = std::fs::OpenOptions::new()
                .write(true)
                .open(&path)
                .and_then(|file| file.set_len(0).and_then(|()| file.sync_data()));
            match truncated {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(StateError::new(&path, e));
                }
                _ => {}
            }
        } else {
            self.rewrite()?;
        }
        self.dead = 0;
        Ok(())
    }

    /// Truncates the spool file back to `len`. A failure is logged: the batch is no longer in
    /// memory, but a restart may read it from disk and send it once.
    fn truncate_to(&self, path: &Path, len: u64) {
        let undone = if self.fail_here(Stage::Restore) {
            Err(StateError::new(path, FAULT))
        } else {
            std::fs::OpenOptions::new()
                .write(true)
                .open(path)
                .and_then(|file| file.set_len(len).and_then(|()| file.sync_data()))
                .map_err(|e| StateError::new(path, e))
        };
        if let Err(err) = undone {
            tracing::error!(
                %err,
                path = %path.display(),
                "could not undo a failed spool write; its batch may be resent after a restart"
            );
        }
    }

    /// Puts `previous` back after a rewrite whose metadata could not be saved, or removes the
    /// file when the push created it. `None` means the file did not exist when the rewrite
    /// started, so removing it undoes the push exactly. A failure is logged for the same reason
    /// as in [`Self::truncate_to`].
    fn restore(&self, path: &Path, previous: Option<&[u8]>) {
        let restored = if self.fail_here(Stage::Restore) {
            Err(StateError::new(path, FAULT))
        } else {
            match previous {
                Some(bytes) => write_atomic(path, bytes, MODE),
                None => match std::fs::remove_file(path) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                        Err(StateError::new(path, e))
                    }
                    _ => Ok(()),
                },
            }
        };
        if let Err(err) = restored {
            tracing::error!(
                %err,
                path = %path.display(),
                "could not restore the spool file after a failed write; its batch may be resent after a restart"
            );
        }
    }
}

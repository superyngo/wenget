//! Cross-process lock on the wenget root
//!
//! Commands that change `apps/`, `bin/`, the buckets or the cache hold it for their whole run,
//! so that e.g. `repair` cannot remove the staging directory of an `add` that is still running.
//! It is advisory: read-only commands do not take it. The system releases it when the process
//! ends, however it ends, so a leftover `.lock` file blocks nobody.

use crate::core::WenPaths;
use colored::Colorize;
use std::fs::{File, OpenOptions, TryLockError};

/// Holds the lock until dropped
pub struct RootLock(#[allow(dead_code)] File);

impl RootLock {
    /// Take the lock; while another process holds it, say so and wait.
    ///
    /// `None` without a root, which holds nothing to protect yet, or where locking does not
    /// work (no write access, some network file systems): the command then runs unlocked.
    pub fn acquire(paths: &WenPaths) -> Option<Self> {
        if !paths.root().exists() {
            return None;
        }
        let path = paths.lock_file();
        let result = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .and_then(|file| {
                match file.try_lock() {
                    Ok(()) => {}
                    Err(TryLockError::WouldBlock) => {
                        eprintln!(
                            "{}",
                            "Another wenget is running; waiting for it to finish (Ctrl-C to stop)..."
                                .yellow()
                        );
                        file.lock()?;
                    }
                    Err(TryLockError::Error(e)) => return Err(e),
                }
                Ok(Self(file))
            });
        result
            .inspect_err(|e| log::warn!("Running without a lock on {}: {e}", path.display()))
            .ok()
    }
}

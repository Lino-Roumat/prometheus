//! Copies whose answers are gone, so that nobody can undo with them any more.

use super::Undo;
use crate::problem::Result;
use std::collections::HashSet;
use std::fs;

impl Undo {
    /// Drops everything kept for folders in which no task is left that could be undone. `used` names those that are.
    pub fn tidy(&self, used: impl FnOnce() -> Result<Vec<String>>) -> Result<()> {
        let running = self.lock();
        // asked only now, so that no task can begin or end in between and be missed
        let used = used()?;
        let keys: HashSet<&str> = used.iter().chain(running.iter()).filter_map(|t| Some(t.split_once('.')?.0)).collect();
        for home in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            if !keys.contains(home.file_name().to_string_lossy().as_ref()) {
                fs::remove_dir_all(home.path())?;
            }
        }
        Ok(())
    }
}

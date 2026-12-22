//! One changed file, as it was before the task and as the task left it.

use super::{Snapshot, Undo};
use crate::problem::Result;
use std::fs;

/// Longer files are only named: nobody reads their changes here.
const BIGGEST: u64 = 2 << 20;

impl Undo {
    /// Its words before and after, empty where it was not there. `None` when it holds no words.
    pub fn see(&self, task: &str, path: &str) -> Result<Option<(String, String)>> {
        let (home, task) = self.find(task)?;
        let words = |s: &Snapshot| match s.entries.get(path) {
            None | Some(super::Entry::Folder) => Some(String::new()),
            Some(super::Entry::File { hash, size, .. }) if *size <= BIGGEST => {
                let all = String::from_utf8(fs::read(home.pieces.place(hash)).ok()?).ok()?;
                (!all.contains('\0')).then(|| all.trim_start_matches('\u{feff}').replace("\r\n", "\n"))
            }
            _ => None,
        };
        let after = task.after.as_ref().map(|a| home.snapshot(a)).transpose()?.unwrap_or_default();
        Ok(words(&home.snapshot(&task.before)?).zip(words(&after)))
    }
}

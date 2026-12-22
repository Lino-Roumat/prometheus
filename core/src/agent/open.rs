//! Files the person can open with one click, in the program Windows uses for them.

use crate::problem::{Problem, Result};
use crate::store::Store;
use std::path::{Path, PathBuf};

/// Only what is looked at. A file that is run when it is opened would leave the fence that way.
const LOOKED_AT: [&str; 13] = ["html", "htm", "png", "jpg", "jpeg", "gif", "webp", "svg", "pdf", "txt", "md", "csv", "mp4"];

/// Where a file is that this answer made or changed.
pub fn place(store: &Store, message: &str, path: &str) -> Result<PathBuf> {
    let gone = || Problem::new("not_found");
    let m = store.message(message)?;
    let changes = m.changes.as_ref().and_then(|c| c["changes"].as_array()).ok_or_else(gone)?;
    let looked_at = Path::new(path).extension().is_some_and(|e| LOOKED_AT.contains(&e.to_string_lossy().to_lowercase().as_str()));
    if !looked_at || !changes.iter().any(|c| c["path"] == path && c["kind"] != "deleted") {
        return Err(gone());
    }
    let project = store.chat(&m.chat_id)?.project_id.ok_or_else(gone)?;
    let root = Path::new(&store.project(&project)?.folder.ok_or_else(gone)?).canonicalize().map_err(|_| gone())?;
    // a link in the project can lead anywhere
    root.join(path).canonicalize().ok().filter(|p| p.starts_with(&root) && p.is_file()).ok_or_else(gone)
}

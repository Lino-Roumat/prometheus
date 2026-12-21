//! The daily copy of everything, and going back to one when the data is damaged.

use crate::problem::{Problem, Result};
use crate::store::Store;
use std::fs;
use std::path::{Path, PathBuf};

const KEEP: usize = 7;

pub fn today() -> String {
    time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc()).date().to_string()
}

/// The copies, oldest first.
pub fn copies(dir: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("prometheus-") && n.ends_with(".db")))
        .collect();
    all.sort();
    all
}

/// Makes the copy of the day, unless there is one, and keeps the last seven.
pub fn daily(store: &Store, dir: &Path, day: &str) -> Result<bool> {
    let to = dir.join(format!("prometheus-{day}.db"));
    if to.exists() {
        return Ok(false);
    }
    fs::create_dir_all(dir)?;
    // written under another name first, so a half-written copy is never mistaken for a good one
    let part = dir.join("being-written.tmp");
    let _ = fs::remove_file(&part);
    store.copy_to(&part)?;
    fs::rename(&part, &to)?;
    let all = copies(dir);
    for old in &all[..all.len().saturating_sub(KEEP)] {
        fs::remove_file(old)?;
    }
    Ok(true)
}

/// Opens the data. If it is damaged, puts it aside and opens the newest good copy instead.
/// The second part says what happened, when the person should know.
pub fn open_or_restore(file: &Path, copies_dir: &Path) -> Result<(Store, Option<Problem>)> {
    match Store::open(file) {
        Ok(s) => return Ok((s, None)),
        Err(p) if p.code != "damaged" => return Err(p),
        Err(_) => {}
    }
    let aside = file.with_extension(format!("damaged-{}.db", crate::store::now()));
    fs::rename(file, &aside)?;
    for side in ["-wal", "-shm"] {
        let name = |p: &Path| PathBuf::from(format!("{}{side}", p.display()));
        if name(file).exists() {
            fs::rename(name(file), name(&aside))?;
        }
    }
    for copy in copies(copies_dir).iter().rev() {
        fs::copy(copy, file)?;
        if let Ok(s) = Store::open(file) {
            let day = copy.file_stem().and_then(|n| n.to_str()).unwrap_or("").trim_start_matches("prometheus-").to_string();
            return Ok((s, Some(Problem::new("restored").detail(day))));
        }
        let _ = fs::remove_file(file);
    }
    Ok((Store::open(file)?, Some(Problem::new("nothing_to_restore"))))
}

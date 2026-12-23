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
    let work = tempfile::tempdir_in(dir)?;
    let part = work.path().join("snapshot.db");
    store.copy_to(&part)?;
    Store::verify(&part)?;
    fs::rename(&part, &to)?;
    let all = copies(dir);
    for old in &all[..all.len().saturating_sub(KEEP)] {
        fs::remove_file(old)?;
    }
    Ok(true)
}

fn side(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

/// Keep the database and all SQLite companions together. Put them back if a move fails.
fn install(file: &Path, staged: &Path) -> Result<Store> {
    let aside = file.with_extension(format!("damaged-{}.db", crate::store::new_id()));
    let mut moved = vec![];
    let result = (|| {
        for suffix in ["-wal", "-shm", "-journal", ""] {
            let (old, saved) = (side(file, suffix), side(&aside, suffix));
            if old.try_exists()? {
                fs::rename(&old, &saved)?;
                moved.push((old, saved));
            }
        }
        fs::rename(staged, file)?;
        match Store::open(file) {
            Ok(store) => Ok(store),
            Err(e) => {
                for suffix in ["-wal", "-shm", "-journal", ""] {
                    if side(file, suffix).try_exists()? {
                        fs::rename(side(file, suffix), side(staged, suffix))?;
                    }
                }
                Err(e)
            }
        }
    })();
    if result.is_err() {
        for (old, saved) in moved.into_iter().rev() {
            fs::rename(saved, old)?;
        }
    }
    result
}

/// Migrate a disposable copy. The original and the daily snapshots stay in place until
/// the candidate can be opened, closed and verified as a standalone database.
pub fn open_or_restore(file: &Path, copies_dir: &Path) -> Result<(Store, Option<Problem>)> {
    if file.try_exists()? {
        match Store::open(file) {
            Ok(s) => return Ok((s, None)),
            Err(p) if p.code != "damaged" => return Err(p),
            Err(_) => {}
        }
    } else if (!copies_dir.try_exists()? || fs::read_dir(copies_dir)?.next().is_none())
        && !side(file, "-wal").try_exists()? && !side(file, "-journal").try_exists()? {
        return Ok((Store::open(file)?, None));
    }

    let mut failure = Problem::new("nothing_to_restore");
    for copy in copies(copies_dir).iter().rev() {
        let work = tempfile::tempdir_in(file.parent().unwrap_or(Path::new(".")))?;
        let staged = work.path().join("recovered.db");
        let prepare = || -> Result<()> {
            fs::copy(&copy, &staged)?;
            drop(Store::open(&staged)?);
            if side(&staged, "-wal").metadata().is_ok_and(|m| m.len() > 0) {
                return Err(Problem::new("storage"));
            }
            Store::verify(&staged)
        };
        match prepare() {
            Ok(()) => {
                let day = copy.file_stem().and_then(|n| n.to_str()).unwrap_or("").trim_start_matches("prometheus-");
                let store = install(file, &staged)?;
                return Ok((store, Some(Problem::new("restored").detail(day.split('T').next().unwrap_or(day)))));
            }
            Err(e) if e.code == "newer_data" => return Err(e),
            Err(e) if e.code != "damaged" => failure = e,
            Err(_) => {}
        }
    }
    // Never seed the backup rotation with a freshly created empty database after a failure.
    Err(failure)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    #[test]
    fn empty_main_skips_unusable_newer_copies_and_preserves_every_original() {
        let root = tempfile::tempdir().unwrap();
        let db = root.path().join("prometheus.db");
        let dir = root.path().join("copies");
        let (store, notice) = open_or_restore(&db, &dir).unwrap();
        assert_eq!(notice, None);
        Connection::open(&db).unwrap().execute_batch("INSERT INTO chats(id,title,effort,created_at,updated_at) VALUES ('abc','Recovered','off',0,0)").unwrap();
        daily(&store, &dir, "2026-01-01").unwrap();
        drop(store);
        let valid = copies(&dir).pop().unwrap();
        let before = fs::read(&valid).unwrap();
        fs::write(&db, []).unwrap();
        let empty = dir.join("prometheus-2026-01-02.db");
        fs::write(&empty, []).unwrap();
        Connection::open(dir.join("prometheus-2026-01-03.db")).unwrap().execute_batch("PRAGMA user_version=7; CREATE TABLE other(x)").unwrap();
        fs::create_dir(dir.join("prometheus-2026-01-04.db")).unwrap();
        let (store, notice) = open_or_restore(&db, &dir).unwrap();
        assert_eq!(notice, Some(Problem::new("restored").detail("2026-01-01")));
        assert_eq!(store.chat("abc").unwrap().title, "Recovered");
        assert_eq!(before, fs::read(valid).unwrap());
        assert_eq!(fs::metadata(empty).unwrap().len(), 0);
        assert!(fs::read_dir(root.path()).unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains("damaged")));
    }

    #[test]
    fn no_replacement_when_restore_fails_or_database_is_newer() {
        let root = tempfile::tempdir().unwrap();
        let db = root.path().join("prometheus.db");
        let dir = root.path().join("copies");
        fs::write(&db, []).unwrap();
        assert_eq!(open_or_restore(&db, &dir).err().unwrap().code, "nothing_to_restore");
        assert_eq!(db.metadata().unwrap().len(), 0);
        Connection::open(&db).unwrap().execute_batch("PRAGMA user_version=555").unwrap();
        assert_eq!(open_or_restore(&db, &dir).err().unwrap().code, "newer_data");
        let original = fs::read(&db).unwrap();
        assert!(install(&db, &root.path().join("missing")).is_err());
        assert_eq!(fs::read(&db).unwrap(), original);
    }
}

//! The daily copy of everything, and going back to one when the data is damaged.

use crate::problem::{Problem, Result};
use crate::store::Store;
use std::fs;
use std::path::{Path, PathBuf};

const KEEP: usize = 7;
/// Copies made before an update are kept apart, so they never push out a day.
const KEEP_UPDATES: usize = 2;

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
    make(store, dir, day)
}

/// One more copy of today, right before an update.
pub fn before_update(store: &Store, dir: &Path) -> Result<bool> {
    make(store, dir, &format!("{}T{}", today(), crate::store::now()))
}

fn make(store: &Store, dir: &Path, day: &str) -> Result<bool> {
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
    let for_update = |p: &PathBuf| p.file_name().is_some_and(|n| n.to_string_lossy().contains('T'));
    let (updates, days): (Vec<_>, Vec<_>) = copies(dir).into_iter().partition(for_update);
    for (all, keep) in [(updates, KEEP_UPDATES), (days, KEEP)] {
        for old in &all[..all.len().saturating_sub(keep)] {
            fs::remove_file(old)?;
        }
    }
    Ok(true)
}

/// Moves the data and its copies into a folder of their own, so that the next start begins empty. Nothing is
/// deleted. Only for data that could not be opened.
pub fn put_aside(folder: &Path) -> Result<PathBuf> {
    let kept = folder.join(format!("kept-{}-{}", today(), crate::store::now()));
    fs::create_dir(&kept)?;
    let mut moved: Vec<(PathBuf, PathBuf)> = vec![];
    for name in ["prometheus.db", "prometheus.db-wal", "prometheus.db-shm", "prometheus.db-journal", "copies"] {
        let (from, to) = (folder.join(name), kept.join(name));
        let done = from.try_exists().and_then(|there| if there { fs::rename(&from, &to).map(|()| moved.push((from, to))) } else { Ok(()) });
        if let Err(e) = done {
            for (from, to) in moved.into_iter().rev() {
                fs::rename(to, from)?;
            }
            let _ = fs::remove_dir(&kept);
            return Err(e.into());
        }
    }
    Ok(kept)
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

    #[test]
    fn copies_before_an_update_leave_the_seven_days_alone() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("copies");
        let (store, _) = open_or_restore(&root.path().join("prometheus.db"), &dir).unwrap();
        for day in 1..=8 {
            daily(&store, &dir, &format!("2026-01-0{day}")).unwrap();
        }
        for n in 1..=5 {
            make(&store, &dir, &format!("2026-01-08T{n}")).unwrap();
        }
        let names: Vec<String> = copies(&dir).iter().map(|p| p.file_stem().unwrap().to_string_lossy()["prometheus-2026-01-0".len()..].into()).collect();
        assert_eq!(names, ["2", "3", "4", "5", "6", "7", "8", "8T4", "8T5"]);
    }

    #[test]
    fn data_that_can_not_be_opened_is_put_aside_whole() {
        let root = tempfile::tempdir().unwrap();
        let (db, dir) = (root.path().join("prometheus.db"), root.path().join("copies"));
        fs::write(&db, "no database").unwrap();
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("prometheus-2026-01-01.db"), "no copy").unwrap();
        fs::write(root.path().join("other.txt"), "stays").unwrap();
        assert!(open_or_restore(&db, &dir).is_err());
        let kept = put_aside(root.path()).unwrap();
        assert_eq!(fs::read_to_string(kept.join("prometheus.db")).unwrap(), "no database");
        assert_eq!(fs::read_to_string(kept.join("copies/prometheus-2026-01-01.db")).unwrap(), "no copy");
        assert!(root.path().join("other.txt").exists());
        assert_eq!(open_or_restore(&db, &dir).unwrap().1, None, "the next start begins empty");
    }
}

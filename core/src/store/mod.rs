//! The one place that reads and writes saved data. Each public function is one complete change:
//! either all of it is saved or none of it.

mod changes;
mod chats;
mod files;
mod memory;
mod messages;
mod projects;
mod search;
mod services;
mod settings;
mod steps;

pub use chats::{Chat, ChatChange};
pub use files::{FileInfo, NewFile};
pub use memory::{Fact, Kind, Lesson, Memory, MemoryStep};
pub use messages::{FilesLeft, Finish, Message, NewAnswer, State};
pub use projects::{Project, ProjectChange, Pull, Repo};
pub use services::Service;
pub use steps::{NewStep, Step, StepState, Used};

use crate::problem::{Problem, Result};
use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

/// Each entry upgrades the data by one version. Only ever add to the end.
const UPGRADES: &[&str] = &[include_str!("schema.sql"), include_str!("projects.sql"), include_str!("memory.sql"), include_str!("steps.sql"), include_str!("web.sql"), include_str!("agent.sql"), include_str!("github.sql")];

/// Settings the app keeps for itself, such as the models last seen in a closed app.
pub const PRIVATE: &str = "seen:";

pub struct Store {
    path: PathBuf,
    db: Mutex<Connection>,
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

impl Store {
    pub fn open(path: &Path) -> Result<Store> {
        let mut db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "synchronous", "NORMAL")?;
        db.pragma_update(None, "foreign_keys", true)?;
        let health: String = db.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
        if health != "ok" {
            return Err(Problem::new("damaged").detail(health));
        }
        upgrade(&mut db)?;
        let store = Store { path: path.into(), db: Mutex::new(db) };
        store.tidy()?;
        Ok(store)
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Runs once at start: answers that were still being written when the app closed keep their text
    /// and are marked, and files that were attached but never sent are dropped.
    fn tidy(&self) -> Result<()> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let cut: Vec<String> = tx
            .prepare("SELECT id FROM messages WHERE state IN ('waiting', 'running')")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for id in cut {
            tx.execute("UPDATE messages SET state = 'interrupted' WHERE id = ?1", [&id])?;
            steps::stop(&tx, &id)?;
            search::index_message(&tx, &id)?;
        }
        files::drop_all_unused(&tx)?;
        tx.commit()?;
        Ok(())
    }

    /// Writes a complete, separate copy of everything to `to`.
    pub fn copy_to(&self, to: &Path) -> Result<()> {
        // its own connection, so chats stay usable while a large copy is written
        let db = Connection::open_with_flags(&self.path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        db.busy_timeout(std::time::Duration::from_secs(30))?;
        db.execute("VACUUM INTO ?1", [to.to_string_lossy()])?;
        Ok(())
    }
}

fn upgrade(db: &mut Connection) -> Result<()> {
    let have: usize = db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? as usize;
    if have > UPGRADES.len() {
        // saved by a newer Prometheus: changing it could lose something
        return Err(Problem::new("newer_data"));
    }
    for (n, sql) in UPGRADES.iter().enumerate().skip(have) {
        let tx = db.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (n + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_from_the_first_version_is_upgraded_and_kept() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("a.db");
        let old = Connection::open(&file).unwrap();
        old.execute_batch(UPGRADES[0]).unwrap();
        old.execute_batch("PRAGMA user_version = 1; INSERT INTO chats (id, title, effort, created_at, updated_at) VALUES ('c', 'Old chat', 'off', 1, 1);
            INSERT INTO messages (id, chat_id, role, body, state, created_at) VALUES ('m', 'c', 'user', 'I live in Lyon', 'done', 1);").unwrap();
        drop(old);
        let store = Store::open(&file).unwrap();
        let chat = store.chat("c").unwrap();
        assert_eq!((chat.title.as_str(), chat.project_id, chat.web), ("Old chat", None, true));
        assert!(store.projects().unwrap().is_empty());
        assert!(store.unlearned("m").unwrap().is_empty(), "old questions are not searched for facts");
        drop(store);
        assert!(Store::open(&file).is_ok());
    }
}

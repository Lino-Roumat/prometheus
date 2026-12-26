//! The one place that reads and writes saved data. Each public function is one complete change:
//! either all of it is saved or none of it.

mod changes;
mod chats;
mod creations;
mod files;
mod links;
mod memory;
mod messages;
mod projects;
mod search;
mod services;
mod settings;
mod steps;
mod threads;
mod versions;
mod zipped;

pub use chats::{Chat, ChatChange, NewChat};
pub use creations::CreationMark;
pub use files::{FileInfo, NewFile, StoredFile};
pub use links::{Act, Copy, Link};
pub use memory::{Fact, Kind, Lesson, Memory, MemoryStep};
pub use messages::{FilesLeft, Finish, Message, NewAnswer, NewQuestion, State, Usage};
pub use projects::{Project, ProjectChange, Pull, Repo};
pub use services::Service;
pub use steps::{NewStep, Step, StepState, Used, ALONE};
pub use zipped::ZIP;
pub use threads::{Brought, ANSWERS, ASKED, JOB, RESULTS};

use crate::problem::{Problem, Result};
use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

/// Each entry upgrades the data by one version. Only ever add to the end.
const UPGRADES: &[&str] = &[include_str!("schema.sql"), include_str!("projects.sql"), include_str!("memory.sql"), include_str!("steps.sql"), include_str!("web.sql"), include_str!("agent.sql"), include_str!("github.sql"), include_str!("usage.sql"), include_str!("creations.sql"), include_str!("threads.sql"), include_str!("archive.sql"), include_str!("files.sql"), include_str!("links.sql")];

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
        let existing = path.try_exists()?;
        if existing && path.metadata()?.len() == 0 {
            return Err(Problem::new("damaged"));
        }
        let mut db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        if existing {
            validate(&db)?;
        }
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "synchronous", "NORMAL")?;
        db.pragma_update(None, "foreign_keys", true)?;
        upgrade(&mut db)?;
        let store = Store { path: path.into(), db: Mutex::new(db) };
        store.tidy()?;
        Ok(store)
    }

    /// One consistent view for an export, even if a file changes while we write the archive.
    pub(crate) fn snapshot(&self) -> Result<Store> {
        let db = Connection::open_with_flags(&self.path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        db.execute_batch("BEGIN")?;
        Ok(Store { path: self.path.clone(), db: Mutex::new(db) })
    }

    /// Check the snapshot without migrating it or removing unsent attachments.
    pub(crate) fn verify(path: &Path) -> Result<()> {
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        validate(&db)?;
        if db.prepare("PRAGMA foreign_key_check")?.exists([])? {
            return Err(Problem::new("damaged"));
        }
        Ok(())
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

/// A blank SQLite file passes quick_check. Check the version and the tables expected at that
/// version before running migrations. An actual new installation is the only version zero.
fn validate(db: &Connection) -> Result<()> {
    let have: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if have > UPGRADES.len() as i64 {
        return Err(Problem::new("newer_data"));
    }
    let health: String = db.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
    if have < 1 || health != "ok" {
        return Err(Problem::new("damaged"));
    }
    let required: [&str; UPGRADES.len()] = [
        "SELECT chats.id, chats.title, messages.body, messages.state, settings.key, files.id, message_files.file_id,
         services.id, chosen_models.model_id, favourites.model, words.body FROM chats, messages, settings, files,
         message_files, services, chosen_models, favourites, words",
        "SELECT chats.project_id, messages.files_left, projects.id, project_files.file_id FROM chats, messages, projects, project_files",
        "SELECT messages.learned, messages.facts_left, memories.id, memory_steps.message_id FROM messages, memories, memory_steps",
        "SELECT message_id, shown FROM steps",
        "SELECT web FROM chats",
        "SELECT projects.folder, changes.task FROM projects, changes",
        "SELECT repo FROM projects",
        "SELECT usage FROM messages",
        "SELECT creations.hidden, kept.value FROM creations, kept",
        "SELECT chats.main, chats.branch_of, messages.copy_of, messages.brings, messages.said, jobs.brought FROM chats, messages, jobs",
        "SELECT chats.archived, projects.archived, creations.deleted FROM chats, projects, creations",
        "SELECT files.changed_at, file_versions.text, file_kept.value FROM files, file_versions, file_kept",
        "SELECT creation_id, chat_id, answer_id, act FROM links",
    ];
    for sql in required.iter().take(have as usize) {
        if let Err(e) = db.prepare(sql) {
            return Err(if e.sqlite_error_code() == Some(rusqlite::ErrorCode::Unknown) {
                Problem::new("damaged").detail(e.to_string())
            } else {
                e.into()
            });
        }
    }
    Ok(())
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

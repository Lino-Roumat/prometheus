use super::Store;
use crate::problem::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

/// A copy that was made for an answer.
pub struct Copy {
    pub message_id: String,
    pub task: String,
}

pub fn of_message(db: &Connection, message_id: &str) -> Result<Option<Value>> {
    let about: Option<Option<String>> = db.prepare_cached("SELECT about FROM changes WHERE message_id = ?1")?.query_row([message_id], |r| r.get(0)).optional()?;
    Ok(about.flatten().and_then(|a| serde_json::from_str(&a).ok()))
}

impl Store {
    pub fn begin_changes(&self, message_id: &str, task: &str, folder: &str) -> Result<()> {
        self.db().execute("INSERT INTO changes (message_id, task, folder) VALUES (?1, ?2, ?3)", params![message_id, task, folder])?;
        Ok(())
    }

    /// `None` when nothing was changed after all.
    pub fn save_changes(&self, message_id: &str, about: Option<&Value>) -> Result<()> {
        match about {
            Some(a) => self.db().execute("UPDATE changes SET about = ?2 WHERE message_id = ?1", params![message_id, a.to_string()])?,
            None => self.db().execute("DELETE FROM changes WHERE message_id = ?1", [message_id])?,
        };
        Ok(())
    }

    pub fn copy_of(&self, message_id: &str) -> Result<Copy> {
        Ok(self.db().query_row("SELECT message_id, task FROM changes WHERE message_id = ?1", [message_id], |r| Ok(Copy { message_id: r.get(0)?, task: r.get(1)? }))?)
    }

    /// The copies that an answer still has.
    pub fn copies_in_use(&self) -> Result<Vec<String>> {
        Ok(self.db().prepare("SELECT task FROM changes")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    /// Answers that were changing files when Prometheus closed.
    pub fn unfinished_changes(&self) -> Result<Vec<Copy>> {
        Ok(self
            .db()
            .prepare("SELECT message_id, task FROM changes WHERE about IS NULL")?
            .query_map([], |r| Ok(Copy { message_id: r.get(0)?, task: r.get(1)? }))?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// Whether an earlier answer made this file in this folder.
    pub fn made_by_answer(&self, folder: &str, path: &str) -> Result<bool> {
        let found: Vec<String> = self
            .db()
            .prepare("SELECT about FROM changes WHERE folder = ?1 AND about IS NOT NULL")?
            .query_map([folder], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let made = |about: &str| {
            let v: Value = serde_json::from_str(about).unwrap_or_default();
            v["changes"].as_array().is_some_and(|c| c.iter().any(|c| c["kind"] == "new" && c["path"] == path))
        };
        Ok(found.iter().any(|a| made(a)))
    }
}

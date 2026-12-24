use super::{files, now, search, NewAnswer, State, Store};
use crate::problem::{Problem, Result};
use rusqlite::{params, Row};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Chat {
    pub id: String,
    pub title: String,
    pub named: bool,
    pub pinned: bool,
    pub model: Option<String>,
    pub effort: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub project_id: Option<String>,
    /// The model may search the web.
    pub web: bool,
    /// The main chat of its project.
    pub main: bool,
    /// The chat it was branched off from, while that exists.
    pub branch_of: Option<String>,
    /// The chat that first gave it a job, while that exists.
    pub parent: Option<String>,
    /// It gave out jobs itself and has not heard of all of them, so its last answer is not its last word.
    pub waits: bool,
    /// How its last answer ended, or that it is being written.
    pub last: Option<State>,
    /// The person put it away.
    pub archived: bool,
}

/// A chat about to begin.
#[derive(Default)]
pub struct NewChat<'a> {
    pub title: &'a str,
    /// The title stays, whatever a model would call it.
    pub named: bool,
    pub project: Option<&'a str>,
    pub main: bool,
}

/// Only what is given is changed.
#[derive(Serialize, Deserialize, Default, Debug, Clone, PartialEq)]
#[serde(default)]
pub struct ChatChange {
    pub title: Option<String>,
    pub pinned: Option<bool>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub web: Option<bool>,
    /// Empty takes the chat out of its project.
    #[serde(rename = "projectId")]
    pub project_id: Option<String>,
    pub archived: Option<bool>,
}

pub(super) const COLUMNS: &str = concat!(
    "id, title, named, pinned, model, effort, created_at, updated_at, project_id, web, main, branch_of,
     (SELECT main_id FROM jobs WHERE thread_id = chats.id ORDER BY rowid LIMIT 1), ",
    include_str!("waits.sql"),
    ", (SELECT state FROM messages WHERE id = chats.head), archived"
);

pub(super) fn read(r: &Row) -> rusqlite::Result<Chat> {
    Ok(Chat {
        id: r.get(0)?,
        title: r.get(1)?,
        named: r.get(2)?,
        pinned: r.get(3)?,
        model: r.get(4)?,
        effort: r.get(5)?,
        created_at: r.get(6)?,
        updated_at: r.get(7)?,
        project_id: r.get(8)?,
        web: r.get(9)?,
        main: r.get(10)?,
        branch_of: r.get(11)?,
        parent: r.get(12)?,
        waits: r.get(13)?,
        last: r.get::<_, Option<String>>(14)?.map(|s| State::parse(&s)),
        archived: r.get(15)?,
    })
}

impl Store {
    pub fn chats(&self) -> Result<Vec<Chat>> {
        let db = self.db();
        let mut q = db.prepare(&format!("SELECT {COLUMNS} FROM chats ORDER BY updated_at DESC, id"))?;
        let rows = q.query_map([], read)?.collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// The chats in which a model on this PC wrote something.
    pub fn written_locally(&self) -> Result<HashSet<String>> {
        let db = self.db();
        let mut q = db.prepare("SELECT DISTINCT chat_id FROM messages WHERE place = 'local'")?;
        let all = q.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(all)
    }

    pub fn chat(&self, id: &str) -> Result<Chat> {
        Ok(self.db().query_row(&format!("SELECT {COLUMNS} FROM chats WHERE id = ?1"), [id], read)?)
    }

    pub fn change_chat(&self, id: &str, change: &ChatChange) -> Result<Chat> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let main: bool = tx.query_row("SELECT main FROM chats WHERE id = ?1", [id], |r| r.get(0))?;
        // a main chat goes where its project goes
        if main && (change.project_id.is_some() || change.archived == Some(true)) {
            return Err(Problem::new("bad_request"));
        }
        if let Some(title) = change.title.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            tx.execute("UPDATE chats SET title = ?2, named = 1 WHERE id = ?1", params![id, title])?;
            search::index_title(&tx, id, title)?;
        }
        tx.execute(
            "UPDATE chats SET pinned = coalesce(?2, pinned), model = coalesce(?3, model), effort = coalesce(?4, effort),
             project_id = nullif(coalesce(?5, project_id), ''), web = coalesce(?6, web), archived = coalesce(?7, archived) WHERE id = ?1",
            params![id, change.pinned, change.model, change.effort, change.project_id, change.web, change.archived],
        )?;
        let chat = tx.query_row(&format!("SELECT {COLUMNS} FROM chats WHERE id = ?1"), [id], read)?;
        tx.commit()?;
        Ok(chat)
    }

    /// A name suggested by the model. It never replaces one the person chose.
    pub fn suggest_title(&self, id: &str, title: &str) -> Result<Chat> {
        let mut db = self.db();
        let tx = db.transaction()?;
        if tx.execute("UPDATE chats SET title = ?2 WHERE id = ?1 AND named = 0", params![id, title])? > 0 {
            search::index_title(&tx, id, title)?;
        }
        let chat = tx.query_row(&format!("SELECT {COLUMNS} FROM chats WHERE id = ?1"), [id], read)?;
        tx.commit()?;
        Ok(chat)
    }

    pub fn delete_chat(&self, id: &str) -> Result<()> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let had = files::of_chat(&tx, id)?;
        tx.execute("DELETE FROM words WHERE chat_id = ?1", [id])?;
        tx.execute("DELETE FROM chats WHERE id = ?1", [id])?;
        files::drop_unused(&tx, &had)?;
        tx.commit()?;
        Ok(())
    }

    pub(super) fn insert_chat(tx: &rusqlite::Transaction, id: &str, c: &NewChat, a: &NewAnswer) -> Result<()> {
        // two that begin at the same moment still have an order
        let newest: Option<i64> = tx.query_row("SELECT max(created_at) FROM chats", [], |r| r.get(0))?;
        let t = now();
        let t = newest.filter(|n| (t..t + 100).contains(n)).map_or(t, |n| n + 1);
        tx.execute(
            "INSERT INTO chats (id, title, model, effort, created_at, updated_at, project_id, web, named, main) VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6, ?7, ?8, ?9)",
            params![id, c.title, a.model.key, a.effort, t, c.project, a.web, c.named, c.main],
        )?;
        search::index_title(tx, id, c.title)
    }
}

use super::{files, now, search, NewAnswer, Store};
use crate::problem::Result;
use rusqlite::{params, Row};
use serde::{Deserialize, Serialize};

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
}

/// Only what is given is changed.
#[derive(Deserialize, Default, Debug)]
pub struct ChatChange {
    pub title: Option<String>,
    pub pinned: Option<bool>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub web: Option<bool>,
    /// Empty takes the chat out of its project.
    #[serde(rename = "projectId")]
    pub project_id: Option<String>,
}

const COLUMNS: &str = "id, title, named, pinned, model, effort, created_at, updated_at, project_id, web";

fn read(r: &Row) -> rusqlite::Result<Chat> {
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
    })
}

impl Store {
    pub fn chats(&self) -> Result<Vec<Chat>> {
        let db = self.db();
        let mut q = db.prepare(&format!("SELECT {COLUMNS} FROM chats ORDER BY updated_at DESC, id"))?;
        let rows = q.query_map([], read)?.collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn chat(&self, id: &str) -> Result<Chat> {
        Ok(self.db().query_row(&format!("SELECT {COLUMNS} FROM chats WHERE id = ?1"), [id], read)?)
    }

    pub fn change_chat(&self, id: &str, change: &ChatChange) -> Result<Chat> {
        let mut db = self.db();
        let tx = db.transaction()?;
        if let Some(title) = change.title.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            tx.execute("UPDATE chats SET title = ?2, named = 1 WHERE id = ?1", params![id, title])?;
            search::index_title(&tx, id, title)?;
        }
        tx.execute(
            "UPDATE chats SET pinned = coalesce(?2, pinned), model = coalesce(?3, model), effort = coalesce(?4, effort),
             project_id = nullif(coalesce(?5, project_id), ''), web = coalesce(?6, web) WHERE id = ?1",
            params![id, change.pinned, change.model, change.effort, change.project_id, change.web],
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

    pub(super) fn insert_chat(tx: &rusqlite::Transaction, id: &str, title: &str, project: Option<&str>, a: &NewAnswer) -> Result<()> {
        let t = now();
        tx.execute(
            "INSERT INTO chats (id, title, model, effort, created_at, updated_at, project_id, web) VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6, ?7)",
            params![id, title, a.model.key, a.effort, t, project, a.web],
        )?;
        search::index_title(tx, id, title)
    }
}

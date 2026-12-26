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

impl Chat {
    // Omit automatic titles and streaming timestamps. User choices must survive Undo.
    pub fn choices(&self) -> ChatChange {
        ChatChange {
            title: self.named.then(|| self.title.clone()), pinned: Some(self.pinned), model: self.model.clone(),
            effort: Some(self.effort.clone()), web: Some(self.web), project_id: self.project_id.clone(),
            archived: Some(self.archived),
        }
    }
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

    fn unchanged(db: &rusqlite::Connection, id: &str, expected: &ChatChange) -> Result<()> {
        let c = db.query_row(&format!("SELECT {COLUMNS} FROM chats WHERE id = ?1"), [id], read)?;
        let count: i64 = db.query_row("SELECT count(*) FROM messages WHERE chat_id = ?1", [id], |r| r.get(0))?;
        let used: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM chats WHERE branch_of = ?1)
            OR EXISTS(SELECT 1 FROM jobs WHERE main_id = ?1 OR thread_id = ?1)", [id], |r| r.get(0))?;
        if count != 2 || used || c.main || &c.choices() != expected {
            return Err(Problem::new("undo_late"));
        }
        Ok(())
    }

    pub fn check_undo(&self, id: &str, expected: &ChatChange) -> Result<()> {
        Self::unchanged(&self.db(), id, expected)
    }

    pub fn delete_chat(&self, id: &str, original: Option<&ChatChange>) -> Result<()> {
        let mut db = self.db();
        let tx = db.transaction()?;
        if let Some(expected) = original {
            Self::unchanged(&tx, id, expected)?;
        }
        let had = Self::drop_chat(&tx, id)?;
        files::drop_unused(&tx, &had)?;
        tx.commit()?;
        Ok(())
    }

    /// Everything of one chat but its files, which something else may need. Gives back which it had.
    pub(super) fn drop_chat(tx: &rusqlite::Transaction, id: &str) -> Result<Vec<String>> {
        Self::forget_jobs(tx, id)?;
        let had = files::of_chat(tx, id)?;
        // Avoid recursive cascades beyond SQLite's trigger depth on long threads.
        tx.execute("UPDATE messages SET parent_id = NULL WHERE chat_id = ?1", [id])?;
        tx.execute("DELETE FROM words WHERE chat_id = ?1", [id])?;
        tx.execute("DELETE FROM chats WHERE id = ?1", [id])?;
        Ok(had)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deep_history_keeps_other_results_and_deletion_is_atomic() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("chats.db")).unwrap();
        {
            let mut db = store.db();
            let tx = db.transaction().unwrap();
            tx.execute_batch("INSERT INTO chats(id,title,effort,created_at,updated_at)
                VALUES ('old','Old','off',1,1),('new','New','off',2,2);
                INSERT INTO jobs(id,main_id,thread_id,brought,created_at) VALUES('job','old','new',1,1);
                INSERT INTO words(body,chat_id,message_id) VALUES('match','old','first');
                CREATE TRIGGER stop_delete BEFORE DELETE ON chats BEGIN SELECT RAISE(ABORT,'stop'); END;").unwrap();
            for i in 0..1500 {
                let parent = (i > 0).then(|| (i - 1).to_string());
                tx.execute("INSERT INTO messages(id,chat_id,parent_id,role,body,state,created_at)
                    VALUES(?1,'new',?2,'user','match','done',0)", params![i.to_string(), parent]).unwrap();
                tx.execute("INSERT INTO words(body,chat_id,message_id) VALUES('match','new',?1)", [i.to_string()]).unwrap();
            }
            tx.commit().unwrap();
        }
        assert_eq!(store.search("match").unwrap().len(), 2);
        assert!(store.delete_chat("new", None).is_err());
        assert_eq!(store.chat("new").unwrap().parent.as_deref(), Some("old"));
        assert_eq!(store.search("match").unwrap().len(), 2);
        store.db().execute_batch("DROP TRIGGER stop_delete").unwrap();
        store.delete_chat("new", None).unwrap();
        assert_eq!(store.chats().unwrap().len(), 1);
        assert_eq!(store.search("match").unwrap()[0].chat_id, "old");
    }
}

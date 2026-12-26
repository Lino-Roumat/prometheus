//! What was brought into a chat from somewhere else: something a model made, or a whole conversation. Its words are
//! kept as a file of the question or answer that brought it. When a model changes a creation in another chat than
//! the one it was made in, that file is a new version of it, for every chat.

use super::files::MAX_BYTES;
use super::{new_id, now, Store};
use crate::problem::{Problem, Result};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Where a file came from, when it was not from the person's PC.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Link {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub creation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chat: Option<String>,
    pub kind: String,
    pub language: String,
    /// A model on this PC wrote some of it.
    pub local: bool,
}

/// The words of a creation, as a screen found them.
#[derive(Deserialize, Clone, Debug)]
pub struct Copy {
    /// The creation.
    pub id: String,
    pub name: String,
    pub kind: String,
    pub language: String,
    pub content: String,
}

/// A version of a creation that no answer holds, for the screen.
#[derive(Serialize, Clone, Debug)]
pub struct Version {
    pub file: String,
    /// In a branch, the copy of it there.
    pub creation: String,
    pub name: String,
    pub kind: String,
    pub language: String,
    pub content: String,
    pub at: i64,
    /// The message of this chat that brought it. None when it was changed in another one.
    pub message: Option<String>,
    /// The chat it was brought or changed in, while that exists.
    pub chat: Option<String>,
    pub changed: bool,
    /// The answer it was first made in is not there any more.
    pub gone: bool,
}

#[derive(PartialEq, Clone, Copy)]
pub enum Act {
    Brought,
    Changed,
}

/// The columns of a link behind the others of a file, see `ABOUT` in files.rs.
pub(super) const COLUMNS: &str = "l.creation_id, l.chat_id, l.kind, l.language, l.local, l.file_id IS NOT NULL";

pub(super) fn read(r: &Row, from: usize) -> rusqlite::Result<Option<Link>> {
    if !r.get::<_, bool>(from + 5)? {
        return Ok(None);
    }
    Ok(Some(Link { creation: r.get(from)?, chat: r.get(from + 1)?, kind: r.get(from + 2)?, language: r.get(from + 3)?, local: r.get(from + 4)? }))
}

pub(super) fn answer_of(creation: &str) -> &str {
    creation.split('/').next().unwrap_or_default()
}

/// The newest change of a creation outside of its chat.
fn newest(db: &Connection, creation: &str) -> Result<Option<String>> {
    Ok(db.query_row("SELECT file_id FROM links WHERE creation_id = ?1 AND act = 'changed' ORDER BY created_at DESC LIMIT 1", [creation], |r| r.get(0)).optional()?)
}

fn insert(db: &Connection, name: &str, words: &str, link: &Link, act: Act) -> Result<String> {
    if words.len() > MAX_BYTES {
        return Err(Problem::new("file_too_big"));
    }
    let id = new_id();
    db.execute("INSERT INTO files (id, name, kind, mime, size, text) VALUES (?1, ?2, 'text', 'text/plain', ?3, ?4)", params![id, name, words.len() as i64, words])?;
    // two changes in the same moment still have an order
    db.execute(
        "INSERT INTO links (file_id, creation_id, chat_id, answer_id, kind, language, act, local, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, max(?9, coalesce((SELECT max(created_at) + 1 FROM links WHERE creation_id = ?2), 0)))",
        params![id, link.creation, link.chat, link.creation.as_deref().map(answer_of), link.kind, link.language, if act == Act::Changed { "changed" } else { "brought" }, link.local, now()],
    )?;
    Ok(id)
}

const VERSION: &str = "f.id, l.creation_id, l.answer_id, f.name, l.kind, l.language, f.text, l.created_at, l.act = 'changed', NOT EXISTS (SELECT 1 FROM messages WHERE id = l.answer_id)";

fn version(r: &Row, message: Option<String>, chat: Option<String>, copy: Option<String>) -> rusqlite::Result<Version> {
    let (creation, answer): (String, String) = (r.get(1)?, r.get(2)?);
    let creation = copy.map(|c| format!("{c}{}", &creation[answer.len()..])).unwrap_or(creation);
    Ok(Version { file: r.get(0)?, creation, name: r.get(3)?, kind: r.get(4)?, language: r.get(5)?, content: r.get(6)?, at: r.get(7)?, message, chat, changed: r.get(8)?, gone: r.get(9)? })
}

/// Everything this chat needs to know besides its own words: what its messages brought, and how the creations that
/// were made in it were changed elsewhere, oldest first.
pub(super) fn versions(db: &Connection, chat: &str) -> Result<Vec<Version>> {
    let mut own = db.prepare_cached(&format!(
        "WITH RECURSIVE line (id, parent, depth) AS (
           SELECT m.id, m.parent_id, 0 FROM chats c JOIN messages m ON m.id = c.head WHERE c.id = ?1
           UNION ALL SELECT m.id, m.parent_id, depth + 1 FROM line JOIN messages m ON m.id = line.parent)
         SELECT {VERSION}, line.id,
           (SELECT c.id FROM messages c WHERE c.chat_id = ?1 AND c.copy_of = coalesce((SELECT copy_of FROM messages WHERE id = l.answer_id), l.answer_id) LIMIT 1)
         FROM line JOIN message_files x ON x.message_id = line.id JOIN links l ON l.file_id = x.file_id JOIN files f ON f.id = l.file_id
         WHERE l.creation_id IS NOT NULL AND l.act <> 'undone' ORDER BY depth DESC, x.position",
    ))?;
    let mut out = own.query_map([chat], |r| version(r, r.get(10)?, Some(chat.into()), r.get(11)?))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let known: HashSet<String> = out.iter().map(|v| v.file.clone()).collect();
    let mut others = db.prepare_cached(&format!(
        "SELECT {VERSION}, (SELECT m.chat_id FROM message_files x JOIN messages m ON m.id = x.message_id WHERE x.file_id = f.id ORDER BY m.rowid LIMIT 1)
         FROM links l JOIN files f ON f.id = l.file_id JOIN messages home ON home.id = l.answer_id WHERE home.chat_id = ?1 AND l.act = 'changed' ORDER BY l.created_at",
    ))?;
    let others = others.query_map([chat], |r| version(r, None, r.get(10)?, None))?.collect::<rusqlite::Result<Vec<_>>>()?;
    out.extend(others.into_iter().filter(|v| !known.contains(&v.file)));
    out.sort_by_key(|v| v.at);
    Ok(out)
}

/// The versions that go when this chat does, unless something else needs them.
pub(super) fn of_chat(db: &Connection, chat: &str) -> Result<Vec<String>> {
    let mut q = db.prepare_cached("SELECT l.file_id FROM links l JOIN messages m ON m.id = l.answer_id WHERE m.chat_id = ?1")?;
    let all = q.query_map([chat], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(all)
}

impl Store {
    /// For a question that is not asked yet.
    pub fn link(&self, name: &str, words: &str, link: &Link) -> Result<String> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let id = insert(&tx, name, words, link, Act::Brought)?;
        tx.commit()?;
        Ok(id)
    }

    /// An answer brought a creation into its chat, or changed it. All its changes together are one version.
    /// Returns the file with its words.
    pub fn bring(&self, answer: &str, c: &Copy, act: Act, local: bool) -> Result<String> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let mine = |file: &str| tx.query_row("SELECT EXISTS (SELECT 1 FROM message_files WHERE file_id = ?1 AND message_id = ?2)", [file, answer], |r| r.get::<_, bool>(0));
        // what the chat has already isn't kept twice
        let there: Option<String> = match act {
            Act::Brought => tx
                .query_row(
                    "SELECT f.id FROM links l JOIN files f ON f.id = l.file_id JOIN message_files x ON x.file_id = f.id JOIN messages m ON m.id = x.message_id
                     WHERE l.creation_id = ?1 AND l.act <> 'undone' AND f.text = ?2 AND m.chat_id = (SELECT chat_id FROM messages WHERE id = ?3) LIMIT 1",
                    [&c.id, &c.content, answer],
                    |r| r.get(0),
                )
                .optional()?,
            Act::Changed => match newest(&tx, &c.id)? {
                Some(file) if mine(&file)? => Some(file),
                _ => None,
            },
        };
        let id = match there {
            Some(id) => {
                if act == Act::Changed {
                    if c.content.len() > MAX_BYTES {
                        return Err(Problem::new("file_too_big"));
                    }
                    tx.execute("UPDATE files SET text = ?2, size = ?3 WHERE id = ?1", params![id, c.content, c.content.len() as i64])?;
                    tx.execute("UPDATE links SET created_at = max(created_at + 1, ?2), local = local OR ?3 WHERE file_id = ?1", params![id, now(), local])?;
                }
                id
            }
            None => insert(&tx, &c.name, &c.content, &Link { creation: Some(c.id.clone()), chat: None, kind: c.kind.clone(), language: c.language.clone(), local }, act)?,
        };
        tx.execute(
            "INSERT INTO message_files (message_id, file_id, position) VALUES (?1, ?2, (SELECT count(*) FROM message_files WHERE message_id = ?1)) ON CONFLICT DO NOTHING",
            [answer, &id],
        )?;
        tx.commit()?;
        Ok(id)
    }

    /// Takes back what one answer changed in a creation. False when it was changed again since.
    pub fn take_back_version(&self, file: &str) -> Result<bool> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let creation: String = tx.query_row("SELECT creation_id FROM links WHERE file_id = ?1", [file], |r| r.get(0))?;
        if newest(&tx, &creation)?.as_deref() != Some(file) {
            return Ok(false);
        }
        tx.execute("UPDATE links SET act = 'undone' WHERE file_id = ?1", [file])?;
        tx.commit()?;
        Ok(true)
    }

    pub fn versions(&self, chat: &str) -> Result<Vec<Version>> {
        versions(&self.db(), chat)
    }

    /// The chat something was first made in, while that exists.
    pub fn home_of(&self, creation: &str) -> Result<Option<String>> {
        Ok(self.db().query_row("SELECT chat_id FROM messages WHERE id = ?1", [answer_of(creation)], |r| r.get(0)).optional()?)
    }

    /// Whether a model on this PC wrote in the chat of a creation, or changed it elsewhere.
    pub fn made_locally(&self, creation: &str) -> Result<bool> {
        let sql = "SELECT EXISTS (SELECT 1 FROM messages h JOIN messages m ON m.chat_id = h.chat_id WHERE h.id = ?1 AND m.place = 'local')
            OR EXISTS (SELECT 1 FROM links WHERE creation_id = ?2 AND act = 'changed' AND local)";
        Ok(self.db().query_row(sql, [answer_of(creation), creation], |r| r.get(0))?)
    }

    /// Whether there may be something in the project that this chat can't read in its own words.
    pub fn others_made(&self, project: &str, chat: &str) -> Result<bool> {
        let sql = "SELECT EXISTS (SELECT 1 FROM messages m JOIN chats c ON c.id = m.chat_id WHERE c.project_id = ?1 AND c.id <> ?2 AND m.role = 'assistant'
              AND (instr(m.body, '```') OR instr(m.body, '~~~')))
            OR EXISTS (SELECT 1 FROM links l JOIN messages m ON m.id = l.answer_id WHERE m.chat_id = ?2 AND l.act = 'changed')
            OR EXISTS (SELECT 1 FROM links l JOIN message_files x ON x.file_id = l.file_id JOIN messages m ON m.id = x.message_id JOIN chats c ON c.id = m.chat_id
              WHERE l.act = 'changed' AND c.project_id = ?1 AND c.id <> ?2)";
        Ok(self.db().query_row(sql, [project, chat], |r| r.get(0))?)
    }

    /// The creations of this chat that say something else since a model changed them in another one, as they were
    /// after that, and whether a model on this PC did it. What an answer here read since is not among them.
    pub fn changed_elsewhere(&self, chat: &str) -> Result<Vec<(Version, bool)>> {
        let db = self.db();
        let all = versions(&db, chat)?;
        let mut out: Vec<(Version, bool)> = vec![];
        for v in all.iter().filter(|v| v.message.is_none()) {
            if all.iter().any(|o| o.creation == v.creation && o.at > v.at) || all.iter().any(|o| o.message.is_some() && o.creation == v.creation && o.content == v.content) {
                continue;
            }
            let local = db.query_row("SELECT local FROM links WHERE file_id = ?1", [&v.file], |r| r.get(0))?;
            out.push((v.clone(), local));
        }
        Ok(out)
    }
}

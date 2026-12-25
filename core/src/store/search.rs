use super::Store;
use crate::problem::Result;
use rusqlite::{params, Connection};
use serde::Serialize;

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub chat_id: String,
    pub title: String,
    /// The words around the match. Empty when the title itself matched.
    pub excerpt: String,
    pub updated_at: i64,
}

pub(super) fn index_title(db: &Connection, chat_id: &str, title: &str) -> Result<()> {
    db.execute("DELETE FROM words WHERE chat_id = ?1 AND message_id = ''", [chat_id])?;
    db.execute("INSERT INTO words (body, chat_id, message_id) VALUES (?1, ?2, '')", params![title, chat_id])?;
    Ok(())
}

pub(super) fn index_message(db: &Connection, id: &str) -> Result<()> {
    db.execute("DELETE FROM words WHERE message_id = ?1", [id])?;
    db.execute("INSERT INTO words (body, chat_id, message_id) SELECT body, chat_id, id FROM messages WHERE id = ?1 AND body <> ''", [id])?;
    Ok(())
}

/// Every word must appear; the last one may be unfinished, so results follow the typing.
fn query(text: &str) -> Option<String> {
    let words: Vec<String> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| format!("\"{w}\"")).collect();
    (!words.is_empty()).then(|| format!("{}*", words.join(" ")))
}

impl Store {
    pub fn search(&self, text: &str) -> Result<Vec<Found>> {
        let Some(q) = query(text) else { return Ok(vec![]) };
        let db = self.db();
        let mut stmt = db.prepare(
            "SELECT w.chat_id, c.title, CASE w.message_id WHEN '' THEN '' ELSE snippet(words, 0, '', '', '…', 16) END, c.updated_at
             FROM words w JOIN chats c ON c.id = w.chat_id
             WHERE words MATCH ?1
             ORDER BY w.message_id = '' DESC, c.updated_at DESC, rank",
        )?;
        let rows = stmt.query_map([q], |r| Ok(Found { chat_id: r.get(0)?, title: r.get(1)?, excerpt: r.get(2)?, updated_at: r.get(3)? }))?;
        // one line per chat: its best match
        let mut out: Vec<Found> = vec![];
        for row in rows {
            let row = row?;
            if !out.iter().any(|f| f.chat_id == row.chat_id) {
                out.push(row);
                if out.len() == 40 { break; }
            }
        }
        Ok(out)
    }
}

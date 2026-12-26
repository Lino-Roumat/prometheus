//! What a model made, as far as it is saved apart from the answer it is in. The screen finds the things
//! themselves in the answers, see src/panel/find.ts.

use super::links::{self, Version};
use super::Store;
use crate::problem::{Problem, Result};
use rusqlite::{params, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The most one creation may keep, in letters.
const MOST: i64 = 2_500_000;
/// About how many letters of answers go to the screen at once. More chats come when it asks again.
const AT_ONCE: usize = 1_000_000;

/// How the person wants it listed. Only what is given is changed.
#[derive(Serialize, Deserialize, Default, Debug, Clone, PartialEq)]
#[serde(default)]
pub struct CreationMark {
    pub pinned: Option<bool>,
    /// Put away. Older versions called it hidden, and so does the saved data.
    pub hidden: Option<bool>,
    pub deleted: Option<bool>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Marked {
    pub id: String,
    pub pinned: bool,
    pub hidden: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
}

/// All that is saved about one, for the export.
#[derive(Serialize, Debug)]
pub struct Saved {
    #[serde(flatten)]
    mark: Marked,
    kept: BTreeMap<String, String>,
}

/// An answer that may hold something a model made, with just enough to find it.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Maker {
    pub id: String,
    pub body: String,
    pub created_at: i64,
    pub steps: Vec<StepAt>,
    /// It was written before its chat was branched off, and is only here because a change after it needs it.
    pub copied: bool,
    /// The model wrote it to its end.
    pub ended: bool,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StepAt {
    round: i64,
    body_at: i64,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ChatMakers {
    pub chat_id: String,
    pub answers: Vec<Maker>,
    /// What it holds of creations besides the words of its answers.
    pub versions: Vec<Version>,
}

#[derive(Serialize, Debug, Default)]
pub struct Makers {
    pub chats: Vec<ChatMakers>,
    pub marked: Vec<Marked>,
    /// Where to go on, when there is more.
    pub next: Option<usize>,
}

/// How a change to something from before begins, see src/panel/edits.ts.
const CHANGES: &str = "<<<<";

/// Makes sure there is a row for a creation. The first part of its id is the answer it is in.
fn known(tx: &Transaction, id: &str) -> Result<()> {
    // one that outlived the chat it was made in belongs to a chat that has it
    let sql = "SELECT chat_id FROM messages WHERE id = ?1
        UNION ALL SELECT m.chat_id FROM links l JOIN message_files x ON x.file_id = l.file_id JOIN messages m ON m.id = x.message_id WHERE l.creation_id = ?2 LIMIT 1";
    let chat: Option<String> = tx.query_row(sql, [links::answer_of(id), id], |r| r.get(0)).optional()?;
    let chat = chat.ok_or_else(|| Problem::new("not_found"))?;
    tx.execute("INSERT INTO creations (id, chat_id) VALUES (?1, ?2) ON CONFLICT DO NOTHING", params![id, chat])?;
    Ok(())
}

/// Where this is kept. A file of a project that runs is no part of any answer, so it has a place of its own.
fn place(id: &str) -> (&'static str, &'static str, &str) {
    id.strip_prefix("file/").map_or(("kept", "creation_id", id), |file| ("file_kept", "file_id", file))
}

impl Store {
    /// What the person did in it last time. `id` is a creation, or "file/" and a file.
    pub fn kept(&self, id: &str) -> Result<BTreeMap<String, String>> {
        let (table, by, id) = place(id);
        let db = self.db();
        let mut q = db.prepare_cached(&format!("SELECT name, value FROM {table} WHERE {by} = ?1"))?;
        let all = q.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(all)
    }

    /// Changes only the names that are given. None takes a name away.
    pub fn keep(&self, id: &str, changes: &BTreeMap<String, Option<String>>) -> Result<()> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let (table, by, own) = place(id);
        if own == id {
            known(&tx, id)?;
        } else {
            tx.query_row("SELECT 1 FROM files WHERE id = ?1", [own], |_| Ok(()))?;
        }
        for (name, value) in changes {
            match value {
                Some(v) => tx.execute(&format!("INSERT INTO {table} ({by}, name, value) VALUES (?1, ?2, ?3) ON CONFLICT DO UPDATE SET value = excluded.value"), params![own, name, v])?,
                None => tx.execute(&format!("DELETE FROM {table} WHERE {by} = ?1 AND name = ?2"), params![own, name])?,
            };
        }
        let size: i64 = tx.query_row(&format!("SELECT coalesce(sum(length(name) + length(value)), 0) FROM {table} WHERE {by} = ?1"), [own], |r| r.get(0))?;
        if size > MOST {
            return Err(Problem::new("creation_full"));
        }
        tx.commit()?;
        Ok(())
    }

    pub fn forget_kept(&self, id: &str) -> Result<()> {
        let (table, by, id) = place(id);
        self.db().execute(&format!("DELETE FROM {table} WHERE {by} = ?1"), [id])?;
        Ok(())
    }

    pub fn mark_creation(&self, id: &str, m: &CreationMark) -> Result<()> {
        let mut db = self.db();
        let tx = db.transaction()?;
        known(&tx, id)?;
        tx.execute("UPDATE creations SET pinned = coalesce(?2, pinned), hidden = coalesce(?3, hidden), deleted = coalesce(?4, deleted) WHERE id = ?1", params![id, m.pinned, m.hidden, m.deleted])?;
        if m.deleted == Some(true) {
            tx.execute("DELETE FROM kept WHERE creation_id = ?1", [id])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn creations(&self) -> Result<Vec<Saved>> {
        self.listed("SELECT id, pinned, hidden, deleted FROM creations ORDER BY id")?.into_iter().map(|mark| Ok(Saved { kept: self.kept(&mark.id)?, mark })).collect()
    }

    fn listed(&self, which: &str) -> Result<Vec<Marked>> {
        let db = self.db();
        let mut q = db.prepare(which)?;
        let all = q.query_map([], |r| Ok(Marked { id: r.get(0)?, pinned: r.get(1)?, hidden: r.get(2)?, deleted: r.get(3)? }))?.collect::<rusqlite::Result<_>>()?;
        Ok(all)
    }

    /// The finished answers with a block of code in them, from the version of each chat that is on screen.
    /// A branch only counts for what was written in it, or everything before it would be there twice. When that is
    /// a change to something from before, what was copied comes along.
    /// `from` is how many chats to pass over, the one used last being the first. `project` for only its chats.
    pub fn makers(&self, from: usize, project: Option<&str>) -> Result<Makers> {
        let db = self.db();
        let ids: Vec<String> = db.prepare("SELECT id FROM chats WHERE ?1 IS NULL OR project_id = ?1 ORDER BY updated_at DESC, id")?.query_map([project], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        let mut line = db.prepare(
            "WITH RECURSIVE line (id, parent, depth) AS (
               SELECT m.id, m.parent_id, 0 FROM chats c JOIN messages m ON m.id = c.head WHERE c.id = ?1
               UNION ALL SELECT m.id, m.parent_id, depth + 1 FROM line JOIN messages m ON m.id = line.parent)
             SELECT m.id, m.body, m.created_at, m.copy_of IS NOT NULL, m.state = 'done' AND m.problem IS NULL FROM line JOIN messages m ON m.id = line.id
             WHERE m.role = 'assistant' AND m.state NOT IN ('waiting', 'running') AND (instr(m.body, '```') OR instr(m.body, '~~~')
               OR EXISTS (SELECT 1 FROM message_files x JOIN links l ON l.file_id = x.file_id WHERE x.message_id = m.id AND l.creation_id IS NOT NULL)) ORDER BY depth DESC",
        )?;
        let mut steps = db.prepare("SELECT round, body_at FROM steps WHERE message_id = ?1 ORDER BY position")?;
        let mut out = Makers::default();
        let mut size = 0;
        for (n, chat) in ids.iter().enumerate().skip(from) {
            if size > AT_ONCE {
                out.next = Some(n);
                break;
            }
            let mut answers = line.query_map([chat], |r| Ok(Maker { id: r.get(0)?, body: r.get(1)?, created_at: r.get(2)?, copied: r.get(3)?, ended: r.get(4)?, steps: vec![] }))?.collect::<rusqlite::Result<Vec<_>>>()?;
            if !answers.iter().any(|a| !a.copied && a.body.contains(CHANGES)) {
                answers.retain(|a| !a.copied);
            }
            for a in &mut answers {
                size += a.body.len();
                a.steps = steps.query_map([&a.id], |r| Ok(StepAt { round: r.get(0)?, body_at: r.get(1)? }))?.collect::<rusqlite::Result<_>>()?;
            }
            if !answers.is_empty() {
                let versions = links::versions(&db, chat)?;
                size += versions.iter().map(|v| v.content.len()).sum::<usize>();
                out.chats.push(ChatMakers { chat_id: chat.clone(), answers, versions });
            }
        }
        drop((line, steps));
        drop(db);
        if from == 0 {
            out.marked = self.listed("SELECT id, pinned, hidden, deleted FROM creations WHERE pinned OR hidden OR deleted")?;
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_answers_come_in_parts() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(&folder.path().join("a.db")).unwrap();
        for n in 1..=3 {
            let body = format!("```js\n{}\n```", "x".repeat(AT_ONCE * 2 / 3));
            store.db().execute_batch(&format!("INSERT INTO chats (id, title, effort, created_at, updated_at, head) VALUES ('c{n}', '', 'off', 1, {n}, 'm{n}');
                INSERT INTO messages (id, chat_id, role, body, state, created_at) VALUES ('m{n}', 'c{n}', 'assistant', '{body}', 'done', 1);")).unwrap();
        }
        let ids = |m: &Makers| m.chats.iter().map(|c| c.chat_id.clone()).collect::<Vec<_>>();
        let first = store.makers(0, None).unwrap();
        assert_eq!((ids(&first), first.next), (vec!["c3".to_string(), "c2".into()], Some(2)));
        let last = store.makers(2, None).unwrap();
        assert_eq!((ids(&last), last.next), (vec!["c1".to_string()], None));
    }
}

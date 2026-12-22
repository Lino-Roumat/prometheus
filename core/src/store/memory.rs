use super::{new_id, now, Store};
use crate::problem::{Problem, Result};
use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// About the person.
    You,
    /// How the person likes answers.
    Answers,
    /// About one project, and used only there.
    Project,
}

impl Kind {
    fn text(self) -> &'static str {
        match self {
            Kind::You => "you",
            Kind::Answers => "answers",
            Kind::Project => "project",
        }
    }
}

impl ToSql for Kind {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(self.text().into())
    }
}

impl FromSql for Kind {
    fn column_result(v: ValueRef<'_>) -> FromSqlResult<Kind> {
        match v.as_str()? {
            "you" => Ok(Kind::You),
            "answers" => Ok(Kind::Answers),
            "project" => Ok(Kind::Project),
            _ => Err(FromSqlError::InvalidType),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Memory {
    pub id: String,
    pub kind: Kind,
    pub project_id: Option<String>,
    pub text: String,
    /// The chat it was learned in, while that chat exists.
    pub chat_id: Option<String>,
    pub by_person: bool,
    pub learned_at: i64,
}

/// What the person writes on the Memory page.
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Fact {
    pub kind: Kind,
    pub project_id: Option<String>,
    pub text: String,
}

/// What a model wants to do after reading a question. A fact is only changed if it is still as the model saw it.
#[derive(Debug, PartialEq)]
pub enum Lesson {
    Save { kind: Kind, text: String },
    Change { old: Memory, text: String },
    Forget { old: Memory },
}

/// What was remembered after an answer, as shown under it.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MemoryStep {
    /// "saved", or "forgot" when it only removed something.
    pub act: &'static str,
    pub can_undo: bool,
    pub undone: bool,
    /// What it is about, as it is now.
    pub facts: Vec<String>,
}

const COLUMNS: &str = "id, kind, project_id, text, chat_id, by_person, learned_at";

fn read(r: &Row) -> rusqlite::Result<Memory> {
    Ok(Memory { id: r.get(0)?, kind: r.get(1)?, project_id: r.get(2)?, text: r.get(3)?, chat_id: r.get(4)?, by_person: r.get(5)?, learned_at: r.get(6)? })
}

fn find(db: &Connection, id: &str) -> Result<Option<Memory>> {
    Ok(db.prepare_cached(&format!("SELECT {COLUMNS} FROM memories WHERE id = ?1"))?.query_row([id], read).optional()?)
}

/// Puts a fact in, or back. Its chat may be gone since; a fact whose project is gone has no place any more.
fn insert(db: &Connection, m: &Memory) -> Result<()> {
    db.execute(
        "INSERT OR IGNORE INTO memories (id, kind, project_id, text, chat_id, by_person, learned_at)
         SELECT ?1, ?2, ?3, ?4, (SELECT id FROM chats WHERE id = ?5), ?6, ?7 WHERE ?3 IS NULL OR EXISTS (SELECT 1 FROM projects WHERE id = ?3)",
        params![m.id, m.kind, m.project_id, m.text, m.chat_id, m.by_person, m.learned_at],
    )?;
    Ok(())
}

/// Something newer happened to this fact, so older steps can't be undone and let go of its old words.
fn settle(db: &Connection, id: &str) -> Result<()> {
    db.execute("UPDATE memory_steps SET state = 'settled', before = NULL WHERE memory_id = ?1 AND state = 'open'", [id])?;
    Ok(())
}

pub(super) fn step_of(db: &Connection, message_id: &str) -> Result<Option<MemoryStep>> {
    let mut q = db.prepare_cached("SELECT s.act, s.state, s.before, m.text FROM memory_steps s LEFT JOIN memories m ON m.id = s.memory_id WHERE s.message_id = ?1 ORDER BY s.id")?;
    let rows: Vec<(String, String, Option<String>, Option<String>)> =
        q.query_map([message_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
    if rows.is_empty() {
        return Ok(None);
    }
    let can_undo = rows.iter().any(|r| r.1 == "open");
    let undone = !can_undo && rows.iter().any(|r| r.1 == "undone");
    let forgotten = |before: &str| serde_json::from_str::<Memory>(before).ok().map(|m| m.text);
    let facts = rows.iter().filter(|r| r.1 != "undone").filter_map(|(act, _, before, now)| if act == "forgot" { before.as_deref().and_then(forgotten) } else { now.clone() });
    Ok(Some(MemoryStep { act: if rows.iter().all(|r| r.0 == "forgot") { "forgot" } else { "saved" }, can_undo, undone, facts: facts.collect() }))
}

/// One line, however it was typed.
fn tidy(text: &str) -> Result<String> {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.is_empty() || line.chars().count() > 1000 { Err(Problem::new("bad_request")) } else { Ok(line) }
}

impl Store {
    /// "Remember things" is on unless it was turned off.
    pub fn memory_on(&self) -> Result<bool> {
        Ok(self.setting("memory")? != Some(json!(false)))
    }

    /// Cloud models get nothing until the person turns this on.
    pub fn memory_in_cloud(&self) -> Result<bool> {
        Ok(self.setting("memoryCloud")? == Some(json!(true)))
    }

    /// Everything, newest first.
    pub fn memories(&self) -> Result<Vec<Memory>> {
        let db = self.db();
        let mut q = db.prepare(&format!("SELECT {COLUMNS} FROM memories ORDER BY learned_at DESC, rowid DESC"))?;
        let rows = q.query_map([], read)?.collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// What counts in a chat of this project, or in a chat without one. Newest first.
    pub fn facts_for(&self, project_id: Option<&str>) -> Result<Vec<Memory>> {
        let db = self.db();
        let mut q = db.prepare(&format!("SELECT {COLUMNS} FROM memories WHERE project_id IS NULL OR project_id = ?1 ORDER BY learned_at DESC, rowid DESC"))?;
        let rows = q.query_map([project_id], read)?.collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// Adds a fact written by the person, or changes one they corrected.
    pub fn write_fact(&self, id: Option<&str>, f: &Fact) -> Result<Memory> {
        let text = tidy(&f.text)?;
        let project_id = f.project_id.clone().filter(|_| f.kind == Kind::Project);
        let mut db = self.db();
        let tx = db.transaction()?;
        let id = match id {
            Some(id) => {
                settle(&tx, id)?;
                tx.execute("UPDATE memories SET kind = ?2, project_id = ?3, text = ?4 WHERE id = ?1", params![id, f.kind, project_id, text])?;
                id.to_string()
            }
            None => {
                let m = Memory { id: new_id(), kind: f.kind, project_id, text, chat_id: None, by_person: true, learned_at: now() };
                insert(&tx, &m)?;
                m.id
            }
        };
        let m = find(&tx, &id)?.ok_or_else(|| Problem::new("not_found"))?;
        tx.commit()?;
        Ok(m)
    }

    /// Deletes one fact, or all of them. Returns what is gone, so it can be put back.
    pub fn delete_facts(&self, id: Option<&str>) -> Result<Vec<Memory>> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let gone: Vec<Memory> = tx
            .prepare(&format!("SELECT {COLUMNS} FROM memories WHERE ?1 IS NULL OR id = ?1 ORDER BY rowid"))?
            .query_map([id], read)?
            .collect::<rusqlite::Result<_>>()?;
        // also the words of facts that were removed in a chat, when everything has to go
        tx.execute("UPDATE memory_steps SET state = 'settled', before = NULL WHERE state = 'open' AND (?1 IS NULL OR memory_id = ?1)", [id])?;
        tx.execute("DELETE FROM memories WHERE ?1 IS NULL OR id = ?1", [id])?;
        tx.commit()?;
        Ok(gone)
    }

    pub fn put_back(&self, facts: &[Memory]) -> Result<()> {
        let mut db = self.db();
        let tx = db.transaction()?;
        for m in facts {
            insert(&tx, m)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// The questions up to this answer that were not looked at yet, oldest first, as (id, words).
    pub fn unlearned(&self, answer_id: &str) -> Result<Vec<(String, String)>> {
        let db = self.db();
        let mut q = db.prepare(
            "WITH RECURSIVE up (id, parent_id, depth) AS (
               SELECT id, parent_id, 0 FROM messages WHERE id = ?1
               UNION ALL SELECT m.id, m.parent_id, depth + 1 FROM messages m JOIN up ON m.id = up.parent_id)
             SELECT m.id, m.body FROM up JOIN messages m ON m.id = up.id WHERE m.role = 'user' AND m.learned = 0 ORDER BY depth DESC",
        )?;
        let rows = q.query_map([answer_id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// Nothing asked so far will be learned from. Used when the person turns memory on or off.
    pub fn start_learning_from_now(&self) -> Result<()> {
        self.db().execute("UPDATE messages SET learned = 1 WHERE learned = 0", [])?;
        Ok(())
    }

    /// Keeps what was learned after an answer. Returns whether anything changed.
    pub fn learn(&self, answer_id: &str, questions: &[String], lessons: &[Lesson]) -> Result<bool> {
        if !self.memory_on()? {
            return Ok(false);
        }
        let mut db = self.db();
        let tx = db.transaction()?;
        for q in questions {
            tx.execute("UPDATE messages SET learned = 1 WHERE id = ?1", [q])?;
        }
        let (chat, project): (String, Option<String>) =
            tx.query_row("SELECT c.id, c.project_id FROM messages m JOIN chats c ON c.id = m.chat_id WHERE m.id = ?1", [answer_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let mut any = false;
        for l in lessons {
            let (act, memory_id, project_id, before) = match l {
                Lesson::Save { kind, text } => {
                    let project_id = project.clone().filter(|_| *kind == Kind::Project);
                    if *kind == Kind::Project && project_id.is_none() {
                        continue;
                    }
                    let m = Memory { id: new_id(), kind: *kind, project_id, text: tidy(text)?, chat_id: Some(chat.clone()), by_person: false, learned_at: now() };
                    insert(&tx, &m)?;
                    ("saved", m.id, m.project_id, None)
                }
                Lesson::Change { old, .. } | Lesson::Forget { old } => {
                    // the person may have changed it while the model was reading
                    let Some(is) = find(&tx, &old.id)?.filter(|m| m.text == old.text) else { continue };
                    settle(&tx, &is.id)?;
                    let act = if let Lesson::Change { text, .. } = l {
                        tx.execute(
                            "UPDATE memories SET text = ?2, chat_id = ?3, by_person = 0, learned_at = ?4 WHERE id = ?1",
                            params![is.id, tidy(text)?, chat, now()],
                        )?;
                        "changed"
                    } else {
                        tx.execute("DELETE FROM memories WHERE id = ?1", [&is.id])?;
                        "forgot"
                    };
                    let before = serde_json::to_string(&is)?;
                    (act, is.id, is.project_id, Some(before))
                }
            };
            tx.execute(
                "INSERT INTO memory_steps (message_id, act, memory_id, project_id, before) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![answer_id, act, memory_id, project_id, before],
            )?;
            any = true;
        }
        tx.commit()?;
        Ok(any)
    }

    /// Takes back everything that was learned after one answer.
    pub fn unlearn(&self, answer_id: &str) -> Result<()> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let steps: Vec<(i64, String, Option<String>)> = tx
            .prepare("SELECT id, memory_id, before FROM memory_steps WHERE message_id = ?1 AND state = 'open' ORDER BY id DESC")?
            .query_map([answer_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (step, memory_id, before) in steps {
            tx.execute("DELETE FROM memories WHERE id = ?1", [&memory_id])?;
            if let Some(b) = before {
                insert(&tx, &serde_json::from_str(&b)?)?;
            }
            tx.execute("UPDATE memory_steps SET state = 'undone', before = NULL WHERE id = ?1", [step])?;
        }
        tx.commit()?;
        Ok(())
    }
}

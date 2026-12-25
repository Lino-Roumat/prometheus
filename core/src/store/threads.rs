//! What the chats of a project are to each other: its main chat, the jobs that chats gave to threads, and
//! chats that were branched off from others.

use super::{chats, messages, new_id, now, search, Chat, Message, State, Store};
use crate::problem::{Problem, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

/// Who wrote a question, when it was not the person: a chat for one of its threads, or Prometheus when it brings
/// results to the chat that gave the jobs, or a model that began a chat because the person asked for it, or when the
/// person answered questions that outlived their answer.
pub const JOB: &str = "job";
pub const RESULTS: &str = "results";
pub const ASKED: &str = "asked";
pub const ANSWERS: &str = "answers";

/// A thread that comes back with a question to the chat that gave it a job. What it found stays in the thread.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Brought {
    pub thread: String,
    pub name: String,
    /// Its result. None when it did not finish.
    pub answer: Option<String>,
}

/// The results in `brings` went to this chat. Those that did not finish may still come.
pub(super) fn set_brought(db: &Connection, giver: &str, brings: &[Brought]) -> Result<()> {
    for b in brings.iter().filter(|b| b.answer.is_some()) {
        db.execute("UPDATE jobs SET brought = 1 WHERE main_id = ?1 AND thread_id = ?2", params![giver, b.thread])?;
    }
    Ok(())
}

impl Store {
    pub fn main_chat(&self, project: &str) -> Result<Option<String>> {
        Ok(self.db().query_row("SELECT id FROM chats WHERE project_id = ?1 AND main = 1", [project], |r| r.get(0)).optional()?)
    }

    /// The main chat becomes a thread like the others, so that the next question begins a new one.
    /// `title` tells it from that.
    pub fn end_main(&self, project: &str, title: &str) -> Result<()> {
        let Some(id) = self.main_chat(project)? else { return Ok(()) };
        let mut db = self.db();
        let tx = db.transaction()?;
        tx.execute("UPDATE chats SET main = 0, title = ?2 WHERE id = ?1", params![id, title])?;
        search::index_title(&tx, &id, title)?;
        Ok(tx.commit()?)
    }

    /// The other chats of a project, the first one made first. Its main chat is not one of them, and neither are
    /// those that were put away, or that a local model wrote in when it is for a model online.
    pub fn threads(&self, project: &str, but: &str, online: bool) -> Result<Vec<Chat>> {
        let db = self.db();
        let mut q = db.prepare(&format!("SELECT {} FROM chats WHERE project_id = ?1 AND main = 0 AND archived = 0 AND id <> ?2
             AND NOT (?3 AND EXISTS (SELECT 1 FROM messages WHERE chat_id = chats.id AND place = 'local')) ORDER BY created_at, id", chats::COLUMNS))?;
        let all = q.query_map(params![project, but, online], chats::read)?.collect::<rusqlite::Result<_>>()?;
        Ok(all)
    }

    pub fn add_job(&self, giver: &str, thread: &str) -> Result<()> {
        self.db().execute("INSERT INTO jobs (id, main_id, thread_id, created_at) VALUES (?1, ?2, ?3, ?4)", params![new_id(), giver, thread, now()])?;
        Ok(())
    }

    /// The threads that got a job from this chat, in the order of their last one. With `open` only those whose
    /// results it still waits for.
    pub fn given(&self, giver: &str, open: bool) -> Result<Vec<Chat>> {
        let db = self.db();
        let mut q = db.prepare(&format!(
            "SELECT {} FROM chats WHERE id IN (SELECT thread_id FROM jobs WHERE main_id = ?1 AND NOT (?2 AND brought)) ORDER BY (SELECT max(rowid) FROM jobs WHERE thread_id = chats.id)",
            chats::COLUMNS
        ))?;
        let all = q.query_map(params![giver, open], chats::read)?.collect::<rusqlite::Result<_>>()?;
        Ok(all)
    }

    /// The chats that wait for this thread.
    pub fn givers(&self, thread: &str) -> Result<Vec<String>> {
        let db = self.db();
        let mut q = db.prepare_cached("SELECT DISTINCT main_id FROM jobs WHERE thread_id = ?1 AND brought = 0")?;
        let all = q.query_map([thread], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(all)
    }

    /// Every thread below this chat with a job that is not done with.
    pub fn below(&self, giver: &str) -> Result<Vec<String>> {
        let db = self.db();
        let mut q = db.prepare_cached(
            "WITH RECURSIVE below (thread) AS (
               SELECT thread_id FROM jobs WHERE main_id = ?1 AND brought = 0
               UNION SELECT j.thread_id FROM jobs j JOIN below ON j.main_id = below.thread WHERE j.brought = 0)
             SELECT thread FROM below",
        )?;
        let all = q.query_map([giver], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(all)
    }

    /// How many chats are above this one, each of which gave a job to the next.
    pub fn depth(&self, thread: &str) -> Result<usize> {
        let sql = "WITH RECURSIVE up (id, n) AS (
                     SELECT ?1, 0
                     UNION SELECT (SELECT main_id FROM jobs WHERE thread_id = up.id ORDER BY rowid LIMIT 1), n + 1 FROM up WHERE up.id IS NOT NULL AND n < 20)
                   SELECT max(n) - 1 FROM up";
        Ok(self.db().query_row(sql, [thread], |r| r.get(0))?)
    }

    /// Nobody waits for this thread any more, and what it gave out goes to the chat it had its own job from.
    pub fn forget_jobs(&self, thread: &str) -> Result<()> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let parent: Option<String> = tx.query_row("SELECT main_id FROM jobs WHERE thread_id = ?1 ORDER BY rowid LIMIT 1", [thread], |r| r.get(0)).optional()?;
        if let Some(parent) = parent {
            tx.execute("UPDATE jobs SET main_id = ?2 WHERE main_id = ?1", [thread, &parent])?;
        }
        tx.execute("DELETE FROM jobs WHERE thread_id = ?1", [thread])?;
        Ok(tx.commit()?)
    }

    /// The last message of the version of a chat on screen.
    pub fn last_message(&self, chat: &str) -> Result<Option<Message>> {
        let db = self.db();
        let head: Option<String> = db.query_row("SELECT head FROM chats WHERE id = ?1", [chat], |r| r.get(0))?;
        head.map(|id| messages::load(&db, &id)).transpose()
    }

    /// The place among all jobs when this answer is work that a chat gave: a higher number was given later. What
    /// the thread writes once its own threads are back still belongs to its job. None when the person asked.
    pub fn job_number(&self, answer: &str) -> Result<Option<i64>> {
        let sql = "WITH RECURSIVE up (id, by) AS (
                     SELECT q.id, q.written_by FROM messages a JOIN messages q ON q.id = a.parent_id WHERE a.id = ?1
                     UNION ALL SELECT q.id, q.written_by FROM up JOIN messages here ON here.id = up.id JOIN messages a ON a.id = here.parent_id
                       JOIN messages q ON q.id = a.parent_id WHERE up.by = ?3)
                   SELECT m.rowid FROM up JOIN messages m ON m.id = up.id WHERE up.by = ?2";
        Ok(self.db().query_row(sql, [answer, JOB, RESULTS], |r| r.get(0)).optional()?)
    }

    /// A new chat with everything up to this answer. The chat it comes from stays as it is.
    pub fn branch(&self, answer: &str) -> Result<String> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let last = messages::load(&tx, answer)?;
        if last.role != "assistant" || matches!(last.state, State::Waiting | State::Running) {
            return Err(Problem::new("bad_request"));
        }
        let chat = new_id();
        tx.execute(
            "INSERT INTO chats (id, title, model, effort, created_at, updated_at, project_id, web, branch_of)
             SELECT ?1, title, model, effort, ?3, ?3, project_id, web, id FROM chats WHERE id = ?2",
            params![chat, last.chat_id, now()],
        )?;
        let title: String = tx.query_row("SELECT title FROM chats WHERE id = ?1", [&chat], |r| r.get(0))?;
        search::index_title(&tx, &chat, &title)?;
        let path: Vec<String> = tx
            .prepare(
                "WITH RECURSIVE up (id, parent_id, depth) AS (
                   SELECT id, parent_id, 0 FROM messages WHERE id = ?1
                   UNION ALL SELECT m.id, m.parent_id, depth + 1 FROM messages m JOIN up ON m.id = up.parent_id)
                 SELECT id FROM up ORDER BY depth DESC",
            )?
            .query_map([answer], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut parent: Option<String> = None;
        for old in path {
            let id = new_id();
            // what was remembered and what was changed in the project belong to the answer that did it
            tx.execute(
                "INSERT INTO messages (id, chat_id, parent_id, role, body, thinking, state, problem, model, model_name, place, thinking_ms, total_ms, left_out,
                   created_at, files_left, learned, facts_left, usage, copy_of, written_by, brings, said)
                 SELECT ?1, ?2, ?3, role, body, thinking, state, problem, model, model_name, place, thinking_ms, total_ms, left_out,
                   created_at, files_left, 1, facts_left, usage, coalesce(copy_of, id), written_by, brings, said FROM messages WHERE id = ?4",
                params![id, chat, parent, old],
            )?;
            tx.execute("INSERT INTO message_files (message_id, file_id, position) SELECT ?1, file_id, position FROM message_files WHERE message_id = ?2", params![id, old])?;
            tx.execute(
                "INSERT INTO steps (id, message_id, position, round, tool, inputs, state, shown, result, body_at, thinking_at, total_ms)
                 SELECT lower(hex(randomblob(16))), ?1, position, round, tool, inputs, state, shown, result, body_at, thinking_at, total_ms FROM steps WHERE message_id = ?2",
                params![id, old],
            )?;
            search::index_message(&tx, &id)?;
            parent = Some(id);
        }
        tx.execute("UPDATE chats SET head = ?2 WHERE id = ?1", params![chat, parent])?;
        tx.commit()?;
        Ok(chat)
    }

    /// A branch goes by the name of its chat until something is asked in it.
    pub fn name_branch(&self, chat: &str, title: &str) -> Result<()> {
        let fresh: bool = self.db().query_row(
            "SELECT named = 0 AND EXISTS (SELECT 1 FROM messages WHERE id = chats.head AND copy_of IS NOT NULL) FROM chats WHERE id = ?1",
            [chat],
            |r| r.get(0),
        )?;
        if fresh {
            self.suggest_title(chat, title)?;
        }
        Ok(())
    }
}

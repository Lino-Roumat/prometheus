use super::{changes, files, memory, new_id, now, search, steps, threads, Brought, FileInfo, MemoryStep, NewChat, Step, Store};
use crate::models::{Model, Place};
use crate::problem::{Problem, Result};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Done,
    Waiting,
    Running,
    Stopped,
    Interrupted,
    Failed,
}

impl State {
    fn text(self) -> &'static str {
        match self {
            State::Done => "done",
            State::Waiting => "waiting",
            State::Running => "running",
            State::Stopped => "stopped",
            State::Interrupted => "interrupted",
            State::Failed => "failed",
        }
    }
    pub(super) fn parse(s: &str) -> State {
        match s {
            "done" => State::Done,
            "waiting" => State::Waiting,
            "running" => State::Running,
            "stopped" => State::Stopped,
            "interrupted" => State::Interrupted,
            _ => State::Failed,
        }
    }
}

/// What the model could not read of the files.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct FilesLeft {
    /// Files of the project of which only some parts were read, or none.
    pub partial: i64,
    /// The same for files added to the questions.
    #[serde(default)]
    pub attached: i64,
    /// Pictures it cannot see, or that did not fit.
    pub pictures: i64,
}

/// What an answer took, all its rounds together. Tokens are the small pieces models read and write.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub input: u64,
    pub output: u64,
    /// How full the model's memory was in the last round.
    pub context: u64,
    pub limit: Option<u64>,
    /// Tokens per second while it wrote. Loading, reading, tools and waiting for the person don't count.
    pub speed: Option<f64>,
    /// The model app did not say how much it read, so Prometheus estimated it. The same for what it wrote.
    pub input_guessed: bool,
    pub output_guessed: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub chat_id: String,
    pub parent_id: Option<String>,
    pub role: String,
    pub body: String,
    pub thinking: String,
    pub state: State,
    pub problem: Option<Problem>,
    pub model: Option<String>,
    pub model_name: Option<String>,
    pub place: Option<Place>,
    pub thinking_ms: Option<i64>,
    pub total_ms: Option<i64>,
    /// None for a question, an answer that was not finished, and answers from before this was kept.
    pub usage: Option<Usage>,
    pub left_out: i64,
    pub files_left: Option<FilesLeft>,
    /// How many remembered facts did not fit.
    pub facts_left: i64,
    /// What was remembered after this answer.
    pub memory: Option<MemoryStep>,
    /// The tools that were used, first to last.
    pub steps: Vec<Step>,
    /// What was changed in the project's folder, and whether that was undone.
    pub changes: Option<Value>,
    pub created_at: i64,
    pub files: Vec<FileInfo>,
    /// Every version of this message, oldest first, its own id included.
    pub versions: Vec<String>,
    /// It came along when this chat was branched off.
    pub copied: bool,
    /// Who wrote a question when it was not the person, such as `JOB`. See threads.rs.
    pub written_by: Option<String>,
    /// The threads whose results come with this question.
    pub brings: Vec<Brought>,
    /// What the person said in the main chat, when this is a job from there.
    #[serde(skip)]
    pub said: Vec<String>,
}

/// A question about to be asked.
#[derive(Default)]
pub struct NewQuestion<'a> {
    pub body: &'a str,
    pub files: &'a [String],
    pub written_by: Option<&'a str>,
    pub brings: &'a [Brought],
    pub said: &'a [String],
}

/// An answer about to be written, with the question it belongs to.
pub struct NewAnswer<'a> {
    pub model: &'a Model,
    pub effort: &'a str,
    /// The model may search the web.
    pub web: bool,
}

/// How an answer ended.
pub struct Finish<'a> {
    pub state: State,
    pub problem: Option<&'a Problem>,
    pub body: &'a str,
    pub thinking: &'a str,
    pub thinking_ms: Option<i64>,
    pub total_ms: i64,
    pub usage: Option<&'a Usage>,
}

const COLUMNS: &str = "id, chat_id, parent_id, role, body, thinking, state, problem, model, model_name, place, thinking_ms, total_ms, left_out, created_at, files_left, facts_left, usage, copy_of IS NOT NULL, written_by, brings, said";

fn read(r: &Row) -> rusqlite::Result<Message> {
    Ok(Message {
        id: r.get(0)?,
        chat_id: r.get(1)?,
        parent_id: r.get(2)?,
        role: r.get(3)?,
        body: r.get(4)?,
        thinking: r.get(5)?,
        state: State::parse(&r.get::<_, String>(6)?),
        problem: r.get::<_, Option<String>>(7)?.and_then(|t| serde_json::from_str(&t).ok()),
        model: r.get(8)?,
        model_name: r.get(9)?,
        place: r.get::<_, Option<String>>(10)?.map(|p| if p == "cloud" { Place::Cloud } else { Place::Local }),
        thinking_ms: r.get(11)?,
        total_ms: r.get(12)?,
        left_out: r.get(13)?,
        created_at: r.get(14)?,
        files_left: r.get::<_, Option<String>>(15)?.and_then(|t| serde_json::from_str(&t).ok()),
        facts_left: r.get(16)?,
        usage: r.get::<_, Option<String>>(17)?.and_then(|t| serde_json::from_str(&t).ok()),
        copied: r.get(18)?,
        written_by: r.get(19)?,
        brings: r.get::<_, Option<String>>(20)?.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default(),
        said: r.get::<_, Option<String>>(21)?.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default(),
        memory: None,
        steps: vec![],
        changes: None,
        files: vec![],
        versions: vec![],
    })
}

pub(super) fn load(db: &Connection, id: &str) -> Result<Message> {
    let mut m = db.prepare_cached(&format!("SELECT {COLUMNS} FROM messages WHERE id = ?1"))?.query_row([id], read)?;
    m.files = files::of_message(db, id)?;
    if m.role == "assistant" {
        m.memory = memory::step_of(db, id)?;
        m.steps = steps::of_message(db, id)?;
        m.changes = changes::of_message(db, id)?;
    }
    m.versions = db
        .prepare_cached("SELECT id FROM messages WHERE chat_id = ?1 AND parent_id IS ?2 ORDER BY created_at, rowid")?
        .query_map(params![m.chat_id, m.parent_id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(m)
}

fn set_head(db: &Connection, chat_id: &str, head: &str) -> Result<()> {
    db.execute("UPDATE chats SET head = ?2, updated_at = ?3 WHERE id = ?1", params![chat_id, head, now()])?;
    Ok(())
}

fn insert_question(db: &Connection, chat_id: &str, parent: Option<&str>, q: &NewQuestion) -> Result<String> {
    let id = new_id();
    let brings = (!q.brings.is_empty()).then(|| serde_json::to_string(q.brings)).transpose()?;
    let said = (!q.said.is_empty()).then(|| serde_json::to_string(q.said)).transpose()?;
    db.execute(
        "INSERT INTO messages (id, chat_id, parent_id, role, body, state, created_at, written_by, brings, learned, said) VALUES (?1, ?2, ?3, 'user', ?4, 'done', ?5, ?6, ?7, ?8, ?9)",
        // only the person's own words say something about them
        params![id, chat_id, parent, q.body, now(), q.written_by, brings, q.written_by.is_some(), said],
    )?;
    files::attach(db, &id, q.files)?;
    threads::set_brought(db, chat_id, q.brings)?;
    search::index_message(db, &id)?;
    Ok(id)
}

fn insert_answer(db: &Connection, chat_id: &str, question: &str, a: &NewAnswer) -> Result<String> {
    let id = new_id();
    let place = if a.model.place == Place::Cloud { "cloud" } else { "local" };
    db.execute(
        "INSERT INTO messages (id, chat_id, parent_id, role, state, model, model_name, place, created_at)
         VALUES (?1, ?2, ?3, 'assistant', 'waiting', ?4, ?5, ?6, ?7)",
        params![id, chat_id, question, a.model.key, a.model.name, place, now()],
    )?;
    // what is used again is not put away any more
    db.execute("UPDATE chats SET model = ?2, effort = ?3, web = ?4, archived = 0 WHERE id = ?1", params![chat_id, a.model.key, a.effort, a.web])?;
    set_head(db, chat_id, &id)?;
    Ok(id)
}

impl Store {
    pub fn message(&self, id: &str) -> Result<Message> {
        load(&self.db(), id)
    }

    /// The messages of the version of the chat on screen, first to last.
    pub fn messages(&self, chat_id: &str) -> Result<Vec<Message>> {
        let head: Option<String> = self.db().query_row("SELECT head FROM chats WHERE id = ?1", [chat_id], |r| r.get(0))?;
        let Some(head) = head else { return Ok(vec![]) };
        let mut out = self.messages_before(&head)?;
        out.push(self.message(&head)?);
        Ok(out)
    }

    /// Every message of a chat, all versions included.
    pub fn all_messages(&self, chat_id: &str) -> Result<Vec<Message>> {
        let db = self.db();
        let ids: Vec<String> = db
            .prepare("SELECT id FROM messages WHERE chat_id = ?1 ORDER BY created_at, rowid")?
            .query_map([chat_id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        ids.iter().map(|id| load(&db, id)).collect()
    }

    /// The conversation that leads to a message, without the message itself.
    pub fn messages_before(&self, id: &str) -> Result<Vec<Message>> {
        self.history(id, false)
    }

    /// Online requests start after the last local answer. Apply the boundary before
    /// selecting attachments, replaying tools or handing a task to another chat.
    pub fn history(&self, id: &str, online: bool) -> Result<Vec<Message>> {
        let db = self.db();
        let mut next = load(&db, id)?.parent_id;
        let mut out = vec![];
        while let Some(id) = next {
            let m = load(&db, &id)?;
            if online && m.place == Some(Place::Local) {
                break;
            }
            next = m.parent_id.clone();
            out.push(m);
        }
        out.reverse();
        Ok(out)
    }

    /// The first question of a new chat, with its answer ready to be written. Returns (chat, answer).
    pub fn start_chat(&self, c: &NewChat, q: &NewQuestion, a: &NewAnswer) -> Result<(String, String)> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let chat = new_id();
        Self::insert_chat(&tx, &chat, c, a)?;
        let question = insert_question(&tx, &chat, None, q)?;
        let answer = insert_answer(&tx, &chat, &question, a)?;
        tx.commit()?;
        Ok((chat, answer))
    }

    /// Another question at the end of a chat. Returns the answer's id.
    pub fn ask(&self, chat_id: &str, q: &NewQuestion, a: &NewAnswer) -> Result<String> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let head: Option<String> = tx.query_row("SELECT head FROM chats WHERE id = ?1", [chat_id], |r| r.get(0))?;
        let question = insert_question(&tx, chat_id, head.as_deref(), q)?;
        let answer = insert_answer(&tx, chat_id, &question, a)?;
        tx.commit()?;
        Ok(answer)
    }

    /// A new version of a question. Its files come along. Returns the answer's id.
    pub fn edit_question(&self, message_id: &str, body: &str, a: &NewAnswer) -> Result<String> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let old = load(&tx, message_id)?;
        if old.role != "user" {
            return Err(Problem::new("bad_request"));
        }
        let attached: Vec<String> = old.files.into_iter().map(|f| f.id).collect();
        let question = insert_question(&tx, &old.chat_id, old.parent_id.as_deref(), &NewQuestion { body, files: &attached, brings: &old.brings, ..NewQuestion::default() })?;
        let answer = insert_answer(&tx, &old.chat_id, &question, a)?;
        tx.commit()?;
        Ok(answer)
    }

    /// A new version of an answer. Returns its id.
    pub fn answer_again(&self, message_id: &str, a: &NewAnswer) -> Result<String> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let old = load(&tx, message_id)?;
        let question = old.parent_id.filter(|_| old.role == "assistant").ok_or_else(|| Problem::new("bad_request"))?;
        let answer = insert_answer(&tx, &old.chat_id, &question, a)?;
        tx.commit()?;
        Ok(answer)
    }

    /// Shows another version of a message, with the newest conversation that followed it.
    pub fn show_version(&self, message_id: &str) -> Result<String> {
        let db = self.db();
        let chat: String = db.query_row("SELECT chat_id FROM messages WHERE id = ?1", [message_id], |r| r.get(0))?;
        let mut leaf = message_id.to_string();
        while let Some(child) = db
            .prepare_cached("SELECT id FROM messages WHERE parent_id = ?1 ORDER BY created_at DESC, rowid DESC LIMIT 1")?
            .query_row([&leaf], |r| r.get::<_, String>(0))
            .optional()?
        {
            leaf = child;
        }
        // looking at an older version is not activity, so the chat keeps its place in the list
        db.execute("UPDATE chats SET head = ?2 WHERE id = ?1", params![chat, leaf])?;
        Ok(chat)
    }

    pub fn set_running(&self, id: &str, left_out: i64, files_left: FilesLeft, facts_left: i64) -> Result<()> {
        let files = (files_left != FilesLeft::default()).then(|| serde_json::to_string(&files_left)).transpose()?;
        self.db().execute("UPDATE messages SET state = 'running', left_out = ?2, files_left = ?3, facts_left = ?4 WHERE id = ?1", params![id, left_out, files, facts_left])?;
        Ok(())
    }

    /// Saves an answer while it is being written, so a crash keeps what was already there.
    pub fn save_progress(&self, id: &str, body: &str, thinking: &str) -> Result<()> {
        self.db().execute("UPDATE messages SET body = ?2, thinking = ?3 WHERE id = ?1", params![id, body, thinking])?;
        Ok(())
    }

    pub fn finish(&self, id: &str, f: &Finish) -> Result<()> {
        let mut db = self.db();
        let tx = db.transaction()?;
        tx.execute(
            "UPDATE messages SET state = ?2, problem = ?3, body = ?4, thinking = ?5, thinking_ms = ?6, total_ms = ?7, usage = ?8 WHERE id = ?1",
            params![id, f.state.text(), f.problem.map(serde_json::to_string).transpose()?, f.body, f.thinking, f.thinking_ms, f.total_ms, f.usage.map(serde_json::to_string).transpose()?],
        )?;
        tx.execute("UPDATE chats SET updated_at = ?2 WHERE id = (SELECT chat_id FROM messages WHERE id = ?1)", params![id, now()])?;
        steps::stop(&tx, id)?;
        search::index_message(&tx, id)?;
        tx.commit()?;
        Ok(())
    }
}

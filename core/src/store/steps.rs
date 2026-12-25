use super::{new_id, Store};
use crate::problem::Result;
use rusqlite::{params, Connection, Row};
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum StepState {
    /// Another step comes first.
    Waiting,
    Running,
    /// Waits for the person to allow something.
    Asking,
    Done,
    Failed,
    /// The person said no.
    Refused,
    Stopped,
}

impl StepState {
    fn text(self) -> &'static str {
        match self {
            StepState::Waiting => "waiting",
            StepState::Running => "running",
            StepState::Asking => "asking",
            StepState::Done => "done",
            StepState::Failed => "failed",
            StepState::Refused => "refused",
            StepState::Stopped => "stopped",
        }
    }
    fn parse(s: &str) -> StepState {
        match s {
            "waiting" => StepState::Waiting,
            "running" => StepState::Running,
            "asking" => StepState::Asking,
            "done" => StepState::Done,
            "refused" => StepState::Refused,
            "stopped" => StepState::Stopped,
            _ => StepState::Failed,
        }
    }
}

/// One use of a tool, as the screen sees it.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub id: String,
    pub round: i64,
    pub tool: String,
    pub state: StepState,
    pub shown: Value,
    pub body_at: i64,
    pub thinking_at: i64,
    pub total_ms: Option<i64>,
}

/// One use of a tool, as a model is told about it in later questions.
#[derive(Debug)]
pub struct Used {
    pub id: String,
    pub round: i64,
    pub tool: String,
    pub inputs: String,
    pub result: String,
    pub body_at: i64,
}

/// Steps of a model with itself: it thought again, or calculated. They tell nothing that is not in its answer.
pub const ALONE: [&str; 2] = ["max", "calculate"];

pub struct NewStep {
    pub tool: String,
    pub inputs: String,
    pub shown: Value,
}

fn read(r: &Row) -> rusqlite::Result<Step> {
    Ok(Step {
        id: r.get(0)?,
        round: r.get(1)?,
        tool: r.get(2)?,
        state: StepState::parse(&r.get::<_, String>(3)?),
        shown: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default(),
        body_at: r.get(5)?,
        thinking_at: r.get(6)?,
        total_ms: r.get(7)?,
    })
}

pub fn of_message(db: &Connection, message_id: &str) -> Result<Vec<Step>> {
    Ok(db
        .prepare_cached("SELECT id, round, tool, state, shown, body_at, thinking_at, total_ms FROM steps WHERE message_id = ?1 ORDER BY position")?
        .query_map([message_id], read)?
        .collect::<rusqlite::Result<_>>()?)
}

/// Steps that had not ended when their answer did.
pub fn stop(db: &Connection, message_id: &str) -> Result<()> {
    db.execute("UPDATE steps SET state = 'stopped' WHERE message_id = ?1 AND state IN ('waiting', 'running', 'asking')", [message_id])?;
    Ok(())
}

impl Store {
    /// Saves the steps a model asked for at the same time, before any of them runs.
    pub fn add_steps(&self, message_id: &str, round: i64, body_at: i64, thinking_at: i64, new: Vec<NewStep>) -> Result<Vec<Step>> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let before: i64 = tx.query_row("SELECT count(*) FROM steps WHERE message_id = ?1", [message_id], |r| r.get(0))?;
        let mut out = vec![];
        for (n, s) in new.into_iter().enumerate() {
            let step = Step { id: new_id(), round, tool: s.tool, state: StepState::Waiting, shown: s.shown, body_at, thinking_at, total_ms: None };
            tx.execute(
                "INSERT INTO steps (id, message_id, position, round, tool, inputs, state, shown, body_at, thinking_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![step.id, message_id, before + n as i64, round, step.tool, s.inputs, step.state.text(), step.shown.to_string(), body_at, thinking_at],
            )?;
            out.push(step);
        }
        tx.commit()?;
        Ok(out)
    }

    /// Saves how far a step is. `result` is what later questions tell the model about it.
    pub fn save_step(&self, step: &Step, result: Option<&str>) -> Result<()> {
        self.db().execute(
            "UPDATE steps SET state = ?2, shown = ?3, total_ms = ?4, result = coalesce(?5, result) WHERE id = ?1",
            params![step.id, step.state.text(), step.shown.to_string(), step.total_ms, result],
        )?;
        Ok(())
    }

    /// Saves what a card shows after the person answered on it. Its state stays: the answer it is in may end just now.
    pub fn save_shown(&self, step: &Step, result: &str) -> Result<()> {
        self.db().execute("UPDATE steps SET shown = ?2, result = ?3 WHERE id = ?1", params![step.id, step.shown.to_string(), result])?;
        Ok(())
    }

    /// One step, and the answer it is in.
    pub fn step(&self, id: &str) -> Result<(String, Step)> {
        let sql = "SELECT id, round, tool, state, shown, body_at, thinking_at, total_ms, message_id FROM steps WHERE id = ?1";
        Ok(self.db().query_row(sql, [id], |r| Ok((r.get(8)?, read(r)?)))?)
    }

    /// What a tool did in the chats of a project, the newest first, each with its chat.
    pub fn steps_of(&self, project: &str, tool: &str) -> Result<Vec<(String, Step)>> {
        let sql = "SELECT s.id, s.round, s.tool, s.state, s.shown, s.body_at, s.thinking_at, s.total_ms, c.id FROM steps s
            JOIN messages m ON m.id = s.message_id JOIN chats c ON c.id = m.chat_id
            WHERE c.project_id = ?1 AND s.tool = ?2 AND s.state = 'done' ORDER BY m.created_at DESC, m.rowid DESC, s.position DESC";
        Ok(self.db().prepare_cached(sql)?.query_map([project, tool], |r| Ok((r.get(8)?, read(r)?)))?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn step_result(&self, id: &str) -> Result<String> {
        Ok(self.db().query_row("SELECT result FROM steps WHERE id = ?1", [id], |r| r.get(0))?)
    }

    pub fn used(&self, message_id: &str) -> Result<Vec<Used>> {
        Ok(self
            .db()
            .prepare_cached("SELECT id, round, tool, inputs, result, state, body_at FROM steps WHERE message_id = ?1 AND tool NOT IN (?2, ?3) ORDER BY position")?
            .query_map([message_id, ALONE[0], ALONE[1]], |r| {
                let (result, state): (String, String) = (r.get(4)?, r.get(5)?);
                let result = if state == "stopped" && result.is_empty() { "This was stopped before it finished.".into() } else { result };
                Ok(Used { id: r.get(0)?, round: r.get(1)?, tool: r.get(2)?, inputs: r.get(3)?, result, body_at: r.get(6)? })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }
}

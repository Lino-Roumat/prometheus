//! What the app tells the screen without being asked.

use crate::agent::apps::Now;
use crate::problem::Problem;
use crate::store::{Chat, Project, Step};
use crate::update::Update;
use serde::Serialize;
use std::sync::Arc;

/// What is happening before the first word.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// Another answer is using the model app.
    Waiting,
    /// The model app was closed and is being opened.
    Opening,
    Loading,
    /// The model is reading the question.
    Reading,
}

#[derive(Serialize, Clone, Debug)]
#[serde(tag = "type", rename_all = "lowercase", rename_all_fields = "camelCase")]
pub enum Event {
    /// `behind` is the chat being answered first, while waiting.
    Phase { chat_id: String, message_id: String, phase: Phase, behind: Option<String> },
    /// New words, and where they go. A screen that missed some sees a gap and reads the chat again.
    Words { chat_id: String, message_id: String, body_at: usize, body: String, thinking_at: usize, thinking: String, thinking_ms: Option<i64> },
    /// A step that began, went on or ended.
    Step { chat_id: String, message_id: String, step: Step },
    /// Prometheus began an answer by itself, so a screen that shows the chat reads it again.
    Begun { chat_id: String },
    Finished { chat_id: String, message_id: String },
    Chat { chat: Chat },
    /// Something new is known about the models, so the screen should ask for them again.
    Models,
    /// Something was remembered after this answer.
    Memory { chat_id: String, message_id: String },
    /// Something about a project changed without the person doing it.
    Project { project: Project },
    /// How much of a repository is on this PC, out of a hundred.
    Download { project_id: String, percent: usize },
    /// Something the person opened with Play, by the step that offered it. `trouble` is what it wrote last
    /// when it ended by itself and was not meant to.
    App { step: String, now: Now, trouble: Option<String> },
    /// The person changed something on another screen, a phone or the PC, so this one should ask again.
    Elsewhere,
    /// A model looks for something models made, which only a screen can find. It answers with `creations_found`.
    /// With a project only what was made there, its code too, and of `whole` also what it says.
    Creations { ask: String, project_id: Option<String>, whole: Option<String> },
    /// These chats hold another version of a creation now, so a screen that shows one reads it again.
    Versions { chats: Vec<String> },
    /// Max wants to know whether the pages in this answer work. A screen opens them and answers with `creation_tried`.
    TryOut { ask: String, chat_id: String, message_id: String, body: String },
    /// Something about the phones that may come in changed. Only the PC hears this.
    Phones,
    /// A new version of Prometheus is on its way, or ready, or going in.
    Update { update: Update },
    Problem { problem: Problem },
}

pub type Tell = Arc<dyn Fn(Event) + Send + Sync>;

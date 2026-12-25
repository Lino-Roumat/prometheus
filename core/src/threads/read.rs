//! Reading what another thread of the project found.

use super::{by_name, told};
use crate::chat::Answers;
use crate::store::{Chat, State};
use crate::tools::{At, Deed, Outcome, Tool, ToolSpec};
use async_trait::async_trait;
use serde_json::{json, Value};

pub struct Read {
    pub all: Answers,
    pub project: String,
    /// The chat that reads.
    pub chat: String,
    pub cloud: bool,
    /// The threads it can read, oldest first.
    pub names: Vec<String>,
}

impl Read {
    fn list(&self) -> String {
        let from = self.names.len().saturating_sub(told::LISTED);
        self.names[from..].iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", ")
    }

    /// How far it is, for the model.
    fn stands(&self, c: &Chat) -> &'static str {
        match c.last {
            _ if self.all.unsettled(c) => "It is still working on something, so this may change.",
            Some(State::Done) => "",
            _ => "Its last answer did not finish.",
        }
    }
}

#[async_trait]
impl Tool for Read {
    fn deed(&self) -> Deed {
        Deed::Looked
    }
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "read_thread",
            // how far each one is changes all the time, and a local model would read everything again each time
            about: format!("Reads what was last asked and answered in another thread of this project. The threads are: {}.", self.list()),
            inputs: json!({ "type": "object", "properties": { "name": { "type": "string" } }, "required": ["name"] }),
        }
    }

    fn starting(&self, inputs: &Value) -> Value {
        json!({ "name": inputs["name"].as_str().unwrap_or("") })
    }

    /// Another thread may have written more meanwhile.
    fn repeats(&self) -> bool {
        true
    }

    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let asked = inputs["name"].as_str().unwrap_or("").trim();
        let shown = json!({ "name": asked });
        let store = &self.all.store;
        let read = || {
            let Some(chat) = by_name(store.threads(&self.project, &self.chat, self.cloud)?, asked) else { return Ok(None) };
            let all = store.messages(&chat.id)?;
            Ok::<_, crate::problem::Problem>(Some((chat, all)))
        };
        let (chat, all) = match read() {
            Ok(Some(found)) => found,
            Ok(None) => return Outcome::failed(format!("There is no thread called \"{asked}\". The threads are: {}.", self.list()), shown),
            Err(p) => return Outcome::failed(format!("It could not be read ({}).", p.code), shown),
        };
        let shown = json!({ "name": chat.title, "chat": chat.id });
        // the last answer that holds something, and what it answers
        let Some(n) = all.iter().rposition(|m| m.role == "assistant" && !m.body.trim().is_empty()) else {
            return Outcome::failed(format!("\"{}\" has written nothing yet. {}", chat.title, self.stands(&chat)), shown);
        };
        let question = all[..n].iter().rfind(|m| m.role == "user").map(|m| m.body.trim()).unwrap_or_default();
        let said = told::result(&all[..=n], at.room.saturating_sub(1500).max(1000));
        let text = format!("{}\n\nAsked: {}\n\nAnswered:\n{said}", self.stands(&chat), crate::chat::cut(question, 1000));
        Outcome::done(text.trim(), shown).later(format!("You read \"{}\". Read it again if you need it.", chat.title))
    }
}

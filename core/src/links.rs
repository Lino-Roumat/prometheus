//! Linking something to a question: a creation, or a whole conversation, from any project or none. The model gets
//! its words as they were at that moment, the same way as those of a file. Part of `call`, see calls.rs.

use crate::calls::{answer, given, Id};
use crate::cards;
use crate::problem::{Problem, Result};
use crate::store::{Copy, Link, Message, State, ANSWERS, JOB, RESULTS};
use crate::App;
use serde_json::Value;

/// A conversation as a model reads it. "You" would be the model itself.
fn page(title: &str, messages: &[Message]) -> String {
    let mut out = format!("The conversation \"{title}\", as it was when the person linked it.\n");
    for m in messages.iter().filter(|m| !matches!(m.state, State::Waiting | State::Running)) {
        let who = match m.written_by.as_deref() {
            // Prometheus went on by itself there
            Some(RESULTS | ANSWERS) => continue,
            Some(JOB) => "The job of this thread",
            _ if m.role == "user" => "The person",
            _ => "The answer",
        };
        let files: String = m.files.iter().map(|f| format!("[{}: {}]\n", if m.role == "user" { "Added" } else { "Opened" }, f.name)).collect();
        out.push_str(&format!("\n## {who}\n\n{files}{}\n", cards::page(m).trim()));
    }
    out
}

impl App {
    pub(crate) fn link_call(&self, name: &str, args: Value) -> Result<Value> {
        let store = &self.store;
        let id = match name {
            "link_creation" => {
                let c: Copy = given(args)?;
                let link = Link { creation: Some(c.id.clone()), local: store.made_locally(&c.id)?, chat: None, kind: c.kind, language: c.language };
                store.link(&c.name, &c.content, &link)?
            }
            "link_chat" => {
                let id = given::<Id>(args)?.id;
                let chat = store.chat(&id)?;
                let link = Link { chat: Some(id.clone()), local: store.written_locally()?.contains(&id), ..Link::default() };
                store.link(&chat.title, &page(&chat.title, &store.messages(&id)?), &link)?
            }
            _ => return Err(Problem::new("bad_request").detail(name)),
        };
        answer(store.file(&id)?.info)
    }
}

//! Asking, asking again, and opening a chat. Part of `call`, see calls.rs.

use crate::calls::answer;
use crate::chat::first_title;
use crate::models::Model;
use crate::problem::{Problem, Result};
use crate::store::{NewAnswer, NewChat, NewQuestion};
use crate::App;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Ask {
    /// None starts a new chat.
    chat_id: Option<String>,
    /// Where the new chat goes.
    project_id: Option<String>,
    /// It goes to the main chat of the project, which begins with the first question.
    #[serde(default)]
    main: bool,
    text: String,
    #[serde(default)]
    files: Vec<String>,
    model: String,
    effort: String,
    /// The model may search the web. Never unless it is said.
    #[serde(default)]
    web: bool,
}

/// Another try: an edited question when there is text, a new answer when there is none.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Again {
    message_id: String,
    text: Option<String>,
    model: String,
    effort: String,
    #[serde(default)]
    web: bool,
}

impl App {
    pub(crate) fn show(&self, id: &str) -> Result<Value> {
        let chat = self.store.chat(id)?;
        let mut messages = self.store.messages(id)?;
        let running = self.answers.catch_up(id, &mut messages);
        answer(json!({ "chat": chat, "messages": messages, "running": running }))
    }

    /// Refused before anything is saved, so the person's text and picture stay in the message box.
    fn check_pictures(&self, model: &Model, files: &[String]) -> Result<()> {
        for id in files {
            if !model.vision && self.store.file(id)?.info.kind == "image" {
                return Err(Problem::new("no_vision").app(&model.name));
            }
        }
        Ok(())
    }

    pub(crate) fn ask(&self, a: Ask) -> Result<Value> {
        // two questions pressed at once must not both get through
        let _one = self.answers.one.lock().unwrap_or_else(|e| e.into_inner());
        let text = a.text.trim();
        if text.is_empty() && a.files.is_empty() {
            return Err(Problem::new("bad_request"));
        }
        let model = self.hub.model(&a.model)?;
        self.check_pictures(&model, &a.files)?;
        let new = NewAnswer { model: &model, effort: &a.effort, web: a.web };
        let there = match (&a.chat_id, &a.project_id) {
            (None, Some(project)) if a.main => self.store.main_chat(project)?,
            _ => a.chat_id,
        };
        let file = a.files.first().map(|f| self.store.file(f)).transpose()?;
        let title = first_title(text, file.as_ref().map(|f| f.info.name.as_str()));
        let question = NewQuestion { body: text, files: &a.files, ..NewQuestion::default() };
        let (chat, id) = match there {
            Some(chat) => {
                self.answers.check_free(&chat)?;
                self.store.name_branch(&chat, &title)?;
                // what threads found since the last question comes along with this one
                let brings = if self.store.chat(&chat)?.main { self.answers.brings(&chat, false)? } else { vec![] };
                let id = self.store.ask(&chat, &NewQuestion { brings: &brings, ..question }, &new)?;
                (chat, id)
            }
            None if a.main => {
                let project = self.store.project(a.project_id.as_deref().unwrap_or_default())?;
                self.store.start_chat(&NewChat { title: &project.name, named: true, project: Some(&project.id), main: true }, &question, &new)?
            }
            None => self.store.start_chat(&NewChat { title: &title, project: a.project_id.as_deref(), ..NewChat::default() }, &question, &new)?,
        };
        self.answers.begin(chat.clone(), id, model, a.effort);
        self.show(&chat)
    }

    pub(crate) fn again(&self, a: Again) -> Result<Value> {
        let _one = self.answers.one.lock().unwrap_or_else(|e| e.into_inner());
        let old = self.store.message(&a.message_id)?;
        self.answers.check_free(&old.chat_id)?;
        let model = self.hub.model(&a.model)?;
        let new = NewAnswer { model: &model, effort: &a.effort, web: a.web };
        let id = match a.text.as_deref().map(str::trim) {
            Some("") if old.files.is_empty() => return Err(Problem::new("bad_request")),
            Some(text) => {
                self.check_pictures(&model, &old.files.iter().map(|f| f.id.clone()).collect::<Vec<_>>())?;
                self.store.edit_question(&a.message_id, text, &new)?
            }
            None => self.store.answer_again(&a.message_id, &new)?,
        };
        self.answers.begin(old.chat_id.clone(), id, model, a.effort);
        self.show(&old.chat_id)
    }
}

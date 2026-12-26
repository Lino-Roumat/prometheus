//! What a model can do in Prometheus itself, when the person asks for it: almost everything the person can do
//! with the mouse. Four tools, because each one costs a small model some of its attention:
//! - `look.rs`: what is there, and what can be changed. `creations.rs` asks the screen for what models made.
//! - `add.rs`: a new conversation, project, file or fact.
//! - `change.rs`: a name, a setting, a model. `settings.rs` lists the settings, `newest.rs` gets a new version.
//! - `remove.rs`: archiving and deleting. The person sees the list first and decides.
//!
//! What can be taken back is done at once, and `back.rs` takes it back. What can't, or would send words of the
//! person to a service online, is asked first. What only a person at the PC can do, such as signing in or
//! choosing a folder, is left to them, with a button that leads there.

mod add;
mod back;
mod change;
pub(crate) mod creations;
mod look;
pub(crate) mod names;
mod newest;
mod remove;
mod settings;

use crate::chat::Answers;
use crate::events::Event;
use crate::models::{Model, Place, Source};
use crate::problem::{Problem, Result};
use crate::store::{Chat, Project, Store, ANSWERS, ASKED, JOB};
use crate::tools::{At, Outcome, Tools};
use names::{one_of, plain};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;

/// Said once for all four, where the model learns how to answer. Try any change on a real small model.
const HINT: &str = "The person talks to you in Prometheus, an app on their PC that holds their conversations, projects, creations, memory, settings, models and connectors. When they ask for something in the app itself, such as a new project, another theme, or tidying up old conversations, do it with the _prometheus tools instead of explaining how. Use these only for that. What can be taken back is done at once: say in one short sentence what you did.";

/// How the names of all four end.
pub(crate) const NAMED: &str = "_prometheus";
/// What makes something new, and so what saves a fact.
pub(crate) const ADD: &str = "add_to_prometheus";

/// What an answer works with.
struct Inside {
    all: Answers,
    /// The chat of the answer.
    chat: String,
    project: Option<String>,
    model: Model,
    effort: String,
    /// The conversations this answer began.
    begun: AtomicUsize,
}

/// None for work that a model gave out: only the person says what happens to their app.
pub(crate) fn offered(all: &Answers, chat: &Chat, model: &Model, effort: &str, answer: &str) -> Result<Tools> {
    // a click on an answer says no more than the question it belongs to
    let asked = all.store.history(answer, model.place == Place::Cloud)?.into_iter().rfind(|m| m.role == "user" && m.written_by.as_deref() != Some(ANSWERS));
    if !model.tools || asked.is_none_or(|q| [Some(JOB), Some(ASKED)].contains(&q.written_by.as_deref())) {
        return Ok(vec![]);
    }
    let me = Arc::new(Inside { all: all.clone(), chat: chat.id.clone(), project: chat.project_id.clone(), model: model.clone(), effort: effort.into(), begun: AtomicUsize::default() });
    Ok(vec![Arc::new(look::Look(me.clone())), Arc::new(add::Add(me.clone())), Arc::new(change::Change(me.clone())), Arc::new(remove::Remove(me))])
}

pub(crate) use back::{undo, Back};

/// Words for the model, and what the screen shows. The first is what went wrong when it is an `Err`.
type Did = std::result::Result<(String, Value), String>;

fn broke(p: Problem) -> String {
    match p.code.as_str() {
        "not_found" => "It is not there any more.".into(),
        code => format!("This did not work ({code}{}). Tell the person.", p.detail.map_or(String::new(), |d| format!(": {d}"))),
    }
}

/// One of the words the tool knows, however the model wrote it.
fn kind(inputs: &Value, known: &[&'static str]) -> Option<&'static str> {
    let said = plain(inputs["what"].as_str().unwrap_or(""));
    let same = |k: &&&str| **k == said || said.strip_suffix('s') == Some(**k) || k.strip_suffix('s') == Some(&said);
    // what the screen calls them, or once did
    let other = match said.trim_end_matches('s') {
        "chat" | "thread" => "conversation",
        "fact" | "memorie" => "memory",
        "app" | "service" => "connector",
        "prometheu" | "version" => "update",
        _ => return known.iter().find(same).copied(),
    };
    known.iter().find(|k| k.trim_end_matches('s') == other).copied()
}

impl Inside {
    fn store(&self) -> &Store {
        &self.all.store
    }

    fn cloud(&self) -> bool {
        self.model.place == Place::Cloud
    }

    /// Whether memory works by itself here: the model is told what is remembered, and new facts are found after the
    /// answer (`chat/recall.rs`, `chat/learn.rs`).
    fn knows_facts(&self) -> bool {
        !self.cloud() && self.store().memory_on().unwrap_or(false)
    }

    /// The screens read everything again.
    fn tell(&self) {
        (self.all.tell)(Event::Elsewhere);
    }

    /// What the question said about memory is done now, so nobody reads it for facts again after the answer.
    fn remembered(&self, answer: &str) -> std::result::Result<(), String> {
        let mark = || match self.store().unlearned(answer)?.pop() {
            Some((question, _)) => self.store().learn(answer, &[question], &[]).map(drop),
            None => Ok(()),
        };
        mark().map_err(broke)
    }

    /// Every conversation this model may know of, the one used last first, and how many it may not: what a local
    /// model wrote is nothing for a service online.
    fn chats(&self) -> Result<(Vec<Chat>, usize)> {
        let mut all = self.store().chats()?;
        let before = all.len();
        if self.cloud() {
            let local: HashSet<String> = self.store().written_locally()?;
            all.retain(|c| !local.contains(&c.id));
        }
        let hidden = before - all.len();
        Ok((all, hidden))
    }

    /// The conversation with this name, or this one when none is given.
    fn chat(&self, name: &str) -> std::result::Result<Chat, String> {
        let (all, hidden) = self.chats().map_err(broke)?;
        if ["", "this", "this one", "this conversation", "this chat", "current"].contains(&plain(name).as_str()) {
            return all.into_iter().find(|c| c.id == self.chat).ok_or_else(|| "This conversation is unavailable to this model.".into());
        }
        let found = one_of("conversation", &self.but_this(all, name), name, |c| (&c.id, &c.title)).cloned();
        found.map_err(|e| if hidden == 0 { e } else { format!("{e} {}", look::hidden(hidden)) })
    }

    /// Without this one, unless exactly its name was said. It is called after the request itself, so it would hold
    /// the words of every one.
    fn but_this(&self, mut all: Vec<Chat>, name: &str) -> Vec<Chat> {
        let said = plain(name);
        all.retain(|c| c.id != self.chat || said == plain(&c.title) || said.ends_with(&names::mark(&c.id)));
        all
    }

    /// The same for a project.
    fn project(&self, name: &str) -> std::result::Result<Project, String> {
        let all = self.store().projects().map_err(broke)?;
        if ["", "this", "this one", "this project", "current"].contains(&plain(name).as_str()) {
            let own = self.project.as_ref().and_then(|id| all.into_iter().find(|p| p.id == *id));
            return own.ok_or_else(|| "This conversation is in no project, so say which one.".into());
        }
        one_of("project", &all, name, |p| (&p.id, &p.name)).cloned()
    }

    /// What models made in the conversations this model may know of.
    async fn creations(&self, chats: &[Chat]) -> std::result::Result<Vec<creations::Creation>, String> {
        let all = self.all.creations.ask(&self.all.tell, creations::PATIENCE, |ask| Event::Creations { ask, project_id: None, whole: None }).await;
        let mut all = all.ok_or_else(|| "The list of creations could not be read just now. Say so.".to_string())?;
        all.retain(|c| chats.iter().any(|chat| chat.id == c.chat_id));
        Ok(all)
    }

    async fn sources(&self) -> Result<Vec<Source>> {
        let mut all = self.all.hub.sources().await?;
        self.all.correct(&mut all);
        Ok(all)
    }

    /// The model with this name, among those the person can choose from, by the name they see.
    async fn find_model(&self, name: &str) -> std::result::Result<Model, String> {
        if ["", "this", "this one", "this model", "current", "you", "me", "same", "default"].contains(&plain(name).as_str()) {
            return Ok(self.model.clone());
        }
        let aliases = self.store().setting("aliases").map_err(broke)?.unwrap_or_default();
        let all: Vec<(String, Model)> = self.sources().await.map_err(broke)?.into_iter().flat_map(|s| s.models).map(|m| (look::shown_as(&aliases, &m), m)).collect();
        one_of("model", &all, name, |(shown, m)| (&m.key, shown)).map(|(_, m)| m.clone())
    }

    /// Asks before what stays on this PC goes to a service online, unless that is where it goes already.
    async fn may_leave(&self, to: &Model, shown: &Value, at: &At<'_>) -> std::result::Result<(), Outcome> {
        if self.cloud() || to.place == Place::Local {
            return Ok(());
        }
        let mut question = shown.clone();
        question["ask"] = json!({ "what": "to_cloud", "model": to.name, "service": to.source_name });
        let reply = at.ask(question).await;
        if reply.yes { Ok(()) } else { Err(Outcome::refused(&reply, shown.clone())) }
    }
}

/// The place in the app where the person does it themselves.
fn themselves(shown: &Value, part: &str, said: &str) -> Outcome {
    let mut shown = shown.clone();
    shown["go"] = json!({ "view": "settings", "part": part });
    Outcome::failed(format!("Only the person can do this, so nothing was done yet. {said} A button that leads there is under your answer now: say in one sentence what they do there."), shown)
}

/// What a step shows, with more in it.
fn with(shown: &Value, more: Value) -> Value {
    let mut out = shown.clone();
    if let (Some(out), Value::Object(more)) = (out.as_object_mut(), more) {
        out.extend(more);
    }
    out
}

fn finish(did: Did, shown: Value) -> Outcome {
    match did {
        Ok((said, shown)) => Outcome::done(said, shown),
        // told only what is missing, a small model says that it is done
        Err(said) => Outcome::failed(format!("Nothing was done yet. {said}"), shown),
    }
}

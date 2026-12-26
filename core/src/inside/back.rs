//! Taking back what a model did in Prometheus. What that needs is kept in the step itself. Where the person has
//! gone on since, nothing is touched, because their newer work is worth more.

use super::broke;
use crate::chat::Answers;
use crate::events::Event;
use crate::models::Model;
use crate::problem::{Problem, Result};
use crate::store::{Chat, ChatChange, CreationMark, Fact, Memory, Project, ProjectChange, Store};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum Back {
    /// `before` is null when it was never chosen.
    Setting { key: String, before: Value, now: Value },
    Chat { id: String, before: ChatChange, now: ChatChange },
    Project { id: String, before: ProjectChange, now: ProjectChange },
    NewChat { id: String, original: Option<ChatChange> },
    NewProject { id: String, now: ProjectChange },
    NewFile { project: String, file: String },
    /// Everything one answer changed in a file, so several steps may hold the same.
    File { file: String, version: String },
    /// Everything one answer changed in a creation from another chat. This is the file with that version.
    Version { version: String },
    /// A fact that was added, changed or forgotten.
    Facts { before: Vec<Memory>, now: Option<Memory> },
    Creation { id: String, before: CreationMark, now: CreationMark },
    Favourite { key: String, before: bool },
    Listed { service: String, model: Box<Model>, before: bool },
    /// What was archived.
    Away { kind: String, ids: Vec<String> },
}

impl Back {
    /// Puts it into what the step shows.
    pub fn into(self, mut shown: Value) -> Value {
        shown["back"] = json!(self);
        shown
    }
}

/// The parts of a chat that `like` holds.
pub fn chat_as(c: &Chat, like: &ChatChange) -> ChatChange {
    ChatChange {
        title: like.title.as_ref().map(|_| c.title.clone()),
        pinned: like.pinned.map(|_| c.pinned),
        model: like.model.as_ref().and(c.model.clone()),
        effort: like.effort.as_ref().map(|_| c.effort.clone()),
        web: like.web.map(|_| c.web),
        project_id: like.project_id.as_ref().map(|_| c.project_id.clone().unwrap_or_default()),
        archived: like.archived.map(|_| c.archived),
    }
}

pub fn project_as(p: &Project, like: &ProjectChange) -> ProjectChange {
    ProjectChange {
        name: like.name.as_ref().map(|_| p.name.clone()),
        about: like.about.as_ref().map(|_| p.about.clone()),
        instructions: like.instructions.as_ref().map(|_| p.instructions.clone()),
        icon: like.icon.as_ref().map(|_| p.icon.clone()),
        colour: like.colour.as_ref().map(|_| p.colour.clone()),
        pinned: like.pinned.map(|_| p.pinned),
        archived: like.archived.map(|_| p.archived),
    }
}

fn late() -> Problem {
    Problem::new("undo_late")
}

fn same<T: PartialEq>(is: T, was: &T) -> Result<()> {
    if is == *was { Ok(()) } else { Err(late()) }
}

/// Takes a step back, once.
pub(crate) async fn undo(all: &Answers, step: &str) -> Result<()> {
    let (message, step) = all.store.step(step)?;
    let how = &step.shown["back"];
    let back: Back = serde_json::from_value(how.clone()).map_err(|_| Problem::new("bad_request"))?;
    let models = matches!(back, Back::Setting { .. } | Back::Favourite { .. } | Back::Listed { .. });
    match take(all, back).await {
        // what it made or changed is gone, so there is nothing left of it
        Err(p) if p.code == "not_found" => {}
        other => other?,
    }
    let message = all.store.message(&message)?;
    for mut step in message.steps.into_iter().filter(|s| s.shown["back"] == *how) {
        if let Some(shown) = step.shown.as_object_mut() {
            shown.remove("back");
            shown.remove("go");
            shown.insert("undone".into(), json!(true));
        }
        let said = format!("{} (The person took this back afterwards.)", all.store.step_result(&step.id)?);
        all.store.save_step(&step, Some(&said))?;
        (all.tell)(Event::Step { chat_id: message.chat_id.clone(), message_id: message.id.clone(), step });
    }
    (all.tell)(Event::Elsewhere);
    if models {
        (all.tell)(Event::Models);
    }
    Ok(())
}

async fn take(all: &Answers, back: Back) -> Result<()> {
    let store: &Store = &all.store;
    match back {
        Back::Setting { key, before, now } => {
            same(store.setting(&key)?.unwrap_or_default(), &now)?;
            if key == "memory" {
                store.start_learning_from_now()?;
            }
            if before.is_null() { store.drop_setting(&key)? } else { store.set_setting(&key, &before)? }
        }
        Back::Chat { id, before, now } => {
            same(chat_as(&store.chat(&id)?, &now), &now)?;
            store.change_chat(&id, &before)?;
        }
        Back::Project { id, before, now } => {
            same(project_as(&store.project(&id)?, &now), &now)?;
            store.change_project(&id, &before)?;
        }
        Back::NewChat { id, original } => {
            // Old steps have no proof of the original state. Keep the conversation.
            all.remove_chat(&id, Some(original.as_ref().ok_or_else(late)?)).await?;
        }
        Back::NewProject { id, now } => {
            let p = store.project(&id)?;
            let used = !p.files.is_empty() || p.folder.is_some();
            if used || project_as(&p, &now) != now {
                return Err(late());
            }
            // refuses when there is a chat in it
            store.delete_project(&id, &[])?;
        }
        Back::NewFile { project, file } => {
            // it was changed since
            if store.file(&file)?.info.versions > 0 {
                return Err(late());
            }
            store.remove_project_file(&project, &file)?;
        }
        Back::File { file, version } => {
            if !store.take_back_file(&file, &version)? {
                return Err(late());
            }
        }
        Back::Version { version } => {
            if !store.take_back_version(&version)? {
                return Err(late());
            }
        }
        Back::Facts { before, now } => {
            if let Some(now) = &now {
                let is = store.memories()?.into_iter().find(|m| m.id == now.id).ok_or_else(|| Problem::new("not_found"))?;
                same(&is.text, &&now.text)?;
                store.delete_facts(Some(&now.id))?;
            }
            store.put_back(&before)?;
        }
        Back::Creation { id, before, now: _ } => store.mark_creation(&id, &before)?,
        Back::Favourite { key, before } => store.set_favourite(&key, before)?,
        Back::Listed { service, model, before } => store.choose_model(&service, &model, before)?,
        Back::Away { kind, ids } => bring(store, &kind, &ids)?,
    }
    Ok(())
}

/// Back into the lists.
pub fn bring(store: &Store, kind: &str, ids: &[String]) -> Result<()> {
    for id in ids {
        let back = match kind {
            "conversation" => store.change_chat(id, &ChatChange { archived: Some(false), ..ChatChange::default() }).map(drop),
            "project" => store.change_project(id, &ProjectChange { archived: Some(false), ..ProjectChange::default() }).map(drop),
            _ => store.mark_creation(id, &CreationMark { hidden: Some(false), ..CreationMark::default() }),
        };
        match back {
            Err(p) if p.code == "not_found" => {}
            other => other?,
        }
    }
    Ok(())
}

/// Saves a setting and says how to take that back.
pub fn set(store: &Store, key: &str, now: Value) -> std::result::Result<Back, String> {
    let before = store.setting(key).map_err(broke)?.unwrap_or_default();
    if key == "memory" {
        // what was said while it was off stays unread
        store.start_learning_from_now().map_err(broke)?;
    }
    store.set_setting(key, &now).map_err(broke)?;
    Ok(Back::Setting { key: key.into(), before, now })
}

/// The words of a fact, and where it counts.
pub fn as_fact(m: &Memory, text: String) -> Fact {
    Fact { kind: m.kind, project_id: m.project_id.clone(), text }
}

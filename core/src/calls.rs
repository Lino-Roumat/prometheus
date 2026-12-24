//! Everything the screen can ask for, by name. The app and the test bridge both come through here.

use crate::agent::undo::Edited;
use crate::chat::first_title;
use crate::models::{Model, PRESETS};
use crate::problem::{Problem, Result};
use crate::store::{ChatChange, Fact, NewAnswer, NewFile, ProjectChange, Service, PRIVATE};
use crate::tools::Reply;
use crate::{backup, export, App};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ask {
    /// None starts a new chat.
    chat_id: Option<String>,
    /// Where the new chat goes.
    project_id: Option<String>,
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
struct Again {
    message_id: String,
    text: Option<String>,
    model: String,
    effort: String,
    #[serde(default)]
    web: bool,
}

#[derive(Deserialize)]
struct Connect {
    /// Given when changing the key of a service that is already there.
    id: Option<String>,
    kind: String,
    name: String,
    url: String,
    key: String,
}

#[derive(Deserialize)]
struct Change {
    id: String,
    #[serde(flatten)]
    change: ChatChange,
}

#[derive(Deserialize)]
struct ChangeProject {
    /// None makes a new project.
    id: Option<String>,
    #[serde(flatten)]
    change: ProjectChange,
}

/// Undoes what an answer changed in the project's folder, or brings it back.
#[derive(Deserialize)]
struct UndoChanges {
    id: String,
    #[serde(default)]
    back: bool,
    edited: Edited,
}

#[derive(Deserialize)]
struct SeeChange {
    id: String,
    path: String,
}

#[derive(Deserialize)]
struct ProjectFile {
    id: String,
    file: String,
}

#[derive(Deserialize)]
struct WriteFact {
    /// None adds a new one.
    id: Option<String>,
    #[serde(flatten)]
    fact: Fact,
}

#[derive(Deserialize)]
struct DeleteFacts {
    /// None deletes everything.
    id: Option<String>,
}

#[derive(Deserialize)]
struct Choose {
    id: String,
    model: Model,
    on: bool,
}

#[derive(Deserialize)]
pub(crate) struct Id {
    pub id: String,
}

/// The answer to a step that asks.
#[derive(Deserialize)]
struct Replied {
    id: String,
    #[serde(flatten)]
    reply: Reply,
}

#[derive(Deserialize)]
struct Text {
    text: String,
}

#[derive(Deserialize)]
struct Key {
    id: String,
    key: String,
}

#[derive(Deserialize)]
struct Switch {
    id: String,
    on: bool,
}

#[derive(Deserialize)]
struct Setting {
    key: String,
    value: Value,
}

pub(crate) fn given<T: DeserializeOwned>(v: Value) -> Result<T> {
    Ok(serde_json::from_value(v)?)
}

pub(crate) fn answer(v: impl Serialize) -> Result<Value> {
    Ok(serde_json::to_value(v)?)
}

impl App {
    pub async fn call(&self, name: &str, args: Value) -> Result<Value> {
        let (store, hub) = (&self.store, &self.hub);
        match name {
            "start" => answer(json!({
                "chats": store.chats()?, "projects": store.projects()?, "busy": self.answers.busy_chats(), "asking": self.answers.open_questions(), "settings": store.settings()?,
                "favourites": store.favourites()?, "presets": PRESETS, "notice": self.notice, "version": env!("CARGO_PKG_VERSION"),
            })),
            "chats" => answer(store.chats()?),
            "chat" => self.show(&given::<Id>(args)?.id),
            "search" => answer(store.search(&given::<Text>(args)?.text)?),
            "change_chat" => {
                let c: Change = given(args)?;
                answer(store.change_chat(&c.id, &c.change)?)
            }
            "delete_chat" => {
                let id = given::<Id>(args)?.id;
                self.answers.stop_and_wait(&id).await;
                answer(store.delete_chat(&id)?)
            }
            "projects" => answer(store.projects()?),
            "save_project" => {
                let c: ChangeProject = given(args)?;
                answer(match &c.id {
                    Some(id) => store.change_project(id, &c.change)?,
                    None => store.new_project(&c.change)?,
                })
            }
            "delete_project" => {
                let id = given::<Id>(args)?.id;
                let folder = self.folder_of(&id)?;
                store.delete_project(&id)?;
                self.left(folder)?;
                Ok(Value::Null)
            }
            "forget_folder" => self.move_to(&given::<Id>(args)?.id, None),
            "undo_changes" => {
                let u: UndoChanges = given(args)?;
                self.answers.check_free(&store.message(&u.id)?.chat_id)?;
                answer(self.agent.undo(&u.id, u.back, u.edited).await?)
            }
            "see_change" => {
                let c: SeeChange = given(args)?;
                self.agent.see(&c.id, c.path).await
            }
            "add_project_file" => {
                let f: ProjectFile = given(args)?;
                answer(store.add_project_file(&f.id, &f.file)?)
            }
            "remove_project_file" => {
                let f: ProjectFile = given(args)?;
                answer(store.remove_project_file(&f.id, &f.file)?)
            }
            "memories" => answer(store.memories()?),
            "write_fact" => {
                let w: WriteFact = given(args)?;
                answer(store.write_fact(w.id.as_deref(), &w.fact)?)
            }
            "delete_facts" => {
                let gone = store.delete_facts(given::<DeleteFacts>(args)?.id.as_deref())?;
                *self.deleted_facts.lock().unwrap_or_else(|e| e.into_inner()) = gone;
                Ok(Value::Null)
            }
            "undo_delete" => answer(store.put_back(&std::mem::take(&mut *self.deleted_facts.lock().unwrap_or_else(|e| e.into_inner())))?),
            "unlearn" => {
                let id = given::<Id>(args)?.id;
                store.unlearn(&id)?;
                answer(store.message(&id)?)
            }
            "ask" => self.ask(given(args)?),
            "again" => self.again(given(args)?),
            "stop" => {
                self.answers.stop(&given::<Id>(args)?.id);
                Ok(Value::Null)
            }
            "reply" => {
                let r: Replied = given(args)?;
                answer(self.answers.reply(&r.id, r.reply)?)
            }
            "show_version" => {
                let id = given::<Id>(args)?.id;
                self.answers.check_free(&store.message(&id)?.chat_id)?;
                self.show(&store.show_version(&id)?)
            }
            "add_file" => answer(store.add_file(given::<NewFile>(args)?)?),
            "picture" => answer(store.picture(&given::<Id>(args)?.id)?),
            "file_words" => answer(store.file(&given::<Id>(args)?.id)?.text),
            "zip_files" => answer(store.file(&given::<Id>(args)?.id)?.zip),
            "sources" => {
                let mut all = hub.sources().await?;
                self.answers.correct(&mut all);
                answer(all)
            }
            "open_app" => answer(hub.start(&given::<Id>(args)?.id).await?),
            "free_app" => answer(hub.free(&given::<Id>(args)?.id).await?),
            "unlock_app" => {
                let k: Key = given(args)?;
                answer(hub.unlock(&k.id, k.key.trim()).await?)
            }
            "connect" => {
                let c: Connect = given(args)?;
                // one of each known service; any number of others
                let new = if c.kind == "other" { format!("other-{}", crate::store::new_id()) } else { c.kind.clone() };
                let service = match c.id {
                    Some(id) => store.services()?.into_iter().find(|s| s.id == id).ok_or_else(|| Problem::new("service_gone"))?,
                    None => Service { id: new, kind: c.kind, name: c.name.trim().into(), url: c.url },
                };
                let id = service.id.clone();
                let models = hub.connect(service, &c.key).await?;
                answer(json!({ "id": id, "models": models }))
            }
            "offered" => answer(hub.offered(&given::<Id>(args)?.id).await?),
            "choose_model" => {
                let c: Choose = given(args)?;
                answer(store.choose_model(&c.id, &c.model, c.on)?)
            }
            "disconnect" => answer(hub.disconnect(&given::<Id>(args)?.id)?),
            "favourite" => {
                let s: Switch = given(args)?;
                answer(store.set_favourite(&s.id, s.on)?)
            }
            "set" => {
                let s: Setting = given(args)?;
                if s.key.starts_with(PRIVATE) {
                    return Err(Problem::new("bad_request"));
                }
                if s.key == "memory" {
                    store.start_learning_from_now()?;
                }
                answer(store.set_setting(&s.key, &s.value)?)
            }
            "web" => answer(self.web.status()?),
            "copies" => {
                let days: Vec<String> = backup::copies(&self.copies_dir).iter().filter_map(|p| Some(p.file_stem()?.to_str()?.trim_start_matches("prometheus-").chars().take(10).collect())).collect();
                answer(days)
            }
            _ if name.starts_with("creation") => self.creation_call(name, args),
            _ => self.github_call(name, args).await,
        }
    }

    /// Writes everything to one zip. Not part of `call`: only the app itself chooses where files go.
    pub async fn export(&self, to: &Path) -> Result<usize> {
        let (store, to) = (self.store.clone(), to.to_path_buf());
        tokio::task::spawn_blocking(move || export::write(&store, &to)).await.map_err(|e| Problem::new("files").detail(e.to_string()))?
    }

    /// The folder the coding agent works in. Not part of `call`: only the person chooses it, in a window of the app.
    pub fn set_folder(&self, project: &str, folder: &Path) -> Result<Value> {
        let folder = self.agent.check_folder(folder)?;
        self.move_to(project, Some(&folder))
    }

    pub(crate) fn move_to(&self, project: &str, folder: Option<&str>) -> Result<Value> {
        let before = self.folder_of(project)?;
        let now = self.store.set_project_folder(project, folder)?;
        self.left(before)?;
        answer(now)
    }

    /// Two projects can share a folder, so it is only left when none has it.
    fn left(&self, folder: Option<String>) -> Result<()> {
        if let Some(f) = folder {
            if !self.store.projects()?.iter().any(|p| p.folder.as_ref() == Some(&f)) {
                self.agent.leave(&f);
            }
        }
        Ok(())
    }

    pub fn folder_of(&self, project: &str) -> Result<Option<String>> {
        Ok(self.store.project(project)?.folder)
    }

    /// A file an answer made or changed, for the person to open.
    pub fn file_of(&self, message: &str, path: &str) -> Result<std::path::PathBuf> {
        self.agent.to_open(message, path)
    }

    fn show(&self, id: &str) -> Result<Value> {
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

    fn ask(&self, a: Ask) -> Result<Value> {
        // two questions pressed at once must not both get through
        let _one = self.asking.lock().unwrap_or_else(|e| e.into_inner());
        let text = a.text.trim();
        if text.is_empty() && a.files.is_empty() {
            return Err(Problem::new("bad_request"));
        }
        let model = self.hub.model(&a.model)?;
        self.check_pictures(&model, &a.files)?;
        let new = NewAnswer { model: &model, effort: &a.effort, web: a.web };
        let (chat, id) = match a.chat_id {
            Some(chat) => {
                self.answers.check_free(&chat)?;
                let id = self.store.ask(&chat, text, &a.files, &new)?;
                (chat, id)
            }
            None => {
                let file = a.files.first().map(|f| self.store.file(f)).transpose()?;
                let title = first_title(text, file.as_ref().map(|f| f.info.name.as_str()));
                self.store.start_chat(&title, a.project_id.as_deref(), text, &a.files, &new)?
            }
        };
        self.answers.begin(chat.clone(), id, model, a.effort);
        self.show(&chat)
    }

    fn again(&self, a: Again) -> Result<Value> {
        let _one = self.asking.lock().unwrap_or_else(|e| e.into_inner());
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

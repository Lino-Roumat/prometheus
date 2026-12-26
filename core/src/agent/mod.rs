//! The coding agent: what a model can do in the folder of a project. The rules were agreed with the person
//! this app is made for; ARCHITECTURE.md lists them.

pub mod apps;
mod change;
pub(crate) mod look;
mod open;
pub mod page;
mod place;
mod programs;
mod run;
pub mod runner;
mod secrets;
mod session;
mod show;
pub(crate) mod text;
mod unpack;
pub mod undo;
mod zips;

pub use look::{number, spec, word, ROUNDS};
pub use place::is_secret;
pub use session::Session;
pub(crate) use text::full_difference;

use crate::events::{Event, Tell};
use crate::problem::{Problem, Result};
use crate::store::{Chat, Project, Store};
use crate::tools::Tools;
use apps::Apps;
use place::Folder;
use runner::Runner;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use undo::{Edited, Outcome, Undo};

pub struct Agent {
    store: Arc<Store>,
    undo: Arc<Undo>,
    runner: Option<Arc<dyn Runner>>,
    /// What the person opened with Play.
    pub apps: Arc<Apps>,
    pub zips: zips::Zips,
    /// Prometheus's own data, and what belongs to Windows.
    never: Vec<PathBuf>,
    tell: Tell,
}

impl Agent {
    pub fn new(store: Arc<Store>, data: PathBuf, runner: Option<Arc<dyn Runner>>, tell: Tell) -> Agent {
        let mut never = vec![data.clone()];
        for name in ["SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData"] {
            never.extend(std::env::var_os(name).map(PathBuf::from));
        }
        let never = never.into_iter().filter_map(|p| p.canonicalize().ok()).collect();
        let apps = Arc::new(Apps::new(store.clone(), runner.clone(), tell.clone()));
        Agent { store, undo: Arc::new(Undo::new(data.join("undo"))), runner, apps, zips: zips::Zips(data.join("zips")), never, tell }
    }

    /// The work of one answer in a project with a folder.
    pub fn session(&self, project: &Project) -> Result<Option<Arc<Session>>> {
        let Some(folder) = &project.folder else { return Ok(None) };
        let root = PathBuf::from(folder).canonicalize().map_err(|_| Problem::new("folder_missing").detail(folder))?;
        Ok(Some(Arc::new(Session {
            folder: Folder { root, never: self.never.clone() },
            store: self.store.clone(),
            undo: self.undo.clone(),
            runner: self.runner.clone().filter(|r| r.ready()),
            programs: Default::default(),
            tell: self.tell.clone(),
            state: Default::default(),
        })))
    }

    pub fn tools(&self, session: &Arc<Session>, chat: &Chat) -> Tools {
        let mut tools: Tools = vec![
            Arc::new(look::ListFiles(session.clone())),
            Arc::new(look::ReadFile(session.clone())),
            Arc::new(look::FindText(session.clone())),
            Arc::new(change::EditFile(session.clone())),
            Arc::new(change::WriteFile(session.clone())),
            Arc::new(change::Delete(session.clone())),
            Arc::new(show::ShowApp(session.clone())),
        ];
        let zips = self.zips.of(&self.store, &chat.id, chat.project_id.as_deref().unwrap_or("")).unwrap_or_default();
        if !zips.is_empty() {
            tools.push(Arc::new(unpack::Unpack { session: session.clone(), zips }));
        }
        if session.runner.is_some() {
            let run = Arc::new(run::Run { session: session.clone(), secrets: Default::default() });
            tools.push(run.clone());
            tools.push(Arc::new(run::CheckProgram(run.clone())));
            tools.push(Arc::new(run::StopProgram(run)));
        }
        tools
    }

    /// Checks a folder the person chose, and returns how it is written.
    pub fn check_folder(&self, folder: &Path) -> Result<String> {
        self.undo.check(folder).map(|p| place::plain(&p))
    }

    /// A project was deleted. What was kept outside of the saved data for it goes as well, but never its folder.
    pub async fn deleted(&self, project: &str, folder: Option<String>) -> Result<()> {
        self.apps.close_of(project).await;
        self.zips.tidy(&self.store);
        let (store, undo, tell) = (self.store.clone(), self.undo.clone(), self.tell.clone());
        // copies of a big folder take a while, and nothing waits for it
        tokio::task::spawn_blocking(move || {
            if let Err(problem) = undo.tidy(|| store.copies_in_use()) {
                tell(Event::Problem { problem });
            }
        });
        self.left(folder)
    }

    /// Two projects can share a folder, so it is only left when none has it.
    pub fn left(&self, folder: Option<String>) -> Result<()> {
        if let Some(f) = folder {
            if !self.store.projects()?.iter().any(|p| p.folder.as_ref() == Some(&f)) {
                self.leave(&f);
            }
        }
        Ok(())
    }

    /// The project got another folder, or none.
    fn leave(&self, folder: &str) {
        let Some(runner) = self.runner.clone() else { return };
        let (folder, tell, apps) = (PathBuf::from(folder), self.tell.clone(), self.apps.clone());
        // a big folder takes a while, and nothing waits for it
        tokio::spawn(async move {
            apps.close_all(folder.canonicalize().ok().as_deref()).await;
            let _ = tokio::task::spawn_blocking(move || {
                if let Err(problem) = runner.forget(&folder) {
                    tell(Event::Problem { problem });
                }
            }).await;
        });
    }

    /// Undoes what an answer changed, or brings it back. Answers with what it asks, or how it went.
    pub async fn undo(&self, message: &str, back: bool, edited: Edited) -> Result<Outcome> {
        let copy = self.store.copy_of(message)?;
        let (undo, store) = (self.undo.clone(), self.store.clone());
        let work = tokio::task::spawn_blocking(move || {
            let done = if back { undo.bring_back(&copy.task, edited) } else { undo.undo(&copy.task, edited) }?;
            if matches!(done, Outcome::Done(_)) {
                store.save_changes(&copy.message_id, Some(&json!(undo.summary(&copy.task)?)))?;
            }
            Ok(done)
        });
        work.await.unwrap_or_else(|e| Err(Problem::new("files").detail(e.to_string())))
    }

    /// What an answer changed in one file. Without a `diff` when the file holds no words, or too many.
    pub async fn see(&self, message: &str, path: String) -> Result<Value> {
        let copy = self.store.copy_of(message)?;
        let undo = self.undo.clone();
        let work = tokio::task::spawn_blocking(move || {
            if place::is_secret(&path) {
                return Ok(json!({ "secret": true }));
            }
            Ok(match undo.see(&copy.task, &path)? {
                Some((old, new)) => {
                    let (diff, added, removed) = text::difference(&old, &new);
                    json!({ "diff": diff, "added": added, "removed": removed })
                }
                None => json!({}),
            })
        });
        work.await.unwrap_or_else(|e| Err(Problem::new("files").detail(e.to_string())))
    }

    pub fn to_open(&self, message: &str, path: &str) -> Result<PathBuf> {
        open::place(&self.store, message, path).map(|p| PathBuf::from(place::plain(&p)))
    }

    /// After a crash or a power cut: works out what answers changed that never came to their end.
    pub fn pick_up(&self) {
        self.zips.tidy(&self.store);
        let (store, undo, tell) = (self.store.clone(), self.undo.clone(), self.tell.clone());
        tokio::task::spawn_blocking(move || {
            let done = store.unfinished_changes().and_then(|all| all.into_iter().try_for_each(|c| session::finish(&undo, &store, &c.message_id, &c.task)));
            if let Err(problem) = done {
                tell(Event::Problem { problem });
            }
        });
    }
}

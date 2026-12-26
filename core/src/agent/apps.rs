//! What the agent made and the person opened with Play. It runs inside the fence like every program, but it
//! belongs to the person: it goes on after the answer, until they close it or Prometheus.

use super::programs::Programs;
use super::runner::{Program, Runner, Seen};
use super::secrets::Secrets;
use super::show::{here, is_page, SHOW};
use crate::events::{Event, Tell};
use crate::problem::{Problem, Result};
use crate::store::{Store, StepState};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tokio::net::TcpStream;

/// How long a server may take before it answers.
const ANSWERS_WITHIN: Duration = Duration::from_secs(90);
const FREED_WITHIN: Duration = Duration::from_secs(2);
/// An app that is over sooner was most likely never there.
const SEEN_AT_LEAST: Duration = Duration::from_secs(3);
/// How much of its last words the person and the model get, in letters.
const LAST_WORDS: usize = 3000;
/// What Windows calls it when someone closes a text window.
const CLOSED_BY_HAND: i32 = 0xC000_013A_u32 as i32;

/// What a window has to show. A program makes its own.
#[derive(Clone, Debug, PartialEq)]
pub enum Shows {
    Own,
    /// A page and what it loads from this folder.
    Files { root: PathBuf, page: String },
    /// What a server on this PC gives out.
    Server { port: u16, way: String },
}

/// What a Play button opens.
#[derive(Clone, Debug)]
pub struct Opened {
    pub step: String,
    pub project: String,
    pub name: String,
    pub internet: bool,
    pub shows: Shows,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Now {
    Starting,
    Open,
    Closed,
}

struct One {
    app: Opened,
    root: PathBuf,
    now: Now,
    programs: Arc<Programs>,
}

pub struct Apps {
    store: Arc<Store>,
    runner: Option<Arc<dyn Runner>>,
    tell: Tell,
    all: Mutex<HashMap<String, One>>,
    /// What apps wrote last that ended and were not meant to, until they are opened again.
    troubles: Mutex<HashMap<String, String>>,
}

impl Apps {
    pub fn new(store: Arc<Store>, runner: Option<Arc<dyn Runner>>, tell: Tell) -> Apps {
        Apps { store, runner, tell, all: Mutex::default(), troubles: Mutex::default() }
    }

    fn all(&self) -> MutexGuard<'_, HashMap<String, One>> {
        self.all.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn say(&self, step: &str, now: Now, trouble: Option<String>) {
        let mut troubles = self.troubles.lock().unwrap_or_else(|e| e.into_inner());
        match &trouble {
            Some(t) => troubles.insert(step.into(), t.clone()),
            None => troubles.remove(step),
        };
        drop(troubles);
        (self.tell)(Event::App { step: step.into(), now, trouble });
    }

    /// For a screen that begins.
    pub fn all_now(&self) -> HashMap<String, Value> {
        let troubles = self.troubles.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let closed = troubles.into_iter().map(|(step, trouble)| (step, json!({ "now": Now::Closed, "trouble": trouble })));
        closed.chain(self.all().iter().map(|(step, one)| (step.clone(), json!({ "now": one.now, "trouble": null })))).collect()
    }

    /// What a step offered, as it can be opened now.
    fn find(&self, step: &str) -> Result<(Opened, PathBuf, Option<Program>)> {
        let gone = || Problem::new("app_gone");
        let (message, s) = self.store.step(step).map_err(|_| gone())?;
        let project = self.store.chat(&self.store.message(&message)?.chat_id)?.project_id.ok_or_else(gone)?;
        let root = PathBuf::from(self.store.project(&project)?.folder.ok_or_else(gone)?).canonicalize().map_err(|_| gone())?;
        // a link in the project can lead anywhere
        let inside = |p: &str| root.join(p).canonicalize().ok().filter(|p| p.starts_with(&root)).ok_or_else(gone);
        if s.tool != SHOW || s.state != StepState::Done {
            return Err(gone());
        }
        let word = |name: &str| s.shown[name].as_str().map(String::from);
        let (internet, page) = (s.shown["internet"] == true, word("page"));
        let command = word("command");
        let shows = match &page {
            Some(p) if command.is_none() => {
                let file = inside(p)?;
                if !is_page(p) || !file.is_file() {
                    return Err(gone());
                }
                Shows::Files { root: root.clone(), page: p.clone() }
            }
            Some(p) => here(p).map(|(port, way)| Shows::Server { port, way }).ok_or_else(gone)?,
            None => Shows::Own,
        };
        let seen = if shows != Shows::Own { Seen::No } else if s.shown["typed"] == true { Seen::Typed } else { Seen::Window };
        let folder = inside(s.shown["folder"].as_str().unwrap_or("."))?;
        let program = command.map(|line| Program { line, folder, project: root.clone(), internet, seen });
        let name = word("name").unwrap_or_default();
        Ok((Opened { step: step.into(), project, name, internet, shows }, root, program))
    }

    /// Opens an app. `None` when it was over before there was anything to show, which the screen was told.
    pub async fn play(self: &Arc<Self>, step: &str) -> Result<Option<Opened>> {
        if let Some(one) = self.all().get(step) {
            return Ok((one.now == Now::Open).then(|| one.app.clone()));
        }
        let (app, root, program) = self.find(step)?;
        // an older one of the same name would be in its way
        let same: Vec<String> = self.all().values().filter(|o| o.app.project == app.project && o.app.name == app.name).map(|o| o.app.step.clone()).collect();
        for old in same {
            self.close(&old).await;
        }
        let programs = Arc::<Programs>::default();
        let now = if program.is_some() { Now::Starting } else { Now::Open };
        self.all().insert(step.into(), One { app: app.clone(), root, now, programs: programs.clone() });
        self.say(step, now, None);
        if let Some(program) = program {
            if let Err(p) = self.start(&app, program, programs).await {
                self.end(step, None).await;
                return Err(p);
            }
        }
        let mut all = self.all();
        let Some(one) = all.get_mut(step) else { return Ok(None) };
        if one.now == Now::Starting {
            one.now = Now::Open;
            drop(all);
            self.say(step, Now::Open, None);
        }
        Ok(Some(app))
    }

    async fn start(self: &Arc<Self>, app: &Opened, program: Program, programs: Arc<Programs>) -> Result<()> {
        let runner = self.runner.clone().filter(|r| r.ready()).ok_or_else(|| Problem::new("programs_off"))?;
        if let Shows::Server { port, .. } = app.shows {
            // one that was closed just now may need a moment to go
            let from = Instant::now();
            while answers(port).await && from.elapsed() < FREED_WITHIN {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            if answers(port).await {
                return Err(Problem::new("port_taken").detail(port.to_string()));
            }
        }
        let ready = tokio::task::spawn_blocking(move || runner.command(&program)).await;
        let command = ready.unwrap_or_else(|e| Err(Problem::new("cannot_run").detail(e.to_string())))?;
        // closed while the fence was made ready
        if !self.all().contains_key(&app.step) {
            return Ok(());
        }
        programs.start(command)?;
        let (me, step, begun) = (self.clone(), app.step.clone(), Instant::now());
        let server = app.shows != Shows::Own;
        let watched = programs.clone();
        tokio::spawn(async move {
            let Some((code, words)) = watched.over().await else { return };
            let fine = !server && (code == CLOSED_BY_HAND || (code == 0 && begun.elapsed() >= SEEN_AT_LEAST));
            me.end(&step, (!fine).then_some(words)).await;
        });
        if let Shows::Server { port, .. } = app.shows {
            while !answers(port).await {
                if !self.all().contains_key(&app.step) {
                    return Ok(());
                }
                if begun.elapsed() > ANSWERS_WITHIN {
                    let words = programs.last_words(LAST_WORDS);
                    self.end(&app.step, Some(format!("{words}\nNothing listens on port {port} after {} seconds.", ANSWERS_WITHIN.as_secs()))).await;
                    return Ok(());
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        }
        Ok(())
    }

    /// It is over: closed by the person, or with `trouble`, its last words, when it was not meant to be.
    async fn end(&self, step: &str, trouble: Option<String>) {
        // whoever is second has nothing to do, such as the watcher of an app that was closed here
        let Some(one) = self.all().remove(step) else { return };
        one.programs.stop_all().await;
        let trouble = trouble.map(|t| {
            let secrets = Secrets::default();
            secrets.learn(&one.root);
            secrets.hide(t.trim())
        });
        if let Some(runner) = self.runner.clone() {
            let (root, tell) = (one.root.clone(), self.tell.clone());
            let rests = tokio::task::spawn_blocking(move || {
                if let Err(problem) = runner.rest(&root) {
                    tell(Event::Problem { problem });
                }
            });
            let _ = rests.await;
        }
        self.say(step, Now::Closed, trouble);
    }

    /// Also forgets what went wrong with it.
    pub async fn close(&self, step: &str) {
        self.end(step, None).await;
        if self.troubles.lock().unwrap_or_else(|e| e.into_inner()).contains_key(step) {
            self.say(step, Now::Closed, None);
        }
    }

    pub async fn close_all(&self, of: Option<&Path>) {
        self.close_those(|o| of.is_none_or(|p| o.root == p)).await;
    }

    pub async fn close_of(&self, project: &str) {
        self.close_those(|o| o.app.project == project).await;
    }

    async fn close_those(&self, those: impl Fn(&One) -> bool) {
        let steps: Vec<String> = self.all().iter().filter(|(_, o)| those(o)).map(|(s, _)| s.clone()).collect();
        for step in steps {
            self.close(&step).await;
        }
    }

    /// The apps of a project, the newest first, each as it was offered last.
    pub fn of(&self, project: &str) -> Result<Vec<Value>> {
        let mut known = std::collections::HashSet::new();
        let all = self.store.steps_of(project, SHOW)?;
        Ok(all.into_iter().filter(|(_, s)| known.insert(s.shown["name"].as_str().unwrap_or("").to_lowercase())).map(|(chat, step)| json!({ "chatId": chat, "step": step })).collect())
    }
}

/// Whether anything listens there.
async fn answers(port: u16) -> bool {
    for place in ["127.0.0.1", "::1"] {
        if matches!(tokio::time::timeout(Duration::from_millis(500), TcpStream::connect((place, port))).await, Ok(Ok(_))) {
            return true;
        }
    }
    false
}

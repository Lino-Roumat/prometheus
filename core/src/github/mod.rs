//! Working with a repository on GitHub. The person signs in, chooses which repositories this app may use, and
//! gives one to a project. Its code is then a folder on this PC, where the coding agent works. Reading from
//! GitHub is free; everything that is sent there is asked first, each time.

mod api;
mod bring;
mod bundle;
mod calls;
mod first;
mod folder;
mod keeper;
mod look;
mod manage;
mod merge;
mod pull;
mod say;
mod sign_in;
mod tools;
mod why;
mod wire;

pub use folder::is_name;

use crate::agent::Session;
use crate::events::{Event, Tell};
use crate::problem::{Problem, Result};
use crate::secrets::Secrets;
use crate::store::{Project, Repo, Store, PRIVATE};
use crate::tools::Tools;
use crate::wire::http;
use api::Api;
use bundle::Person;
use folder::Folder;
use serde_json::{json, Value};
use sign_in::{Code, SignIn};
use std::collections::hash_map::{Entry, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::runtime::Handle;
use tokio_util::sync::CancellationToken;
use wire::Door;

/// GitHub turns away requests that don't say what sent them.
const AGENT: &str = "Prometheus";
const MOST_REPOS: usize = 1000;

/// Where GitHub answers, and how this app is known there. Neither of the two names is a secret.
#[derive(Clone, Debug)]
pub struct Site {
    pub web: String,
    pub api: String,
    pub client: String,
    /// Its name in addresses.
    pub app: String,
}

impl Default for Site {
    fn default() -> Self {
        Site { web: "https://github.com".into(), api: "https://api.github.com".into(), client: "Iv23liZfF9ciDVEc5Umm".into(), app: "prometheus-desktop-lino".into() }
    }
}

pub struct GitHub {
    store: Arc<Store>,
    site: Site,
    sign_in: Arc<SignIn>,
    api: Api,
    /// Prometheus's own folder.
    data: PathBuf,
    tell: Tell,
    /// Downloads that are running, by project.
    downloads: Mutex<HashMap<String, CancellationToken>>,
}

fn seen() -> String {
    format!("{PRIVATE}github")
}

/// Like the rest of the app says it, with the name of who did not answer.
fn silent(e: reqwest::Error) -> Problem {
    http::unreachable(e).app("GitHub")
}

/// For work that git does on its own thread.
async fn work<T: Send + 'static>(how: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tokio::task::spawn_blocking(how).await.unwrap_or_else(|e| Err(Problem::new("git_trouble").detail(e.to_string())))
}

impl GitHub {
    pub fn new(store: Arc<Store>, secrets: Arc<dyn Secrets>, site: Site, data: PathBuf, tell: Tell) -> GitHub {
        let sign_in = Arc::new(SignIn::new(site.clone(), secrets));
        GitHub { store, api: Api::new(site.clone(), sign_in.clone()), site, sign_in, data, tell, downloads: Mutex::default() }
    }

    /// Who is connected, and where they choose the repositories.
    pub fn status(&self) -> Result<Value> {
        let who = self.store.setting(&seen())?.filter(|_| self.sign_in.has_key());
        Ok(json!({ "web": self.site.web, "login": who.map(|w| w["login"].clone()), "choose": format!("{}/apps/{}/installations/new", self.site.web, self.site.app) }))
    }

    pub async fn connect(&self) -> Result<Code> {
        self.sign_in.begin().await
    }

    pub async fn wait(&self) -> Result<Value> {
        self.sign_in.wait().await?;
        let me = self.api.get("/user").await?;
        self.store.set_setting(&seen(), &json!({ "login": me["login"], "id": me["id"] }))?;
        self.status()
    }

    pub fn cancel(&self) {
        self.sign_in.cancel();
    }

    pub fn disconnect(&self) -> Result<()> {
        self.sign_in.forget()?;
        self.store.set_setting(&seen(), &Value::Null)
    }

    /// Remembers where the folder of a project is now, and shows it.
    fn keep(&self, project: &str, repo: &Repo) -> Result<()> {
        let project = self.store.set_project_repo(project, Some(repo))?;
        (self.tell)(Event::Project { project });
        Ok(())
    }

    fn person(&self) -> Result<Person> {
        let me = self.store.setting(&seen())?.unwrap_or_default();
        match (me["login"].as_str(), me["id"].as_u64()) {
            (Some(name), Some(id)) => Ok(Person { name: name.into(), id }),
            _ => Err(Problem::new("github_not_connected")),
        }
    }

    /// The repositories the person let this app use, the last changed first.
    pub async fn repos(&self) -> Result<Vec<Value>> {
        let mut out = vec![];
        for i in self.api.list("/user/installations", Some("installations"), MOST_REPOS).await? {
            let path = format!("/user/installations/{}/repositories", i["id"]);
            for r in self.api.list(&path, Some("repositories"), MOST_REPOS).await? {
                out.push(json!({ "name": r["full_name"], "about": r["description"].as_str().unwrap_or(""), "private": r["private"], "archived": r["archived"] == true, "changedAt": r["pushed_at"].as_str().unwrap_or("") }));
            }
        }
        out.sort_by(|a, b| b["changedAt"].as_str().cmp(&a["changedAt"].as_str()));
        Ok(out)
    }

    async fn about(&self, name: &str) -> Result<Repo> {
        if !is_name(name) {
            return Err(Problem::new("bad_request"));
        }
        let r = self.api.get(&format!("/repos/{name}")).await?;
        let word = |key: &str| r[key].as_str().map(String::from).ok_or_else(|| Problem::new("github_trouble"));
        Ok(Repo { name: word("full_name")?, main: word("default_branch")?, private: r["private"] != false, archived: r["archived"] == true, pull: None })
    }

    async fn door(&self, stop: CancellationToken) -> Result<Door> {
        Ok(Door { site: self.site.clone(), key: self.sign_in.key(None).await?, runtime: Handle::current(), stop })
    }

    /// Puts a repository in a new folder inside `parent`, or takes the copy that is already there. `check`
    /// says whether the agent may work in a folder.
    pub async fn download(&self, project: &str, repo: &str, parent: &Path, check: impl Fn(&Path) -> Result<String>) -> Result<(String, Repo)> {
        let repo = self.about(repo).await?;
        let to = parent.join(repo.name.rsplit('/').next().unwrap_or("project"));
        let made = !to.exists();
        if !made && std::fs::read_dir(&to)?.next().is_some() {
            let same = Folder::open(&to, &self.data).ok().and_then(|f| f.origin(&self.site.web)).is_some_and(|o| o.eq_ignore_ascii_case(&repo.name));
            return if same { Ok((check(&to)?, repo)) } else { Err(Problem::new("folder_taken").detail(to.to_string_lossy())) };
        }
        let stop = CancellationToken::new();
        match self.downloads.lock().unwrap().entry(project.into()) {
            Entry::Occupied(_) => return Err(Problem::new("project_busy")),
            Entry::Vacant(v) => drop(v.insert(stop.clone())),
        }
        std::fs::create_dir_all(&to)?;
        let done = match check(&to) {
            Ok(folder) => self.fetch_all(project, &repo, &to, stop).await.map(|_| folder),
            Err(p) => Err(p),
        };
        self.downloads.lock().unwrap().remove(project);
        if done.is_err() {
            // it was empty or not there before, and is again
            let _ = std::fs::remove_dir_all(&to);
            if !made {
                let _ = std::fs::create_dir(&to);
            }
        }
        done.map(|folder| (folder, repo))
    }

    async fn fetch_all(&self, project: &str, repo: &Repo, to: &Path, stop: CancellationToken) -> Result<()> {
        let door = self.door(stop).await?;
        let (project, tell, data, to, repo) = (project.to_string(), self.tell.clone(), self.data.clone(), to.to_path_buf(), repo.clone());
        let share = move |percent| tell(Event::Download { project_id: project.clone(), percent });
        work(move || Folder::download(&to, &data, &repo.name, &repo.main, &door, share)).await
    }

    pub fn stop_download(&self, project: &str) {
        if let Some(stop) = self.downloads.lock().unwrap().get(project) {
            stop.cancel();
        }
    }

    /// The repository a folder already is a copy of.
    pub async fn link(&self, folder: &Path, repo: &str) -> Result<Repo> {
        let found = Folder::open(folder, &self.data)?.origin(&self.site.web);
        if !found.is_some_and(|f| f.eq_ignore_ascii_case(repo)) {
            return Err(Problem::new("github_no_copy"));
        }
        self.about(repo).await
    }

    /// How a project's folder stands: its branch and what was not sent, or the repository it could be linked to.
    pub async fn here(&self, project: &Project) -> Result<Value> {
        let Some(folder) = project.folder.clone() else { return Ok(json!({})) };
        let (data, site, repo) = (self.data.clone(), self.site.web.clone(), project.repo.clone());
        work(move || {
            let copy = Folder::open(Path::new(&folder), &data);
            match repo {
                Some(r) => Ok(json!(copy?.here(&r.main)?)),
                None => Ok(json!({ "found": copy.ok().and_then(|f| f.origin(&site)) })),
            }
        })
        .await
    }

    /// The tools for one answer in a project that has a repository.
    pub fn tools(self: &Arc<Self>, project: &Project, session: &Arc<Session>) -> Tools {
        match &project.repo {
            Some(repo) if self.sign_in.has_key() => tools::all(self, project, repo, session),
            _ => vec![],
        }
    }

    /// The tools for whole repositories, in every chat.
    pub fn keeping(self: &Arc<Self>, place: Option<(&Project, &Arc<Session>)>) -> Tools {
        if self.sign_in.has_key() { keeper::all(self, place) } else { vec![] }
    }
}

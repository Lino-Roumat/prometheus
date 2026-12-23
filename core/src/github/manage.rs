//! Whole repositories: making one, archiving it, and choosing who can see it. Deleting is not possible here.

use super::first::{is_free, join, First};
use super::folder::{broken, is_name, Folder};
use super::look::{cut, text};
use super::{work, GitHub, MOST_REPOS};
use crate::agent::is_secret;
use crate::problem::{Problem, Result};
use crate::store::Repo;
use crate::update;
use git2::Delta;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::runtime::Handle;
use tokio_util::sync::CancellationToken;

/// Looking through old versions for passwords must not keep the person waiting for long.
const PATIENCE: Duration = Duration::from_secs(10);
/// GitHub takes a description of 350 letters, in one line.
const LINE: usize = 340;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Change {
    Archive,
    Unarchive,
    MakePrivate,
    MakePublic,
}

/// What the person has to know before they decide.
#[derive(Serialize, Default)]
pub struct Facts {
    #[serde(skip)]
    pub name: String,
    #[serde(skip)]
    pub url: String,
    pub private: bool,
    pub stars: u64,
    pub forks: u64,
    /// New versions of this app come from here.
    pub ours: bool,
    pub passwords: Option<Passwords>,
}

/// Files that may hold passwords.
#[derive(Serialize, Debug, Default, PartialEq)]
pub struct Passwords {
    pub found: Vec<String>,
    /// Older versions were looked through as well, and all of them.
    pub all: bool,
}

/// A repository that only needs the person's yes.
pub struct New {
    pub name: String,
    pub about: String,
    pub private: bool,
    /// It was made before and is still empty.
    pub there: bool,
    pub first: Option<First>,
    /// The folder that becomes its copy.
    pub folder: Option<PathBuf>,
}

impl GitHub {
    /// "boat" is one of the person's own.
    pub(super) fn full(&self, name: &str) -> Result<String> {
        let name = name.trim().trim_start_matches(&self.site.web).trim_matches('/').trim_end_matches(".git").replace(' ', "-");
        let full = if name.contains('/') { name } else { format!("{}/{name}", self.person()?.name) };
        if !is_name(&full) || full.split('/').next_back().unwrap_or("").len() > 100 {
            return Err(Problem::new("github_name"));
        }
        Ok(full)
    }

    /// GitHub asks the person again when an app wants to do more than before. Until they agree this fails, with
    /// the page where they can.
    async fn may(&self, owner: &str, any: &[&str]) -> Result<()> {
        let all = self.api.list("/user/installations", Some("installations"), MOST_REPOS).await?;
        let Some(here) = all.iter().find(|i| text(&i["account"], "login").eq_ignore_ascii_case(owner)) else { return Ok(()) };
        let missing = here["permissions"].as_object().is_some_and(|p| !p.iter().any(|(key, v)| *v == "write" && any.iter().any(|a| key.contains(a))));
        if missing { Err(self.ask_for_more(text(here, "html_url"))) } else { Ok(()) }
    }

    fn ask_for_more(&self, page: &str) -> Problem {
        let page = if page.is_empty() { format!("{}/settings/installations", self.site.web) } else { page.into() };
        Problem::new("github_permission").detail(page)
    }

    /// Looks at a repository before it is changed. `folder` is a copy of it, when there is one.
    pub async fn look_at_change(&self, name: &str, change: Change, folder: Option<PathBuf>) -> Result<Facts> {
        let r = self.api.get(&format!("/repos/{name}")).await?;
        let (name, private, archived) = (text(&r, "full_name").to_string(), r["private"] != false, r["archived"] == true);
        if r["permissions"]["admin"] == false {
            return Err(Problem::new("github_not_yours").detail(name));
        }
        if is_so(change, private, archived) {
            return Err(Problem::new("github_same").detail(name));
        }
        if archived && change != Change::Unarchive {
            return Err(Problem::new("github_archived").detail(name));
        }
        self.may(name.split('/').next().unwrap_or(""), &["administration"]).await?;
        let passwords = if change == Change::MakePublic { Some(self.passwords(&name, text(&r, "default_branch"), folder).await?) } else { None };
        let count = |key: &str| r[key].as_u64().unwrap_or(0);
        Ok(Facts { url: text(&r, "html_url").into(), private, stars: count("stargazers_count"), forks: count("forks_count"), ours: update::comes_from(&name), passwords, name })
    }

    async fn passwords(&self, name: &str, main: &str, folder: Option<PathBuf>) -> Result<Passwords> {
        if let Some(at) = folder {
            let (data, door, repo) = (self.data.clone(), self.door(CancellationToken::new()).await?, name.to_string());
            let looked = work(move || {
                let f = Folder::open(&at, &data)?;
                f.fetch(&repo, &door, |_| {})?;
                f.passwords()
            });
            // when the copy is broken, GitHub still knows the newest version
            if let Ok(p) = looked.await {
                return Ok(p);
            }
        }
        match self.api.get(&format!("/repos/{name}/git/trees/{main}?recursive=1")).await {
            Ok(tree) => {
                let paths = tree["tree"].as_array().into_iter().flatten().map(|f| text(f, "path"));
                Ok(Passwords { found: paths.filter(|p| is_secret(p)).map(String::from).collect(), all: false })
            }
            // nothing is in it yet
            Err(p) if ["github_missing", "github_refused"].contains(&p.code.as_str()) => Ok(Passwords::default()),
            Err(p) => Err(p),
        }
    }

    pub async fn change(&self, name: &str, change: Change) -> Result<()> {
        let body = match change {
            Change::Archive | Change::Unarchive => json!({ "archived": change == Change::Archive }),
            Change::MakePrivate | Change::MakePublic => json!({ "private": change == Change::MakePrivate }),
        };
        let path = format!("/repos/{name}");
        let done = self.api.patch(&path, &body).await;
        // an answer can get lost on its way, so what GitHub has now decides
        let now = match &done {
            Ok(now) => now.clone(),
            Err(_) => self.api.get(&path).await.unwrap_or_default(),
        };
        if !now.is_object() || !is_so(change, now["private"] != false, now["archived"] == true) {
            return Err(match done {
                Err(p) if p.code == "github_not_allowed" => self.ask_for_more(""),
                Err(p) => p,
                Ok(_) => Problem::new("github_trouble"),
            });
        }
        for p in self.store.projects()? {
            if let Some(repo) = p.repo.filter(|r| r.name.eq_ignore_ascii_case(name)) {
                self.keep(&p.id, &Repo { private: now["private"] != false, archived: now["archived"] == true, ..repo })?;
            }
        }
        Ok(())
    }

    /// The folder if it can become a copy of a new repository, and what is in it.
    async fn first(&self, folder: Option<PathBuf>) -> Result<(Option<PathBuf>, Option<First>)> {
        let data = self.data.clone();
        let (folder, first) = work(move || match folder.filter(|f| is_free(f, &data)) {
            Some(f) => First::new(&f, &data).map(|first| (Some(f), Some(first).filter(|x| !x.files.is_empty()))),
            None => Ok((None, None)),
        })
        .await?;
        match first.iter().flat_map(|f| &f.files).find(|f| f.path.contains(".github/workflows/")) {
            Some(f) => Err(Problem::new("github_workflow").detail(&f.path)),
            None => Ok((folder, first)),
        }
    }

    /// What the person sees before they make a repository themselves.
    pub async fn first_look(&self, folder: Option<PathBuf>) -> Result<Value> {
        let (folder, first) = self.first(folder).await?;
        let (files, kept) = first.as_ref().map_or((&[][..], &[][..]), |f| (&f.files, &f.kept));
        Ok(json!({ "joins": folder.is_some(), "files": files, "kept": kept, "mark": first.as_ref().map(|f| f.mark()) }))
    }

    /// Works out what a new repository would hold. Changes nothing. `folder` is that of a project without one.
    pub async fn prepare_new(&self, name: &str, about: &str, private: bool, folder: Option<PathBuf>) -> Result<New> {
        let name = self.full(name)?;
        let owner = self.person()?.name;
        if !name.to_lowercase().starts_with(&format!("{}/", owner.to_lowercase())) {
            return Err(Problem::new("github_name_own").detail(owner));
        }
        self.may(&owner, &["administration", "creation"]).await?;
        let (folder, first) = self.first(folder).await?;
        let there = match self.api.get(&format!("/repos/{name}")).await {
            Err(p) if p.code == "github_missing" => None,
            Err(p) => return Err(p),
            Ok(r) if first.is_some() && self.api.get(&format!("/repos/{name}/branches")).await? == json!([]) => Some(r),
            Ok(_) => return Err(Problem::new("github_name_taken").detail(name)),
        };
        let private = there.as_ref().map_or(private, |r| r["private"] != false);
        Ok(New { name, about: cut(&about.split_whitespace().collect::<Vec<_>>().join(" "), LINE), private, there: there.is_some(), first, folder })
    }

    /// Makes it, puts the project in it, and connects the two. Runs to its end once begun.
    pub fn make(&self, new: New, project: Option<&str>, runtime: &Handle) -> Result<(Repo, String)> {
        let short = new.name.split('/').next_back().unwrap_or("");
        let mut repo = Repo { name: new.name.clone(), main: "main".into(), private: new.private, archived: false, pull: None };
        if !new.there {
            let body = json!({ "name": short, "description": new.about, "private": new.private, "auto_init": new.first.is_none() });
            let made = match runtime.block_on(self.api.post("/user/repos", &body)) {
                Ok(made) => made,
                Err(p) => match p.code.as_str() {
                    "github_not_allowed" => return Err(self.ask_for_more("")),
                    "github_refused" if p.detail.as_ref().is_some_and(|d| d.contains("already exists")) => return Err(Problem::new("github_name_taken").detail(&new.name)),
                    "github_refused" => return Err(p),
                    // perhaps only the answer got lost: nothing had this name before
                    _ => runtime.block_on(self.api.get(&format!("/repos/{}", new.name))).map_err(|_| p)?,
                },
            };
            repo.name = made["full_name"].as_str().unwrap_or(&new.name).into();
            repo.main = made["default_branch"].as_str().unwrap_or("main").into();
        }
        let url = format!("{}/{}", self.site.web, repo.name);
        let inside = |code: &'static str| move |p: Problem| Problem { code: code.into(), detail: p.detail.or(Some(p.code)), app: None };
        let door = runtime.block_on(self.door(CancellationToken::new())).map_err(inside("github_made_empty"))?;
        if let Some(first) = &new.first {
            let who = self.person()?;
            first.send(&repo.name, &repo.main, &who, &door).map_err(inside("github_made_empty"))?;
        }
        if let (Some(at), Some(project)) = (&new.folder, project) {
            join(at, &self.data, &self.site.web, &repo.name, &repo.main, &door).map_err(inside("github_made"))?;
            self.keep(project, &repo)?;
        }
        Ok((repo, url))
    }
}

fn is_so(change: Change, private: bool, archived: bool) -> bool {
    match change {
        Change::Archive => archived,
        Change::Unarchive => !archived,
        Change::MakePrivate => private,
        Change::MakePublic => !private,
    }
}

impl Folder {
    /// Files that may hold passwords, in any version GitHub has. They stay in a repository after they are deleted.
    fn passwords(&self) -> Result<Passwords> {
        let git = &self.git;
        let mut walk = git.revwalk().map_err(broken)?;
        walk.push_glob("refs/remotes/origin/*").map_err(broken)?;
        let (begun, mut found) = (Instant::now(), BTreeSet::new());
        for id in walk {
            if begun.elapsed() > PATIENCE {
                return Ok(Passwords { found: found.into_iter().collect(), all: false });
            }
            let now = id.and_then(|id| git.find_commit(id)).map_err(broken)?;
            let before = now.parent(0).ok().and_then(|p| p.tree().ok());
            let diff = git.diff_tree_to_tree(before.as_ref(), Some(&now.tree().map_err(broken)?), None).map_err(broken)?;
            let paths = diff.deltas().filter(|d| d.status() != Delta::Deleted).filter_map(|d| d.new_file().path().map(Path::to_path_buf));
            found.extend(paths.map(|p| p.to_string_lossy().replace('\\', "/")).filter(|p| is_secret(p)));
        }
        Ok(Passwords { found: found.into_iter().collect(), all: true })
    }
}

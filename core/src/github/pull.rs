//! Sending what changed in a project as a pull request, or adding it to the one the folder is on.

use super::bring::parts;
use super::bundle::{branch_name, Bundle, OURS};
use super::folder::Folder;
use super::{work, GitHub};
use crate::problem::{Problem, Result};
use crate::store::{Project, Pull, Repo};
use serde_json::{json, Value};
use std::path::PathBuf;
use tokio::runtime::Handle;
use tokio_util::sync::CancellationToken;

/// A pull request that only needs the person's yes.
pub struct Ready {
    pub repo: Repo,
    pub bundle: Bundle,
    /// The one it is added to.
    pub adds: Option<Pull>,
    branch: Option<String>,
    folder: PathBuf,
}

/// What came of it.
pub struct Sent {
    pub pull: Pull,
    pub url: String,
}

pub fn of(p: &Value) -> Option<Pull> {
    Some(Pull { number: p["number"].as_u64()?, branch: p["head"]["ref"].as_str()?.into(), title: p["title"].as_str().unwrap_or("").into() })
}

impl GitHub {
    /// The newest pull request made from a branch, and whether it is "open", "merged" or "closed".
    pub async fn pull_of(&self, repo: &Repo, branch: Option<&str>) -> Result<Option<(Pull, &'static str)>> {
        let Some(branch) = branch.filter(|b| *b != repo.main) else { return Ok(None) };
        let owner = repo.name.split('/').next().unwrap_or("");
        let head: String = url::form_urlencoded::byte_serialize(format!("{owner}:{branch}").as_bytes()).collect();
        let all = self.api.list(&format!("/repos/{}/pulls?head={head}&state=all", repo.name), None, 10).await?;
        let state = |p: &Value| if p["state"] == "open" { "open" } else if p["merged_at"].is_string() { "merged" } else { "closed" };
        let best = all.iter().find(|p| p["state"] == "open").or(all.first());
        Ok(best.and_then(|p| Some((of(p)?, state(p)))))
    }

    /// Works out what would be sent, and where. Changes nothing on GitHub.
    pub async fn prepare(&self, project: &Project) -> Result<Ready> {
        let (repo, folder) = parts(project)?;
        let repo = Repo { pull: repo.pull, ..self.about(&repo.name).await? };
        if repo.archived {
            return Err(Problem::new("github_archived").detail(repo.name));
        }
        let (data, at) = (self.data.clone(), folder.clone());
        let branch = work(move || Ok(Folder::open(&at, &data)?.branch())).await?;
        let adds = match self.pull_of(&repo, branch.as_deref()).await? {
            Some((p, "open")) => Some(p),
            Some((p, how)) => return Err(Problem::new(if how == "merged" { "github_merged" } else { "github_closed" }).detail(p.number.to_string())),
            None => None,
        };
        let to = adds.as_ref().map(|p| p.branch.clone());
        let (data, at, name, main, door) = (self.data.clone(), folder.clone(), repo.name.clone(), repo.main.clone(), self.door(CancellationToken::new()).await?);
        let original = branch.clone();
        let bundle = work(move || {
            let f = Folder::open(&at, &data)?;
            // what is new there decides what has to be sent
            f.fetch(&name, &door, |_| {})?;
            let bundle = f.bundle(&main, to.as_deref())?;
            if f.branch() != original || to.as_ref().is_some_and(|target| Some(target) != original.as_ref()) {
                return Err(Problem::new("github_changed"));
            }
            // Begun before and not finished. Any other branch gets nothing without a pull request the person
            // knows, and the name of one that is only here is no reason to use it.
            let again = f.branch().filter(|b| b.starts_with(OURS) && f.there(b).is_some());
            Ok((bundle, to.or(again)))
        });
        let (bundle, branch) = bundle.await?;
        if let Some(f) = bundle.files.iter().find(|f| f.path.contains(".github/workflows/")) {
            return Err(Problem::new("github_workflow").detail(&f.path));
        }
        Ok(Ready { repo, bundle, adds, branch, folder })
    }

    /// Sends it. Runs to its end once begun: half a pull request is worse than one more.
    pub fn send(&self, project: &str, r: Ready, title: &str, about: &str, runtime: &Handle) -> Result<Sent> {
        let door = runtime.block_on(self.door(CancellationToken::new()))?;
        let f = Folder::open(&r.folder, &self.data)?;
        let branch = r.branch.unwrap_or_else(|| branch_name(title, |n| f.has_branch(n)));
        let message = if about.is_empty() { title.to_string() } else { format!("{title}\n\n{about}") };
        f.send(&r.bundle, &r.repo, &branch, &message, &self.person()?, &door)?;
        let p = match r.adds {
            Some(p) => json!({ "number": p.number, "title": p.title, "head": { "ref": p.branch }, "html_url": format!("{}/{}/pull/{}", self.site.web, r.repo.name, p.number) }),
            None => {
                let body = json!({ "title": title, "body": about, "head": branch, "base": r.repo.main });
                runtime.block_on(self.api.post(&format!("/repos/{}/pulls", r.repo.name), &body)).map_err(|p| Problem { code: "github_half".into(), detail: p.detail.or(Some(p.code)), app: None })?
            }
        };
        let pull = of(&p).ok_or_else(|| Problem::new("github_trouble"))?;
        self.keep(project, &Repo { pull: Some(pull.clone()), ..r.repo })?;
        Ok(Sent { pull, url: p["html_url"].as_str().unwrap_or("").into() })
    }
}

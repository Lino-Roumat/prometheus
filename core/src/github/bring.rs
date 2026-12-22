//! Bringing the newest version from GitHub into the folder of a project.

use super::folder::Folder;
use super::{pull, work, GitHub};
use crate::problem::{Problem, Result};
use crate::store::{Project, Pull, Repo};
use std::path::PathBuf;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, PartialEq)]
pub enum To {
    /// The pull request the folder is on, as long as it is open. The main version otherwise.
    Stay,
    Main,
    Pull(u64),
}

/// Where the folder is now.
#[derive(Debug, Clone)]
pub struct Brought {
    pub repo: Repo,
    /// How many files are different from before.
    pub files: usize,
    /// The pull request it was on, when that is over: "merged" or "closed".
    pub over: Option<(u64, &'static str)>,
    /// The last things that were done in this version, the newest first.
    pub news: Vec<String>,
}

impl GitHub {
    pub async fn latest(&self, project: &Project, to: To) -> Result<Brought> {
        let (repo, folder) = parts(project)?;
        // its name or main branch may have changed on GitHub
        let now = self.about(&repo.name).await?;
        let data = self.data.clone();
        let at = folder.clone();
        let branch = work(move || Ok(Folder::open(&at, &data)?.branch())).await?;
        let mut over = None;
        let pull = match to {
            To::Main => None,
            To::Pull(n) => {
                let p = self.api.get(&format!("/repos/{}/pulls/{n}", now.name)).await?;
                if p["head"]["repo"]["full_name"].as_str() != Some(now.name.as_str()) {
                    return Err(Problem::new("github_foreign"));
                }
                if p["state"] != "open" {
                    return Err(Problem::new("github_over").detail(n.to_string()));
                }
                pull::of(&p)
            }
            To::Stay => match self.pull_of(&now, branch.as_deref()).await? {
                Some((p, "open")) => Some(p),
                Some((p, how)) => {
                    over = Some((p.number, how));
                    None
                }
                None => None,
            },
        };
        let to = pull.as_ref().map_or(now.main.clone(), |p| p.branch.clone());
        let (data, name, door) = (self.data.clone(), now.name.clone(), self.door(CancellationToken::new()).await?);
        let (files, news) = work(move || {
            let f = Folder::open(&folder, &data)?;
            f.fetch(&name, &door, |_| {})?;
            Ok((f.latest(&to)?, f.news(5)))
        })
        .await?;
        let repo = Repo { pull, ..now };
        self.store.set_project_repo(&project.id, Some(&repo))?;
        Ok(Brought { repo, files, over, news })
    }
}

pub fn parts(project: &Project) -> Result<(Repo, PathBuf)> {
    match (&project.repo, &project.folder) {
        (Some(r), Some(f)) => Ok((r.clone(), f.into())),
        _ => Err(Problem::new("github_no_copy")),
    }
}

/// The pull request the folder is known to be on.
pub fn on<'a>(repo: &'a Repo, branch: Option<&str>) -> Option<&'a Pull> {
    repo.pull.as_ref().filter(|p| Some(p.branch.as_str()) == branch)
}

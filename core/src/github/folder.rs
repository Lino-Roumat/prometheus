//! A project's folder that is a copy of a repository. Programs of the coding agent can write in it, so what
//! its own git settings say is not believed: see `trusted`.

use super::wire::{address, Door};
use crate::agent::is_secret;
use crate::problem::{Problem, Result};
use git2::build::CheckoutBuilder;
use git2::{AutotagOption, BranchType, Config, ConfigLevel, ErrorCode, FetchOptions, FetchPrune, Oid, RemoteCallbacks, Repository, RepositoryInitOptions, RepositoryState, StatusOptions};
use serde::Serialize;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex, Once};

pub struct Folder {
    pub git: Repository,
}

/// Where the folder is.
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Here {
    /// None in the rare case that the folder holds an old moment and no branch.
    pub branch: Option<String>,
    /// Files that differ from the last thing saved in git, without those that are never sent.
    pub changed: usize,
    /// How often something was saved in git that GitHub does not have, as far as is known here.
    pub unsent: usize,
}

pub fn broken(e: git2::Error) -> Problem {
    let code = match e.code() {
        ErrorCode::NotFound => "github_no_copy",
        ErrorCode::Locked => "folder_locked",
        _ => "git_trouble",
    };
    Problem::new(code).detail(e.message())
}

/// The person's own git settings, and what Windows needs. Never those in the project: a program could point
/// them at files outside of it.
pub(super) fn trusted(data: &Path) -> Result<Config> {
    let own = data.join("git.conf");
    let windows = if cfg!(windows) { "\tfilemode = false\n\tsymlinks = false\n\tignorecase = true\n\tlongpaths = true\n" } else { "" };
    let words = format!("[core]\n{windows}");
    if fs::read_to_string(&own).ok().as_ref() != Some(&words) {
        fs::create_dir_all(data)?;
        fs::write(&own, words)?;
    }
    let mut all = Config::open_default().map_err(broken)?;
    all.add_file(&own, ConfigLevel::App, true).map_err(broken)?;
    Ok(all)
}

/// The coding agent's programs run under an account of their own, so what they make in a project is not the
/// person's. Git would refuse it because of its settings, and those are not believed here anyway.
fn any_owner() {
    static ONCE: Once = Once::new();
    // SAFETY: said once, before the first folder is opened, and nothing else in the app uses git
    ONCE.call_once(|| drop(unsafe { git2::opts::set_verify_owner_validation(false) }));
}

/// "https://github.com/lino/boat.git" and "git@github.com:lino/boat" are lino/boat.
fn name_in(url: &str, site: &str) -> Option<String> {
    let host = site.split_once("://").map_or(site, |(_, h)| h);
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let rest = rest.rsplit_once('@').map_or(rest, |(_, r)| r);
    let path = rest.strip_prefix(host)?.strip_prefix(['/', ':'])?;
    let path = path.trim_end_matches('/').trim_end_matches(".git");
    is_name(path).then(|| path.to_string())
}

/// "lino/boat", and nothing that would mean another address.
pub fn is_name(name: &str) -> bool {
    let part = |p: &str| !p.is_empty() && p != "." && p != ".." && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    name.split_once('/').is_some_and(|(a, b)| part(a) && part(b))
}

impl Folder {
    pub fn open(at: &Path, data: &Path) -> Result<Folder> {
        let no_copy = || Problem::new("github_no_copy");
        let real = |p: &Path| fs::canonicalize(p).map_err(|_| no_copy());
        let inside = real(at)?.join(".git");
        // a link in its place could lead anywhere
        let parts = [inside.clone(), inside.join("objects"), inside.join("refs")];
        if !parts.iter().all(|p| real(p).is_ok_and(|r| r == *p)) {
            return Err(no_copy());
        }
        any_owner();
        let git = Repository::open(at).map_err(broken)?;
        let own = |p: Option<&Path>, is: &Path| p.and_then(|p| fs::canonicalize(p).ok()).is_some_and(|p| p == is);
        if !own(git.workdir(), &real(at)?) || !own(Some(git.path()), &inside) || !own(Some(git.commondir()), &inside) {
            return Err(no_copy());
        }
        git.set_config(&trusted(data)?).map_err(broken)?;
        Ok(Folder { git })
    }

    /// The repository on GitHub this folder says it is a copy of.
    pub fn origin(&self, site: &str) -> Option<String> {
        let own = Config::open(&self.git.path().join("config")).ok()?;
        let url = own.get_string("remote.origin.url").ok()?;
        name_in(&url, site)
    }

    /// Fills an empty folder with everything in a repository.
    pub fn download(to: &Path, data: &Path, repo: &str, main: &str, door: &Door, tell: impl Fn(usize) + Send + 'static) -> Result<()> {
        let mut how = RepositoryInitOptions::new();
        how.external_template(false);
        how.initial_head(main).and_then(|h| h.origin_url(&format!("{}/{repo}.git", door.site.web))).map_err(broken)?;
        let git = Repository::init_opts(to, &how).map_err(broken)?;
        git.set_config(&trusted(data)?).map_err(broken)?;
        let folder = Folder { git };
        folder.fetch(repo, door, tell)?;
        let tip = folder.there(main).ok_or_else(|| Problem::new("github_empty"))?;
        folder.go(main, tip)
    }

    /// Gets everything new from GitHub. Changes no file of the project.
    pub fn fetch(&self, repo: &str, door: &Door, tell: impl Fn(usize) + Send + 'static) -> Result<()> {
        let mut from = self.git.remote_anonymous(&address(repo)).map_err(broken)?;
        let (stop, last) = (door.stop.clone(), Mutex::new(usize::MAX));
        let mut calls = RemoteCallbacks::new();
        calls.transfer_progress(move |p| {
            // unpacking takes about as long as receiving
            let part = |n: usize| n * 50 / p.total_objects().max(1);
            let percent = part(p.received_objects()) + part(p.indexed_objects());
            if std::mem::replace(&mut *last.lock().unwrap(), percent) != percent {
                tell(percent);
            }
            !stop.is_cancelled()
        });
        let mut how = FetchOptions::new();
        how.remote_callbacks(calls).download_tags(AutotagOption::Auto).update_fetchhead(false).prune(FetchPrune::On);
        door.open(|| from.fetch(&["+refs/heads/*:refs/remotes/origin/*"], Some(&mut how), None))
    }

    pub fn here(&self, main: &str) -> Result<Here> {
        let branch = self.branch();
        let mut what = StatusOptions::new();
        // nothing is written down, or undo would think the person changed something
        what.include_untracked(true).recurse_untracked_dirs(true).exclude_submodules(true).update_index(false);
        // new files with passwords are never sent, so they are not waiting for it either
        let waits = |s: &git2::StatusEntry| !s.status().is_wt_new() || !s.path().is_ok_and(is_secret);
        let changed = self.git.statuses(Some(&mut what)).map_err(broken)?.iter().filter(waits).count();
        let head = self.at("HEAD");
        let there = branch.as_deref().and_then(|b| self.there(b)).or_else(|| self.there(main));
        let unsent = head.zip(there).and_then(|(h, t)| self.git.graph_ahead_behind(h, t).ok()).map_or(0, |(ahead, _)| ahead);
        Ok(Here { branch, changed, unsent })
    }

    pub fn branch(&self) -> Option<String> {
        let name = self.git.find_reference("HEAD").ok()?.symbolic_target().ok()??.to_string();
        name.strip_prefix("refs/heads/").map(String::from)
    }

    fn at(&self, name: &str) -> Option<Oid> {
        self.git.refname_to_id(name).ok()
    }
    /// The last thing saved in a branch on this PC.
    pub fn mine(&self, branch: &str) -> Option<Oid> {
        self.at(&format!("refs/heads/{branch}"))
    }
    /// The last thing in a branch on GitHub, as far as is known here.
    pub fn there(&self, branch: &str) -> Option<Oid> {
        self.at(&format!("refs/remotes/origin/{branch}"))
    }

    /// Something git began here is not finished, such as bringing two versions together.
    pub fn check_calm(&self) -> Result<()> {
        let index = self.git.index().map_err(broken)?;
        if self.git.state() != RepositoryState::Clean || index.has_conflicts() {
            return Err(Problem::new("folder_unfinished"));
        }
        Ok(())
    }

    /// Brings the folder to the newest version of a branch. Changes that were not sent stay as they are, and
    /// when they are in the way nothing happens. Answers with how many files are different now.
    pub fn latest(&self, branch: &str) -> Result<usize> {
        self.check_calm()?;
        let there = self.there(branch).ok_or_else(|| Problem::new("github_missing"))?;
        let to = match self.mine(branch) {
            None => there,
            Some(mine) => match self.git.graph_ahead_behind(mine, there).map_err(broken)? {
                (0, _) => there,
                // saved here and never sent, and nothing new on GitHub
                (_, 0) => mine,
                // sent and merged since, so GitHub's version has it under another name
                _ if self.adds_nothing(mine, there) => {
                    self.put_by(mine)?;
                    there
                }
                _ => return Err(Problem::new("folder_apart").detail(branch)),
            },
        };
        let before = self.git.head().ok().and_then(|h| h.peel_to_tree().ok());
        self.go(branch, to)?;
        let after = self.git.find_commit(to).and_then(|c| c.tree()).map_err(broken)?;
        let new = self.git.diff_tree_to_tree(before.as_ref(), Some(&after), None).map_err(broken)?;
        Ok(new.deltas().len())
    }

    /// Whether putting a version from this PC together with GitHub's would change nothing in GitHub's.
    fn adds_nothing(&self, mine: Oid, there: Oid) -> bool {
        let both = || -> std::result::Result<bool, git2::Error> {
            let (mine, there) = (self.git.find_commit(mine)?, self.git.find_commit(there)?);
            let mut together = self.git.merge_commits(&mine, &there, None)?;
            Ok(!together.has_conflicts() && together.write_tree_to(&self.git)? == there.tree_id())
        };
        both().unwrap_or(false)
    }

    /// Keeps a version that no branch leads to any more, so that git never throws it away.
    pub(super) fn put_by(&self, version: Oid) -> Result<()> {
        self.git.reference(&format!("refs/prometheus/saved/{version}"), version, true, "Prometheus").map_err(broken)?;
        Ok(())
    }

    fn go(&self, branch: &str, to: Oid) -> Result<()> {
        let version = self.git.find_commit(to).map_err(broken)?;
        let clashes = Arc::new(Mutex::new(vec![]));
        let seen = clashes.clone();
        let mut how = CheckoutBuilder::new();
        how.safe().recreate_missing(self.git.head().is_err());
        how.notify_on(git2::CheckoutNotificationType::CONFLICT).notify(move |_, path, _, _, _| {
            seen.lock().unwrap().extend(path.map(|p| p.to_string_lossy().replace('\\', "/")));
            true
        });
        if let Err(e) = self.git.checkout_tree(version.as_object(), Some(&mut how)) {
            let clashes = clashes.lock().unwrap();
            return Err(if clashes.is_empty() { broken(e) } else { Problem::new("folder_clash").detail(clashes.join(", ")) });
        }
        self.settle(branch, to)
    }

    /// Says that the folder is on this branch now.
    pub fn settle(&self, branch: &str, to: Oid) -> Result<()> {
        let name = format!("refs/heads/{branch}");
        self.git.reference(&name, to, true, "Prometheus").map_err(broken)?;
        self.track(branch)
    }

    pub(super) fn track(&self, branch: &str) -> Result<()> {
        let name = format!("refs/heads/{branch}");
        self.git.set_head(&name).map_err(broken)?;
        // so that git itself, and other programs, know what belongs together
        if let Ok(mut own) = Config::open(&self.git.path().join("config")) {
            let _ = own.set_str(&format!("branch.{branch}.remote"), "origin");
            let _ = own.set_str(&format!("branch.{branch}.merge"), &name);
        }
        Ok(())
    }

    /// Branches on GitHub, as far as is known here.
    pub fn has_branch(&self, name: &str) -> bool {
        self.there(name).is_some() || self.git.find_branch(name, BranchType::Local).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_addresses_of_the_site_name_a_repository() {
        let name = |url: &str| name_in(url, "https://github.com");
        for url in ["https://github.com/lino/boat.git", "https://github.com/lino/boat", "git@github.com:lino/boat.git", "ssh://git@github.com/lino/boat", "https://me:pw@github.com/lino/boat/"] {
            assert_eq!(name(url).as_deref(), Some("lino/boat"), "{url}");
        }
        for url in ["https://github.com.evil.org/lino/boat", "https://evil.org/github.com/lino/boat", "https://github.com/lino", "https://github.com/lino/../boat", "https://github.com/lino/boat/x", "https://github.com/lino/b?x=1", "file:///c:/x"] {
            assert_eq!(name(url), None, "{url}");
        }
    }
}

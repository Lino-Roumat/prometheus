//! What would be sent to GitHub, worked out before the person is asked, so that exactly what they saw is
//! what goes.

use super::folder::{broken, Folder};
use super::wire::{address, Door};
use crate::agent::{is_secret, difference};
use crate::problem::{Problem, Result};
use crate::store::Repo;
use git2::{Delta, DiffFindOptions, IndexAddOption, Oid, PushOptions, RemoteCallbacks, Signature};
use serde::Serialize;
use std::cell::RefCell;
use std::path::Path;

/// More than this and something was built or downloaded into the project that git was not told to ignore.
const MOST: usize = 1000;
/// What the names of branches made here begin with.
pub const OURS: &str = "prometheus/";
/// Longer than this no one reads in a question. In letters, for all files together.
const SHOWN: usize = 60_000;

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct One {
    pub kind: &'static str,
    pub path: String,
    pub added: usize,
    pub removed: usize,
    /// None when it holds no words, may hold passwords, or is too long to show.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diff: Option<String>,
    pub secret: bool,
}

/// Ready to be sent.
pub struct Bundle {
    pub files: Vec<One>,
    /// New files that may hold passwords. They are never sent.
    pub kept: Vec<String>,
    tree: Oid,
    /// What GitHub has already, and this comes after.
    after: Vec<Oid>,
    /// What the folder was on then.
    head: Oid,
}

/// Who it is from, as GitHub knows them. Their real address stays private.
pub struct Person {
    pub name: String,
    pub id: u64,
}

impl Folder {
    /// Everything in the folder that the main version on GitHub does not have, or the branch of the pull
    /// request it `adds` to.
    pub fn bundle(&self, main: &str, adds: Option<&str>) -> Result<Bundle> {
        self.check_calm()?;
        let git = &self.git;
        let head = git.head().and_then(|h| h.peel_to_commit()).map_err(broken)?;
        let there = self.there(adds.unwrap_or(main)).ok_or_else(|| Problem::new("github_missing"))?;
        let from = git.merge_base(head.id(), there).map_err(broken)?;
        if let Some(branch) = adds.filter(|_| from != there) {
            return Err(Problem::new("folder_behind").detail(branch));
        }
        // What was saved in git on this PC in between is not sent as it is: it may hold what is gone again by
        // now, and the person would not see that. So one new version comes after what GitHub has already: the
        // branch, and the part of the main version that was brought into it.
        let branch = self.branch().and_then(|b| self.there(&b)).filter(|t| self.holds(head.id(), *t));
        let part = self.there(main).and_then(|m| git.merge_base(head.id(), m).ok());
        let after = match (branch, part) {
            (Some(b), Some(m)) if self.holds(b, m) => vec![b],
            (Some(b), Some(m)) if !self.holds(m, b) => vec![b, m],
            (_, Some(m)) => vec![m],
            (b, None) => b.into_iter().collect(),
        };

        let mut index = git.index().map_err(broken)?;
        index.read(true).map_err(broken)?;
        let old = after.iter().map(|id| git.find_commit(*id)?.tree()).collect::<std::result::Result<Vec<_>, _>>().map_err(broken)?;
        let known = |p: &Path| old.iter().any(|t| t.get_path(p).is_ok());
        let kept = RefCell::new(vec![]);
        let mut choose = |p: &Path, _: &[u8]| {
            let name = p.to_string_lossy().replace('\\', "/");
            if known(p) || !is_secret(&name) {
                return 0;
            }
            kept.borrow_mut().push(name);
            1
        };
        index.add_all(["*"], IndexAddOption::DEFAULT, Some(&mut choose)).map_err(broken)?;
        // another repository inside this one would be sent as an empty name, and secrets may have been added by hand
        let odd: Vec<_> = index.iter().filter(|e| {
            let path = String::from_utf8_lossy(&e.path).into_owned();
            (e.mode == 0o160000 || is_secret(&path)) && !known(Path::new(&path))
        }).collect();
        for e in odd {
            let path = String::from_utf8_lossy(&e.path).into_owned();
            index.remove_path(Path::new(&path)).map_err(broken)?;
            if e.mode != 0o160000 {
                kept.borrow_mut().push(path);
            }
        }
        let tree = index.write_tree().map_err(broken)?;
        let files = self.files(from, tree)?;
        let mut kept = kept.into_inner();
        kept.sort();
        kept.dedup();
        Ok(Bundle { files, kept, tree, after, head: head.id() })
    }

    /// Whether everything of an older version is in a newer one.
    fn holds(&self, newer: Oid, older: Oid) -> bool {
        newer == older || self.git.graph_descendant_of(newer, older).unwrap_or(false)
    }

    fn files(&self, from: Oid, tree: Oid) -> Result<Vec<One>> {
        let git = &self.git;
        let (old, new) = (git.find_commit(from).and_then(|c| c.tree()).map_err(broken)?, git.find_tree(tree).map_err(broken)?);
        let mut diff = git.diff_tree_to_tree(Some(&old), Some(&new), None).map_err(broken)?;
        if diff.deltas().len() > MOST {
            return Err(Problem::new("github_too_many").detail(diff.deltas().len().to_string()));
        }
        diff.find_similar(Some(DiffFindOptions::new().renames(true))).map_err(broken)?;
        let words = |id: Oid| {
            let blob = git.find_blob(id).ok()?;
            let small = blob.size() < 1 << 20 && !blob.is_binary();
            small.then(|| String::from_utf8(blob.content().to_vec()).ok()).flatten()
        };
        let mut room = SHOWN;
        let mut out = vec![];
        for d in diff.deltas() {
            let name = |f: git2::DiffFile| f.path().map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
            let (before, after) = (name(d.old_file()), name(d.new_file()));
            let (kind, path) = match d.status() {
                Delta::Added => ("new", after),
                Delta::Deleted => ("deleted", before),
                Delta::Renamed => ("moved", format!("{before} → {after}")),
                _ => ("changed", after),
            };
            let side = |f: git2::DiffFile| if f.id().is_zero() { Some(String::new()) } else { words(f.id()) };
            let secret = is_secret(&path);
            let (mut diff, mut added, mut removed) = (None, 0, 0);
            if let (Some(a), Some(b)) = (side(d.old_file()), side(d.new_file())) {
                let (text, plus, minus) = difference(&a, &b);
                (added, removed) = (plus, minus);
                if !secret && text.len() <= room {
                    room -= text.len();
                    diff = Some(text);
                }
            }
            out.push(One { kind, path, added, removed, diff, secret });
        }
        Ok(out)
    }

    /// Saves the bundle in git, sends it to a branch on GitHub, and leaves the folder on that branch.
    /// Until GitHub has it, nothing about the folder changes.
    pub fn send(&self, b: &Bundle, repo: &Repo, branch: &str, message: &str, who: &Person, door: &Door) -> Result<()> {
        let git = &self.git;
        let head = git.head().and_then(|h| h.peel_to_commit()).map_err(broken)?;
        if head.id() != b.head {
            return Err(Problem::new("github_changed"));
        }
        let after = b.after.iter().map(|id| git.find_commit(*id)).collect::<std::result::Result<Vec<_>, _>>().map_err(broken)?;
        let tip = if after.len() == 1 && after[0].tree_id() == b.tree {
            // it is there already, and only the pull request is missing
            after[0].id()
        } else {
            let from = Signature::now(&who.name, &format!("{}+{}@users.noreply.github.com", who.id, who.name)).map_err(broken)?;
            let tree = git.find_tree(b.tree).map_err(broken)?;
            git.commit(None, &from, &from, message, &tree, &after.iter().collect::<Vec<_>>()).map_err(broken)?
        };
        let no = RefCell::new(None);
        let mut to = git.remote_anonymous(&address(&repo.name)).map_err(broken)?;
        {
            let mut calls = RemoteCallbacks::new();
            calls.push_update_reference(|_, why| {
                *no.borrow_mut() = why.map(String::from);
                Ok(())
            });
            let mut how = PushOptions::new();
            how.remote_callbacks(calls);
            door.open(|| to.push(&[format!("{tip}:refs/heads/{branch}")], Some(&mut how)))?;
        }
        if let Some(why) = no.into_inner() {
            let code = if why.contains("workflow") { "github_workflow" } else if why.contains("fast-forward") || why.contains("fetch first") { "folder_apart" } else { "github_refused" };
            return Err(Problem::new(code).detail(why));
        }
        git.reference(&format!("refs/remotes/origin/{branch}"), tip, true, "Prometheus").map_err(broken)?;
        self.settle(branch, tip)?;
        if let Some(there) = self.there(&repo.main) {
            // what was saved in the main version here is in the new branch now, and would be in the way later
            git.reference(&format!("refs/heads/{}", repo.main), there, true, "Prometheus").map_err(broken)?;
        }
        let mut index = git.index().map_err(broken)?;
        index.read_tree(&git.find_tree(b.tree).map_err(broken)?).map_err(broken)?;
        index.write().map_err(broken)
    }

    /// The last things done in the version the folder is on, the newest first.
    pub fn news(&self, most: usize) -> Vec<String> {
        let walk = self.git.revwalk().and_then(|mut w| w.push_head().map(|_| w));
        let ids = walk.into_iter().flatten().flatten().take(most);
        ids.filter_map(|id| self.git.find_commit(id).ok()?.summary().ok().flatten().map(String::from)).collect()
    }
}

/// "Softer water waves!" becomes "prometheus/softer-water-waves".
pub fn branch_name(title: &str, taken: impl Fn(&str) -> bool) -> String {
    let plain: String = title.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' }).collect();
    let short = plain.split_whitespace().take(6).collect::<Vec<_>>().join("-");
    let short = short.chars().take(50).collect::<String>().trim_matches('-').to_string();
    let name = format!("{OURS}{}", if short.is_empty() { "changes".into() } else { short });
    (1..).map(|n| if n == 1 { name.clone() } else { format!("{name}-{n}") }).find(|n| !taken(n)).unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn branches_have_readable_names() {
        let free = |_: &str| false;
        assert_eq!(branch_name("Softer water waves!", free), "prometheus/softer-water-waves");
        assert_eq!(branch_name("水", free), "prometheus/changes");
        assert_eq!(branch_name("Fix ..//~^: it", |n| n == "prometheus/fix-it"), "prometheus/fix-it-2");
    }
}

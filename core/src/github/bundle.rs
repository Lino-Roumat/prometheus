//! What would be sent to GitHub, worked out before the person is asked, so that exactly what they saw is
//! what goes.

use super::folder::{broken, Folder};
use super::wire::{address, Door};
use crate::agent::{full_difference, is_secret};
use crate::problem::{Problem, Result};
use crate::store::Repo;
use git2::{Delta, DiffFindOptions, Index, IndexAddOption, Oid, PushOptions, RemoteCallbacks, Signature, Tree};
use serde::Serialize;
use std::cell::RefCell;
use std::path::Path;

/// More than this and something was built or downloaded into the project that git was not told to ignore.
const MOST: usize = 1000;
/// What the names of branches made here begin with.
pub const OURS: &str = "prometheus/";
/// Keep the approval payload bounded. Reject over-budget text instead of silently cutting it.
const SHOWN: usize = 2 * 1024 * 1024;
/// GitHub takes no file that is larger.
const LARGEST: usize = 100 * 1024 * 1024;

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct One {
    pub kind: &'static str,
    pub path: String,
    pub added: usize,
    pub removed: usize,
    /// None for a binary file, text that is not UTF-8, or a file that may hold passwords.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diff: Option<String>,
    pub secret: bool,
    /// There was no room left to show it. Only when a project goes to GitHub for the first time.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub big: bool,
}

/// New files that may come along when a file with passwords is taken out. Any other new file could be the
/// same passwords under another name.
fn comes_along(path: &Path) -> bool {
    let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    name == ".gitignore" || [".example", ".sample", ".template"].iter().any(|e| name.ends_with(e))
}

/// Puts everything of a folder in git's list of what goes. New files that may hold passwords stay out, and
/// so does another repository inside this one, which would be sent as an empty name. Answers with the former.
pub fn gather(index: &mut Index, known: impl Fn(&Path) -> bool) -> Result<Vec<String>> {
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
    let mut kept = kept.into_inner();
    // secrets may have been added by hand
    let odd: Vec<_> = index.iter().map(|e| (String::from_utf8_lossy(&e.path).into_owned(), e.mode == 0o160000)).collect();
    for (path, inside) in odd.into_iter().filter(|(path, inside)| (*inside || is_secret(path)) && !known(Path::new(path))) {
        index.remove_path(Path::new(&path)).map_err(broken)?;
        if !inside {
            kept.push(path);
        }
    }
    kept.sort();
    kept.dedup();
    Ok(kept)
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
    branch: Option<String>,
    staged: Oid,
}

/// Who it is from, as GitHub knows them. Their real address stays private.
pub struct Person {
    pub name: String,
    pub id: u64,
}

impl Person {
    pub fn signature(&self) -> Result<Signature<'static>> {
        Signature::now(&self.name, &format!("{}+{}@users.noreply.github.com", self.id, self.name)).map_err(broken)
    }
}

impl Folder {
    /// Everything in the folder that the main version on GitHub does not have, or the branch of the pull
    /// request it `adds` to.
    pub fn bundle(&self, main: &str, adds: Option<&str>) -> Result<Bundle> {
        self.check_calm()?;
        let git = &self.git;
        let original = self.branch();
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
        let staged = index.write_tree().map_err(broken)?;
        let old = after.iter().map(|id| git.find_commit(*id)?.tree()).collect::<std::result::Result<Vec<_>, _>>().map_err(broken)?;
        let known = |p: &Path| old.iter().any(|t| t.get_path(p).is_ok());
        let kept = gather(&mut index, known)?;
        let tree = index.write_tree().map_err(broken)?;
        let proposed = git.find_tree(tree).map_err(broken)?;
        // Compare both sides before rename detection. Also check each proposed parent:
        // a file absent from the PR diff may still change on the branch being pushed.
        let base = git.find_commit(from).and_then(|c| c.tree()).map_err(broken)?;
        for parent in old.iter().chain([&base]) {
            let changes = git.diff_tree_to_tree(Some(parent), Some(&proposed), None).map_err(broken)?;
            let secret = |f: git2::DiffFile| f.path().filter(|p| is_secret(&p.to_string_lossy())).map(|p| p.to_string_lossy().into_owned());
            let mut out = None;
            for d in changes.deltas() {
                match secret(d.old_file()).or(secret(d.new_file())) {
                    // taking it out of the repository shows nobody what is in it
                    Some(path) if d.status() == Delta::Deleted => out = Some(path),
                    Some(path) => return Err(Problem::new("github_sensitive").detail(path)),
                    None => {}
                }
            }
            let new = |d: git2::DiffDelta| d.status() == Delta::Added && !d.new_file().path().is_some_and(comes_along);
            if let Some(path) = out.filter(|_| changes.deltas().any(new)) {
                return Err(Problem::new("github_sensitive_new").detail(path));
            }
        }
        // A partially staged file may have a version that exists only in the index.
        // Never replace that version with the working copy.
        let before = head.tree().map_err(broken)?;
        let stage = git.find_tree(staged).map_err(broken)?;
        for d in git.diff_tree_to_tree(Some(&before), Some(&stage), None).map_err(broken)?.deltas() {
            if let Some(p) = d.new_file().path() {
                let entry = |t: &git2::Tree| t.get_path(p).ok().map(|e| (e.id(), e.filemode()));
                if entry(&stage) != entry(&proposed) {
                    return Err(Problem::new("github_staging").detail(p.to_string_lossy()));
                }
            }
        }
        let files = self.files(Some(&base), &proposed, MOST, true)?;
        Ok(Bundle { files, kept, tree, after, head: head.id(), branch: original, staged })
    }

    /// Whether everything of an older version is in a newer one.
    pub(super) fn holds(&self, newer: Oid, older: Oid) -> bool {
        newer == older || self.git.graph_descendant_of(newer, older).unwrap_or(false)
    }

    /// What is different in `new`, at most `most` files. With `whole` all of the text has to be shown, or
    /// nothing goes.
    pub(super) fn files(&self, old: Option<&Tree>, new: &Tree, most: usize, whole: bool) -> Result<Vec<One>> {
        let git = &self.git;
        let mut diff = git.diff_tree_to_tree(old, Some(new), None).map_err(broken)?;
        if diff.deltas().len() > most {
            return Err(Problem::new("github_too_many").detail(diff.deltas().len().to_string()));
        }
        // a file with passwords that goes stays apart, so that none of it is shown as part of another
        if !diff.deltas().any(|d| d.old_file().path().is_some_and(|p| is_secret(&p.to_string_lossy()))) {
            diff.find_similar(Some(DiffFindOptions::new().renames(true))).map_err(broken)?;
        }
        let words = |id: Oid| -> Result<Option<String>> {
            if id.is_zero() {
                return Ok(Some(String::new()));
            }
            let blob = git.find_blob(id).map_err(broken)?;
            if blob.size() > LARGEST {
                return Err(Problem::new("github_huge"));
            }
            if blob.is_binary() {
                return Ok(None);
            }
            if blob.size() > SHOWN {
                return Err(Problem::new("github_review_size"));
            }
            Ok(String::from_utf8(blob.content().to_vec()).ok())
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
            // only one that goes gets this far
            let secret = is_secret(&path);
            let both = || -> Result<_> { Ok(words(d.old_file().id())?.zip(words(d.new_file().id())?)) };
            let mut o = One { kind, path, added: 0, removed: 0, diff: None, secret, big: false };
            let sides = match both() {
                _ if secret => None,
                Err(p) if p.code == "github_review_size" && !whole => {
                    o.big = true;
                    None
                }
                other => other.map_err(|p| if p.detail.is_none() { p.detail(&o.path) } else { p })?,
            };
            if let Some((a, b)) = sides {
                let (text, plus, minus) = full_difference(&a, &b);
                (o.added, o.removed) = (plus, minus);
                match room.checked_sub(text.len()) {
                    Some(left) => (room, o.diff) = (left, Some(text)),
                    None if whole => return Err(Problem::new("github_review_size")),
                    None => o.big = true,
                }
            }
            out.push(o);
        }
        Ok(out)
    }

    /// Saves the bundle in git, sends it to a branch on GitHub, and leaves the folder on that branch.
    /// Until GitHub has it, nothing about the folder changes.
    pub fn send(&self, b: &Bundle, repo: &Repo, branch: &str, message: &str, who: &Person, door: &Door) -> Result<()> {
        let git = &self.git;
        if branch == repo.main {
            return Err(Problem::new("github_changed"));
        }
        self.unchanged(b, branch)?;
        let after = b.after.iter().map(|id| git.find_commit(*id)).collect::<std::result::Result<Vec<_>, _>>().map_err(broken)?;
        let tip = if after.len() == 1 && after[0].tree_id() == b.tree {
            // it is there already, and only the pull request is missing
            after[0].id()
        } else {
            let from = who.signature()?;
            let tree = git.find_tree(b.tree).map_err(broken)?;
            git.commit(None, &from, &from, message, &tree, &after.iter().collect::<Vec<_>>()).map_err(broken)?
        };
        self.push(&repo.name, branch, tip, door)?;
        self.follow_push(b, branch, tip, &repo.main).map_err(|_| Problem::new("github_pushed").detail(branch))
    }

    /// Sends a version to a branch on GitHub, and changes nothing here.
    pub(super) fn push(&self, repo: &str, branch: &str, tip: Oid, door: &Door) -> Result<()> {
        let no = RefCell::new(None);
        let mut to = self.git.remote_anonymous(&address(repo)).map_err(broken)?;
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
        Ok(())
    }

    fn unchanged(&self, b: &Bundle, target: &str) -> Result<()> {
        self.check_calm()?;
        let mut index = self.git.index().map_err(broken)?;
        index.read(true).map_err(broken)?;
        let different = self.branch() != b.branch || self.git.head().and_then(|h| h.peel_to_commit()).map_err(broken)?.id() != b.head;
        if different || index.write_tree().map_err(broken)? != b.staged || (b.branch.as_deref() != Some(target) && self.mine(target).is_some()) {
            return Err(Problem::new("github_changed"));
        }
        Ok(())
    }

    fn follow_push(&self, b: &Bundle, branch: &str, tip: Oid, main: &str) -> Result<()> {
        let git = &self.git;
        git.reference(&format!("refs/remotes/origin/{branch}"), tip, true, "Prometheus").map_err(broken)?;
        // The network may have taken minutes. Hold Git's index lock across the second
        // check and replacement. Never touch a branch that holds something that was not sent.
        let work = tempfile::tempdir_in(git.path())?;
        let next = work.path().join("next");
        let mut index = git2::Index::open(&next).map_err(broken)?;
        index.read_tree(&git.find_tree(b.tree).map_err(broken)?).map_err(broken)?;
        index.write().map_err(broken)?;
        let lock = git.path().join("index.lock");
        let guard = std::fs::File::create_new(&lock)?;
        let result = (|| {
            self.unchanged(b, branch)?;
            let name = format!("refs/heads/{branch}");
            if b.branch.as_deref() == Some(branch) {
                if !self.holds(tip, b.head) {
                    self.put_by(b.head)?;
                }
                git.reference_matching(&name, tip, true, b.head, "Prometheus").map_err(broken)?;
            } else {
                git.reference(&name, tip, false, "Prometheus").map_err(broken)?;
            }
            self.track(branch)?;
            std::fs::rename(next, git.path().join("index"))?;
            // What was saved in the main version here is in the new branch now. Left there, it would keep
            // GitHub's newer versions out later. When someone changed it just now, it stays as it is.
            if let (Some(mine), Some(there)) = (self.mine(main), self.there(main)) {
                if self.holds(b.head, mine) && !self.holds(there, mine) && self.put_by(mine).is_ok() {
                    let _ = git.reference_matching(&format!("refs/heads/{main}"), there, true, mine, "Prometheus");
                }
            }
            Ok(())
        })();
        drop(guard);
        let _ = std::fs::remove_file(lock);
        result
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

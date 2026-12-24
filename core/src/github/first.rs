//! Putting a project on GitHub that is not there yet. What would go is worked out in a git folder of our own,
//! so the project stays untouched until the person has said yes and GitHub has everything.

use super::bundle::{gather, One, Person};
use super::folder::{broken, trusted, Folder};
use super::wire::Door;
use crate::problem::{Problem, Result};
use git2::{Config, Oid, Repository, RepositoryInitOptions};
use std::fs;
use std::path::Path;
use std::time::Duration;
use tempfile::TempDir;

/// The first time a whole project goes, with its pictures and all.
const MOST: usize = 5000;
/// What the main version of a folder is called from then on that had one of its own.
const BEFORE: &str = "before-github";
/// A new repository can take a moment until everything in it can be read.
const TRIES: u32 = 4;

pub struct First {
    pub files: Vec<One>,
    /// Files that may hold passwords. They are never sent.
    pub kept: Vec<String>,
    tree: Oid,
    folder: Folder,
    _dir: TempDir,
}

impl First {
    pub fn new(at: &Path, data: &Path) -> Result<First> {
        let dir = tempfile::tempdir()?;
        let mut how = RepositoryInitOptions::new();
        how.bare(true).external_template(false);
        let mut git = Repository::init_opts(dir.path(), &how).map_err(broken)?;
        git.set_config(&trusted(data)?).map_err(broken)?;
        git.set_workdir(at, false).map_err(broken)?;
        let folder = Folder { git };
        let mut index = folder.git.index().map_err(broken)?;
        let kept = gather(&mut index, |_| false)?;
        let tree = index.write_tree().map_err(broken)?;
        let files = folder.files(None, &folder.git.find_tree(tree).map_err(broken)?, MOST, false)?;
        Ok(First { files, kept, tree, folder, _dir: dir })
    }

    /// Two that are the same hold exactly the same files.
    pub fn mark(&self) -> String {
        self.tree.to_string()
    }

    /// Sends it as the first version of an empty repository.
    pub fn send(&self, repo: &str, main: &str, who: &Person, door: &Door) -> Result<()> {
        let (git, from) = (&self.folder.git, who.signature()?);
        let tree = git.find_tree(self.tree).map_err(broken)?;
        let tip = git.commit(None, &from, &from, "First version", &tree, &[]).map_err(broken)?;
        self.folder.push(repo, main, tip, door)
    }
}

/// Whether a folder could become the copy of a new repository: git does not know it, or only on this PC.
pub fn is_free(at: &Path, data: &Path) -> bool {
    if fs::symlink_metadata(at.join(".git")).is_err() {
        return true;
    }
    let own = || Config::open(&at.join(".git/config")).ok();
    Folder::open(at, data).is_ok_and(|f| f.check_calm().is_ok()) && own().is_some_and(|c| c.get_string("remote.origin.url").is_err())
}

/// Makes a folder the copy of the repository it was just sent to. No file changes, only one that GitHub made,
/// such as the first README, is added when there is none.
pub fn join(at: &Path, data: &Path, web: &str, repo: &str, main: &str, door: &Door) -> Result<()> {
    if fs::symlink_metadata(at.join(".git")).is_err() {
        let mut how = RepositoryInitOptions::new();
        how.external_template(false).initial_head(main).map_err(broken)?;
        Repository::init_opts(at, &how).map_err(broken)?;
    }
    let folder = Folder::open(at, data)?;
    folder.check_calm()?;
    for n in 1.. {
        folder.fetch(repo, door, |_| {})?;
        if folder.there(main).is_some() || n == TRIES {
            break;
        }
        std::thread::sleep(Duration::from_secs(n.into()));
    }
    let tip = folder.there(main).ok_or_else(|| Problem::new("github_empty"))?;
    let git = &folder.git;
    // versions that were saved here before stay, under names that say so
    if let Some(old) = git.head().ok().and_then(|h| h.target()) {
        folder.put_by(old)?;
    }
    if let Some(old) = folder.mine(main).filter(|old| *old != tip) {
        let name = (1..).map(|n| if n == 1 { BEFORE.into() } else { format!("{BEFORE}-{n}") }).find(|b: &String| folder.mine(b).is_none());
        git.reference(&format!("refs/heads/{}", name.unwrap_or_default()), old, false, "Prometheus").map_err(broken)?;
    }
    let mut own = Config::open(&git.path().join("config")).map_err(broken)?;
    own.set_str("remote.origin.url", &format!("{web}/{repo}.git")).map_err(broken)?;
    own.set_str("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*").map_err(broken)?;
    let tree = git.find_commit(tip).and_then(|c| c.tree()).map_err(broken)?;
    let mut index = git.index().map_err(broken)?;
    index.read_tree(&tree).map_err(broken)?;
    index.write().map_err(broken)?;
    for e in tree.iter() {
        let file = at.join(String::from_utf8_lossy(e.name_bytes()).as_ref());
        if let (Some(blob), Err(_)) = (e.to_object(git).ok().and_then(|o| o.into_blob().ok()), fs::symlink_metadata(&file)) {
            fs::write(file, blob.content())?;
        }
    }
    folder.settle(main, tip)
}

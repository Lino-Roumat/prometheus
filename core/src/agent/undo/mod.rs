//! Undo for everything a task did to a project, whoever did it: the model or a program it ran.
//! The whole project is looked at before and after, instead of trusting a list of changes.

mod restore;
mod see;
mod snapshot;
#[cfg(test)]
mod tests;
mod unused;

pub use restore::{Edited, Report};
pub use snapshot::Why;

use crate::problem::{Problem, Result};
use crate::store::{new_id, now};
use restore::{edited, whole, Restore};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use snapshot::{hex, take, Entry, Pieces, Snapshot};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

/// Tasks per project that can still be undone.
const KEEP: usize = 20;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Running,
    Done,
    /// Started and not everything could be put back. Asking again goes on.
    Undoing,
    Undone,
    BringingBack,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Task {
    id: String,
    project: PathBuf,
    started_at: i64,
    state: State,
    /// Prometheus closed during the task, so changes made until it opened again count as part of it.
    cut_short: bool,
    before: String,
    after: Option<String>,
    /// The moment before the undo, to bring everything back exactly.
    undo_from: Option<String>,
    undo_to: Option<String>,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    New,
    Changed,
    Deleted,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct Change {
    pub kind: Kind,
    pub path: String,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub task: String,
    pub state: State,
    pub cut_short: bool,
    pub changes: Vec<Change>,
    /// What can't be undone, and why.
    pub left_out: BTreeMap<String, Why>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Had {
    Nothing,
    Copied,
    /// It was there, or something in it, but it can't be brought back.
    NotCopied,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
#[serde(tag = "is", rename_all = "lowercase")]
pub enum Outcome {
    /// Nothing was done: these changed since, and the person decides.
    Asks { edited: Vec<String> },
    Done(Report),
}

pub struct Undo {
    dir: PathBuf,
    /// Tasks started since the app opened. Also makes everything here happen one at a time.
    running: Mutex<HashSet<String>>,
}

impl Undo {
    pub fn new(dir: PathBuf) -> Undo {
        Undo { dir, running: Mutex::default() }
    }

    fn lock(&self) -> MutexGuard<'_, HashSet<String>> {
        self.running.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Copies the project before a task. When this fails, the task must not start.
    pub fn begin(&self, project: &Path) -> Result<Summary> {
        let mut running = self.lock();
        let project = self.check(project)?;
        let home = self.home(&project);
        let tasks = home.tasks();
        if tasks.iter().any(|t| running.contains(&t.id)) {
            return Err(Problem::new("project_busy"));
        }
        for left in tasks.into_iter().filter(|t| t.state == State::Running) {
            home.finish(left, true)?;
        }
        let last = home.tasks().pop().and_then(|t| home.snapshot(&t.latest()).ok());
        let before = home.save(&take(&project, &home.pieces, last.as_ref())?)?;
        let task = Task {
            id: format!("{}.{}", home.key, new_id()),
            project,
            started_at: now(),
            state: State::Running,
            cut_short: false,
            before,
            after: None,
            undo_from: None,
            undo_to: None,
        };
        home.record(&task)?;
        running.insert(task.id.clone());
        home.tidy();
        home.summary(&task)
    }

    /// Call when every program of the task has ended.
    pub fn finish(&self, task: &str) -> Result<Summary> {
        let mut running = self.lock();
        let (home, found) = self.find(task)?;
        if found.state != State::Running {
            return home.summary(&found);
        }
        let done = home.finish(found, !running.contains(task))?;
        running.remove(task);
        home.summary(&done)
    }

    /// Whether something was there before the task began, and is safe in the copy.
    pub fn had(&self, task: &str, path: &str) -> Result<Had> {
        let (home, task) = self.find(task)?;
        let before = home.snapshot(&task.before)?;
        let inside = format!("{path}/");
        if !before.covers(path) || before.left_out.keys().any(|p| p.starts_with(&inside)) {
            return Ok(Had::NotCopied);
        }
        Ok(if before.entries.contains_key(path) { Had::Copied } else { Had::Nothing })
    }

    /// For a task that changed nothing after all.
    pub fn forget(&self, task: &str) -> Result<()> {
        let mut running = self.lock();
        let (home, found) = self.find(task)?;
        running.remove(task);
        Ok(fs::remove_file(home.dir.join("tasks").join(format!("{}.json", found.id)))?)
    }

    pub fn summary(&self, task: &str) -> Result<Summary> {
        let (home, task) = self.find(task)?;
        home.summary(&task)
    }

    pub fn undo(&self, task: &str, changed: Edited) -> Result<Outcome> {
        let running = self.lock();
        let (home, mut task) = self.find(task)?;
        if home.tasks().iter().any(|t| running.contains(&t.id)) {
            return Err(Problem::new("project_busy"));
        }
        if !matches!(task.state, State::Done | State::Undoing) {
            return Err(Problem::new("cannot_undo"));
        }
        let after = task.after.clone().ok_or_else(|| Problem::new("cannot_undo"))?;
        let (from, to) = (home.snapshot(&after)?, home.snapshot(&task.before)?);
        let found = take(&task.project, &home.pieces, None)?;
        let edits = edited(&from, &to, &found);
        if changed == Edited::Ask && !edits.is_empty() {
            return Ok(Outcome::Asks { edited: edits.into_iter().collect() });
        }
        if task.state == State::Done {
            task.undo_from = Some(home.save(&found)?);
            task.state = State::Undoing;
            home.record(&task)?;
        }
        let keep = if changed == Edited::Replace { Default::default() } else { edits };
        let report = Restore { project: &task.project, pieces: &home.pieces, now: &found, to: &to }.run(&from, &keep);
        if report.failed.is_empty() {
            task.undo_to = Some(home.save(&take(&task.project, &home.pieces, None)?)?);
            task.state = State::Undone;
            home.record(&task)?;
        }
        Ok(Outcome::Done(report))
    }

    /// Undoes the undo, including what the person had changed before it.
    pub fn bring_back(&self, task: &str, changed: Edited) -> Result<Outcome> {
        let running = self.lock();
        let (home, mut task) = self.find(task)?;
        if home.tasks().iter().any(|t| running.contains(&t.id)) {
            return Err(Problem::new("project_busy"));
        }
        let (Some(from), Some(to), State::Undone | State::BringingBack) = (&task.undo_to, &task.undo_from, task.state) else {
            return Err(Problem::new("cannot_undo"));
        };
        let (from, to) = (home.snapshot(from)?, home.snapshot(to)?);
        let found = take(&task.project, &home.pieces, None)?;
        let edits = edited(&from, &to, &found);
        if changed == Edited::Ask && !edits.is_empty() {
            return Ok(Outcome::Asks { edited: edits.into_iter().collect() });
        }
        task.state = State::BringingBack;
        home.record(&task)?;
        let keep = if changed == Edited::Replace { Default::default() } else { edits };
        let report = Restore { project: &task.project, pieces: &home.pieces, now: &found, to: &to }.run(&from, &keep);
        if report.failed.is_empty() {
            (task.state, task.undo_from, task.undo_to) = (State::Done, None, None);
            home.record(&task)?;
        }
        Ok(Outcome::Done(report))
    }

    /// The real place of the project, unless copying it would mean copying half the PC.
    pub fn check(&self, project: &Path) -> Result<PathBuf> {
        let project = fs::canonicalize(project).map_err(|_| Problem::new("folder_missing"))?;
        fs::create_dir_all(&self.dir)?;
        let ours = fs::canonicalize(&self.dir)?;
        let person = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).and_then(|h| fs::canonicalize(h).ok());
        let too_wide = project.parent().is_none() || ours.starts_with(&project) || person.is_some_and(|h| h.starts_with(&project));
        if !project.is_dir() || too_wide || project.starts_with(&ours) {
            return Err(Problem::new("folder_refused"));
        }
        Ok(project)
    }

    fn home(&self, project: &Path) -> Home {
        Home::new(&self.dir, hex(&Sha256::digest(project.to_string_lossy().as_bytes())[..8]))
    }

    fn find(&self, task: &str) -> Result<(Home, Task)> {
        let plain = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        let (key, rest) = task.split_once('.').filter(|(a, b)| plain(a) && plain(b)).ok_or_else(|| Problem::new("cannot_undo"))?;
        let home = Home::new(&self.dir, key.into());
        let found = read(&home.dir.join("tasks").join(format!("{key}.{rest}.json"))).map_err(|_| Problem::new("cannot_undo"))?;
        Ok((home, found))
    }
}

impl Task {
    fn latest(&self) -> String {
        self.undo_to.as_ref().or(self.after.as_ref()).unwrap_or(&self.before).clone()
    }

    fn snapshots(&self) -> impl Iterator<Item = &String> {
        [Some(&self.before), self.after.as_ref(), self.undo_from.as_ref(), self.undo_to.as_ref()].into_iter().flatten()
    }
}

/// What is kept for one project.
struct Home {
    key: String,
    dir: PathBuf,
    pieces: Pieces,
}

impl Home {
    fn new(all: &Path, key: String) -> Home {
        let dir = all.join(&key);
        Home { pieces: Pieces::new(dir.join("pieces")), dir, key }
    }

    /// Oldest first.
    fn tasks(&self) -> Vec<Task> {
        let files = fs::read_dir(self.dir.join("tasks")).into_iter().flatten().flatten();
        let mut all: Vec<Task> = files.filter(|f| f.path().extension().is_some_and(|e| e == "json")).filter_map(|f| read(&f.path()).ok()).collect();
        all.sort_by(|a, b| (a.started_at, &a.id).cmp(&(b.started_at, &b.id)));
        all
    }

    fn finish(&self, mut task: Task, cut_short: bool) -> Result<Task> {
        task.after = Some(self.save(&take(&task.project, &self.pieces, None)?)?);
        task.state = State::Done;
        task.cut_short = cut_short;
        self.record(&task)?;
        Ok(task)
    }

    fn record(&self, task: &Task) -> Result<()> {
        write(&self.dir.join("tasks").join(format!("{}.json", task.id)), task)
    }

    fn save(&self, snapshot: &Snapshot) -> Result<String> {
        let id = new_id();
        write(&self.dir.join("snapshots").join(format!("{id}.json")), snapshot)?;
        Ok(id)
    }

    fn snapshot(&self, id: &str) -> Result<Snapshot> {
        read(&self.dir.join("snapshots").join(format!("{id}.json")))
    }

    fn summary(&self, task: &Task) -> Result<Summary> {
        let before = self.snapshot(&task.before)?;
        let after = task.after.as_ref().map(|a| self.snapshot(a)).transpose()?;
        let mut left_out = before.left_out.clone();
        let mut changes: Vec<Change> = vec![];
        if let Some(after) = &after {
            left_out.extend(after.left_out.clone());
            for path in before.differences(after) {
                let (old, new) = (before.entries.get(path), after.entries.get(path));
                let shown = whole(path);
                let kind = match (old, new) {
                    _ if shown != path => Kind::Changed,
                    // folders speak through what is in them
                    (None | Some(Entry::Folder), None | Some(Entry::Folder)) => continue,
                    (None | Some(Entry::Folder), _) => Kind::New,
                    (_, None | Some(Entry::Folder)) => Kind::Deleted,
                    _ => Kind::Changed,
                };
                if changes.last().is_none_or(|c| c.path != shown) {
                    changes.push(Change { kind, path: shown.into() });
                }
            }
        }
        Ok(Summary { task: task.id.clone(), state: task.state, cut_short: task.cut_short, changes, left_out })
    }

    /// Forgets the oldest tasks and what only they needed.
    fn tidy(&self) {
        let mut tasks = self.tasks();
        let old = tasks.len().saturating_sub(KEEP);
        for task in tasks.drain(..old) {
            let _ = fs::remove_file(self.dir.join("tasks").join(format!("{}.json", task.id)));
        }
        if old == 0 {
            return;
        }
        let used: HashSet<String> = tasks.iter().flat_map(|t| t.snapshots().cloned()).collect();
        let mut needed = HashSet::new();
        for id in &used {
            // unsure what is needed: keep everything
            let Ok(snapshot) = self.snapshot(id) else { return };
            needed.extend(snapshot.entries.into_values().filter_map(|e| match e {
                Entry::File { hash, .. } => Some(hash),
                _ => None,
            }));
        }
        for file in fs::read_dir(self.dir.join("snapshots")).into_iter().flatten().flatten() {
            if !file.path().file_stem().and_then(|n| n.to_str()).is_some_and(|n| used.contains(n)) {
                let _ = fs::remove_file(file.path());
            }
        }
        self.pieces.tidy(&needed);
    }
}

fn read<T: DeserializeOwned>(file: &Path) -> Result<T> {
    Ok(serde_json::from_slice(&fs::read(file)?)?)
}

/// Under another name first, so a half-written file is never mistaken for a good one.
fn write(file: &Path, what: &impl Serialize) -> Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let part = file.with_extension("tmp");
    let mut out = fs::File::create(&part)?;
    out.write_all(&serde_json::to_vec(what)?)?;
    out.sync_all()?;
    drop(out);
    fs::rename(&part, file)?;
    Ok(())
}

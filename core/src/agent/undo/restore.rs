//! Puts files back from one snapshot to another, without touching what the person changed since.

use super::snapshot::{parents, same, Entry, Pieces, Snapshot};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::Path;

/// What to do with files that changed since.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Edited {
    /// Change nothing yet and say which ones.
    Ask,
    Keep,
    Replace,
}

#[derive(Serialize, Default, Debug, PartialEq, Eq)]
pub struct Report {
    /// Left as they are, because they changed since.
    pub kept: Vec<String>,
    /// Could not be put back, for example because another program holds them.
    pub failed: Vec<String>,
}

/// What git keeps is one thing: half of it from another moment would break it.
pub fn whole(path: &str) -> &str {
    parents(path).find(|p| *p == ".git" || p.ends_with("/.git")).unwrap_or(path)
}

/// Paths that are neither as `from` left them nor already as in `to`.
pub fn edited(from: &Snapshot, to: &Snapshot, now: &Snapshot) -> BTreeSet<String> {
    from.differences(to)
        .into_iter()
        .filter(|p| {
            let at = now.entries.get(*p);
            !now.covers(p) || !(same(at, from.entries.get(*p)) || same(at, to.entries.get(*p)))
        })
        .map(|p| whole(p).to_string())
        .collect()
}

pub struct Restore<'a> {
    pub project: &'a Path,
    pub pieces: &'a Pieces,
    pub now: &'a Snapshot,
    pub to: &'a Snapshot,
}

impl Restore<'_> {
    /// Can be run again after it was cut short: what is already right is left alone.
    pub fn run(&self, from: &Snapshot, keep: &BTreeSet<String>) -> Report {
        let mut report = Report { kept: keep.iter().cloned().collect(), failed: vec![] };
        let wrong: Vec<&str> = from
            .differences(self.to)
            .into_iter()
            // nor what would have to go inside something kept
            .filter(|p| !keep.contains(whole(p)) && !parents(p).any(|q| keep.contains(q)))
            .filter(|p| !same(self.now.entries.get(*p), self.to.entries.get(*p)))
            .collect();

        // from the inside out, so folders are empty when it is their turn
        for path in wrong.iter().rev() {
            if let Some(entry) = self.now.entries.get(*path) {
                let swap = matches!((entry, self.to.entries.get(*path)), (Entry::File { .. }, Some(Entry::File { .. })));
                if !swap && self.remove(path, entry).is_err() {
                    report.failed.push(path.to_string());
                }
            }
        }
        for path in &wrong {
            if let Some(entry) = self.to.entries.get(*path) {
                if !report.failed.iter().any(|f| f == path) && self.put(path, entry).is_err() {
                    report.failed.push(path.to_string());
                }
            }
        }
        report.failed.sort();
        report
    }

    /// A link in place of a folder could lead outside the project, so nothing is ever written through one.
    fn inside(&self, path: &str) -> io::Result<()> {
        for parent in parents(path) {
            let meta = fs::symlink_metadata(self.project.join(parent))?;
            if meta.is_symlink() || !meta.is_dir() {
                return Err(io::Error::other("not a folder of the project"));
            }
        }
        Ok(())
    }

    fn remove(&self, path: &str, entry: &Entry) -> io::Result<()> {
        self.inside(path)?;
        let full = self.project.join(path);
        let gone = match entry {
            Entry::Folder => match fs::remove_dir(&full) {
                // something of the person's, or something we don't cover, is still in there
                Err(e) if e.kind() == io::ErrorKind::DirectoryNotEmpty && !self.to.entries.contains_key(path) => Ok(()),
                other => other,
            },
            Entry::Link { folder: true, .. } => fs::remove_dir(&full),
            Entry::Link { .. } => fs::remove_file(&full),
            Entry::File { .. } => {
                unlock(&full)?;
                fs::remove_file(&full)
            }
        };
        match gone {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }

    fn put(&self, path: &str, entry: &Entry) -> io::Result<()> {
        self.inside(path)?;
        let full = self.project.join(path);
        match entry {
            Entry::Folder => match fs::symlink_metadata(&full) {
                Ok(m) if m.is_dir() => Ok(()),
                _ => fs::create_dir(&full),
            },
            Entry::Link { to, folder } => link(to, &full, *folder),
            Entry::File { hash, locked, .. } => {
                // The old time is not put back: tools that build the project would think nothing changed.
                let part = full.with_file_name(format!(".prometheus-{}.tmp", crate::store::new_id()));
                let done = self.pieces.write(hash, &part).and_then(|_| {
                    if fs::symlink_metadata(&full).is_ok_and(|m| m.is_file()) {
                        unlock(&full)?;
                    }
                    fs::rename(&part, &full)?;
                    if *locked { lock(&full, true) } else { Ok(()) }
                });
                if done.is_err() {
                    let _ = fs::remove_file(&part);
                }
                done
            }
        }
    }
}

/// Windows refuses to replace or delete a read-only file, and git makes many.
fn unlock(file: &Path) -> io::Result<()> {
    if fs::symlink_metadata(file)?.permissions().readonly() {
        lock(file, false)?;
    }
    Ok(())
}

#[cfg(windows)]
fn lock(file: &Path, on: bool) -> io::Result<()> {
    let mut rights = fs::metadata(file)?.permissions();
    rights.set_readonly(on);
    fs::set_permissions(file, rights)
}

#[cfg(unix)]
fn lock(file: &Path, on: bool) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mode = fs::metadata(file)?.permissions().mode();
    fs::set_permissions(file, fs::Permissions::from_mode(if on { mode & !0o222 } else { mode | 0o200 }))
}

#[cfg(windows)]
fn link(to: &str, at: &Path, folder: bool) -> io::Result<()> {
    if folder {
        std::os::windows::fs::symlink_dir(to, at)
    } else {
        std::os::windows::fs::symlink_file(to, at)
    }
}

#[cfg(unix)]
fn link(to: &str, at: &Path, _: bool) -> io::Result<()> {
    std::os::unix::fs::symlink(to, at)
}

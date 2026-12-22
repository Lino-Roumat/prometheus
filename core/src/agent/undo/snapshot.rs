//! What a project looked like at one moment. File contents are kept once each, under the hash of what
//! is in them, so a second snapshot only costs what changed.

use crate::problem::{Problem, Result};
use crate::store::now;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File, Metadata};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// A file touched this shortly before a snapshot may change again without a new time.
const UNSURE_MS: i64 = 2_000;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "is", rename_all = "lowercase")]
pub enum Entry {
    Folder,
    File { hash: String, size: u64, changed: i64, locked: bool },
    /// Never followed: what it points to is not part of the project.
    Link { to: String, folder: bool },
}

impl Entry {
    /// Times don't count: a file saved again with the same content is the same.
    pub fn same(&self, other: &Entry) -> bool {
        match (self, other) {
            (Entry::Folder, Entry::Folder) => true,
            (Entry::File { hash: a, locked: x, .. }, Entry::File { hash: b, locked: y, .. }) => a == b && x == y,
            (Entry::Link { to: a, .. }, Entry::Link { to: b, .. }) => a == b,
            _ => false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Why {
    /// Downloaded or built from the rest, such as node_modules. Often huge.
    Rebuilt,
    /// Another program holds it, or it isn't ours to read.
    Unreadable,
}

/// Paths are relative to the project, with `/` between folders.
#[derive(Serialize, Deserialize, Default, Debug)]
pub struct Snapshot {
    pub taken_at: i64,
    pub entries: BTreeMap<String, Entry>,
    /// What undo does not cover.
    pub left_out: BTreeMap<String, Why>,
}

impl Snapshot {
    pub fn covers(&self, path: &str) -> bool {
        !parents(path).chain([path]).any(|p| self.left_out.contains_key(p))
    }

    /// The paths that differ and that both snapshots cover.
    pub fn differences<'a>(&'a self, other: &'a Snapshot) -> Vec<&'a str> {
        let mut all: Vec<&str> = self.entries.keys().chain(other.entries.keys()).map(String::as_str).collect();
        all.sort_unstable();
        all.dedup();
        all.retain(|p| !same(self.entries.get(*p), other.entries.get(*p)) && self.covers(p) && other.covers(p));
        all
    }
}

pub fn same(a: Option<&Entry>, b: Option<&Entry>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.same(b),
        _ => false,
    }
}

/// `a/b/c` gives `a` and `a/b`.
pub fn parents(path: &str) -> impl Iterator<Item = &str> {
    path.match_indices('/').map(|(i, _)| &path[..i])
}

/// The contents of files, each kept once.
pub struct Pieces {
    dir: PathBuf,
}

impl Pieces {
    pub fn new(dir: PathBuf) -> Self {
        Pieces { dir }
    }

    pub fn place(&self, hash: &str) -> PathBuf {
        self.dir.join(&hash[..2]).join(hash)
    }

    /// Whole, as far as its size tells. After a power cut a piece can be there but empty.
    fn has(&self, hash: &str, size: u64) -> bool {
        fs::metadata(self.place(hash)).is_ok_and(|m| m.len() == size)
    }

    fn keep(&self, file: &Path) -> io::Result<(String, u64)> {
        fs::create_dir_all(&self.dir)?;
        let part = self.dir.join(format!("{}.tmp", crate::store::new_id()));
        let kept = self.keep_through(file, &part);
        if kept.is_err() {
            let _ = fs::remove_file(&part);
        }
        kept
    }

    fn keep_through(&self, file: &Path, part: &Path) -> io::Result<(String, u64)> {
        const SMALL: u64 = 4 << 20;
        let mut from = File::open(file)?;
        if from.metadata()?.len() <= SMALL {
            let mut all = Vec::new();
            from.read_to_end(&mut all)?;
            let (hash, size) = (hex(&Sha256::digest(&all)), all.len() as u64);
            if !self.has(&hash, size) {
                fs::write(part, &all)?;
                self.settle(part, &hash)?;
            }
            return Ok((hash, size));
        }
        let mut to = File::create(part)?;
        let (hash, size) = copy_hashed(&mut from, &mut to)?;
        drop(to);
        if self.has(&hash, size) {
            fs::remove_file(part)?;
        } else {
            self.settle(part, &hash)?;
        }
        Ok((hash, size))
    }

    fn settle(&self, part: &Path, hash: &str) -> io::Result<()> {
        let place = self.place(hash);
        fs::create_dir_all(place.parent().unwrap_or(&self.dir))?;
        fs::rename(part, place)
    }

    /// Writes a kept content to `to`, and refuses if it is no longer what was kept.
    pub fn write(&self, hash: &str, to: &Path) -> io::Result<()> {
        let mut out = File::create_new(to)?;
        let (found, _) = copy_hashed(&mut File::open(self.place(hash))?, &mut out)?;
        if found != hash {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "the kept copy is damaged"));
        }
        Ok(())
    }

    /// Drops what no snapshot needs any more.
    pub fn tidy(&self, needed: &std::collections::HashSet<String>) {
        for folder in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            if folder.path().extension().is_some_and(|e| e == "tmp") {
                let _ = fs::remove_file(folder.path());
                continue;
            }
            for piece in fs::read_dir(folder.path()).into_iter().flatten().flatten() {
                if !piece.file_name().to_str().is_some_and(|n| needed.contains(n)) {
                    let _ = fs::remove_file(piece.path());
                }
            }
        }
    }
}

fn copy_hashed(from: &mut File, to: &mut File) -> io::Result<(String, u64)> {
    let (mut hash, mut size, mut part) = (Sha256::new(), 0, vec![0u8; 1 << 20]);
    loop {
        let n = from.read(&mut part)?;
        if n == 0 {
            return Ok((hex(&hash.finalize()), size));
        }
        hash.update(&part[..n]);
        to.write_all(&part[..n])?;
        size += n as u64;
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Looks at the whole project. With `last`, files with the same size and time are not read again. That is
/// quick, but a program can set a file's time back, so never use it right after one ran.
pub fn take(project: &Path, pieces: &Pieces, last: Option<&Snapshot>) -> Result<Snapshot> {
    let mut walk = Walk { pieces, last, found: Snapshot { taken_at: now(), ..Snapshot::default() } };
    // the project itself must be readable, or everything would look deleted
    walk.folder(project, "")?;
    Ok(walk.found)
}

struct Walk<'a> {
    pieces: &'a Pieces,
    last: Option<&'a Snapshot>,
    found: Snapshot,
}

impl Walk<'_> {
    fn folder(&mut self, folder: &Path, at: &str) -> Result<()> {
        let inside: Vec<_> = fs::read_dir(folder)?.collect::<io::Result<_>>()?;
        let names: Vec<String> = inside.iter().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        for (item, name) in inside.iter().zip(&names) {
            let path = if at.is_empty() { name.clone() } else { format!("{at}/{name}") };
            // a name that isn't proper text can't be put back under the same name
            let entry = match item.file_name().to_str() {
                Some(_) => self.entry(&item.path(), &path, name, &names),
                None => Err(Problem::new("files")),
            };
            match entry {
                Ok(Some(entry)) => {
                    let into = matches!(entry, Entry::Folder);
                    self.found.entries.insert(path.clone(), entry);
                    if into && self.folder(&item.path(), &path).is_err() {
                        self.leave_out(path, Why::Unreadable);
                    }
                }
                Ok(None) => self.leave_out(path, Why::Rebuilt),
                // removed while we were looking
                Err(_) if fs::symlink_metadata(item.path()).is_err_and(|e| e.kind() == io::ErrorKind::NotFound) => {}
                Err(p) if p.code == "no_space" => return Err(p),
                Err(_) => self.leave_out(path, Why::Unreadable),
            }
        }
        Ok(())
    }

    fn leave_out(&mut self, path: String, why: Why) {
        let inside = format!("{path}/");
        self.found.entries.retain(|p, _| *p != path && !p.starts_with(&inside));
        self.found.left_out.insert(path, why);
    }

    fn entry(&self, full: &Path, path: &str, name: &str, beside: &[String]) -> Result<Option<Entry>> {
        let meta = fs::symlink_metadata(full)?;
        if meta.is_symlink() {
            let to = fs::read_link(full)?;
            let to = to.to_str().ok_or_else(|| Problem::new("files"))?.to_string();
            return Ok(Some(Entry::Link { to, folder: points_to_folder(&meta) }));
        }
        if meta.is_dir() {
            return Ok((!rebuilt(full, name, beside)).then_some(Entry::Folder));
        }
        if !meta.is_file() {
            return Err(Problem::new("files"));
        }
        let (changed, locked) = (modified(&meta), meta.permissions().readonly());
        if let Some((last, Entry::File { hash, size, changed: before, .. })) = self.last.and_then(|l| Some((l, l.entries.get(path)?))) {
            let sure = changed / 1_000_000 < last.taken_at - UNSURE_MS;
            if *size == meta.len() && *before == changed && sure && self.pieces.has(hash, *size) {
                return Ok(Some(Entry::File { hash: hash.clone(), size: *size, changed, locked }));
            }
        }
        let (hash, size) = self.pieces.keep(full).map_err(|e| match e.kind() {
            io::ErrorKind::StorageFull => Problem::new("no_space"),
            _ => e.into(),
        })?;
        Ok(Some(Entry::File { hash, size, changed, locked }))
    }
}

/// Folders that a tool makes again from the rest of the project. The name alone is not enough:
/// a folder called "target" can also be someone's own.
fn rebuilt(full: &Path, name: &str, beside: &[String]) -> bool {
    let has = |any: &[&str]| beside.iter().any(|b| any.contains(&b.as_str()));
    match name {
        "node_modules" | ".next" | ".nuxt" | ".svelte-kit" => has(&["package.json"]),
        "target" => has(&["Cargo.toml", "pom.xml"]),
        "build" | ".gradle" => has(&["build.gradle", "build.gradle.kts", "settings.gradle", "settings.gradle.kts"]),
        ".venv" | "venv" => full.join("pyvenv.cfg").is_file(),
        "__pycache__" => true,
        _ => false,
    }
}

/// In nanoseconds.
fn modified(meta: &Metadata) -> i64 {
    meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos() as i64)
}

#[cfg(windows)]
fn points_to_folder(meta: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes() & 0x10 != 0
}

#[cfg(not(windows))]
fn points_to_folder(_: &Metadata) -> bool {
    false
}

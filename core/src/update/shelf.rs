//! What was fetched and waits to go in: the installer, and a note of what it must be. The app itself stands in
//! the same kind of place, where only this person's own programs can write.

use super::{invalid, newer, Release, Went, CURRENT};
use crate::problem::{Problem, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

pub const SETUP: &str = "Prometheus-setup.exe";
const NOTE: &str = "release.json";
const TRIED: &str = "tried.json";
const WORK: &str = "update-";

pub struct Shelf {
    folder: PathBuf,
}

/// Written before an installer starts, and read by whichever version opens next.
#[derive(Serialize, Deserialize)]
struct Tried {
    version: String,
    /// The person was told that it didn't go in.
    told: bool,
}

impl Shelf {
    /// Also throws away what an earlier run left behind: a running installer can't be deleted.
    pub fn new(folder: PathBuf) -> Self {
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            if entry.file_name().to_string_lossy().starts_with(WORK) && entry.file_type().is_ok_and(|t| t.is_dir()) {
                let _ = fs::remove_file(entry.path().join(SETUP));
                let _ = fs::remove_dir(entry.path());
            }
        }
        Shelf { folder }
    }

    fn ready(&self) -> PathBuf {
        self.folder.join("ready")
    }

    /// An empty place to download into.
    pub fn work(&self) -> Result<TempDir> {
        fs::create_dir_all(&self.folder)?;
        Ok(tempfile::Builder::new().prefix(WORK).tempdir_in(&self.folder)?)
    }

    pub fn put(&self, work: TempDir, new: &Release) -> Result<()> {
        fs::write(work.path().join(NOTE), serde_json::to_vec(new)?)?;
        self.clear();
        let _ = fs::remove_dir(self.ready());
        fs::rename(work.path(), self.ready())?;
        // it has another name now, and stays
        let _ = work.keep();
        Ok(())
    }

    fn clear(&self) {
        // the note first: without it, an installer that can't be deleted yet counts for nothing
        let _ = fs::remove_file(self.ready().join(NOTE));
        let _ = fs::remove_file(self.ready().join(SETUP));
    }

    /// The version that can go in. One that isn't newer than this app has done its work, and is thrown away.
    pub fn waiting(&self) -> Option<Release> {
        let release: Release = serde_json::from_slice(&fs::read(self.ready().join(NOTE)).ok()?).ok()?;
        // lets the check after each build put in the very version that is there
        let same = std::env::var_os("PROMETHEUS_CHECK_UPDATE").is_some() && release.version == CURRENT;
        if !same && !newer(&release.version, CURRENT).unwrap_or(false) {
            self.clear();
            return None;
        }
        let whole = fs::metadata(self.ready().join(SETUP)).is_ok_and(|m| m.len() == release.size);
        whole.then_some(release)
    }

    fn last(&self) -> Option<Tried> {
        serde_json::from_slice(&fs::read(self.folder.join(TRIED)).ok()?).ok()
    }

    fn note(&self, tried: &Tried) -> Result<()> {
        Ok(fs::write(self.folder.join(TRIED), serde_json::to_vec(tried)?)?)
    }

    pub fn tried(&self, release: &Release) -> bool {
        self.last().is_some_and(|t| t.version == release.version)
    }

    /// How the last installer did, unless that was said before.
    pub fn went(&self) -> Option<Went> {
        let tried = self.last()?;
        let well = !newer(&tried.version, CURRENT).unwrap_or(false);
        if well {
            self.clear();
            let _ = fs::remove_file(self.folder.join(TRIED));
        } else if tried.told || self.note(&Tried { version: tried.version.clone(), told: true }).is_err() {
            return None;
        }
        // an even newer one may have come another way
        (!well || tried.version == CURRENT).then_some(Went { version: tried.version, well })
    }

    /// Checks the file once more while nobody else can write to it, then starts it: `/P` shows only how far it
    /// is, `/UPDATE` keeps everything, `/R` opens the app again.
    pub fn start(&self, release: &Release) -> Result<()> {
        use sha2::{Digest, Sha256};
        use std::io::Read;
        let path = self.ready().join(SETUP);
        let mut open = fs::OpenOptions::new();
        #[cfg(windows)]
        std::os::windows::fs::OpenOptionsExt::share_mode(&mut open, 1);
        let mut file = open.read(true).open(&path)?;
        let (mut hash, mut buf, mut size) = (Sha256::new(), [0; 65536], 0);
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            size += n as u64;
            hash.update(&buf[..n]);
        }
        if release.verified(size, hash).is_err() {
            // it will be fetched again
            self.clear();
            return Err(invalid());
        }
        self.note(&Tried { version: release.version.clone(), told: false })?;
        let started = std::process::Command::new(&path).args(["/P", "/UPDATE", "/R"]).current_dir(&self.folder).spawn();
        started.map(drop).map_err(|_| Problem::new("update_launch"))
    }
}

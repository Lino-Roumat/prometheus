//! The zips the person gave to a project with a folder, as they are, so that all of what is in them can be put
//! there. They lie beside the saved data and not in it, or each daily copy would hold them again.

use crate::problem::{Problem, Result};
use crate::store::{Store, ZIP};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

/// The screen says the same, see src/chat/files.ts.
const LARGEST: u64 = 210 * 1024 * 1024;

pub struct Zips(pub PathBuf);

impl Zips {
    /// A zip comes in pieces, one after the other. `at` is where this one begins.
    pub fn add(&self, store: &Store, id: &str, at: u64, piece: &str, last: bool) -> Result<()> {
        // also makes sure that the id is one of ours, because it becomes a name on the disk
        if store.file(id)?.mime != ZIP {
            return Err(Problem::new("bad_file"));
        }
        fs::create_dir_all(&self.0)?;
        let part = self.0.join(format!("{id}.part"));
        let mut file = OpenOptions::new().create(true).write(true).truncate(at == 0).append(false).open(&part)?;
        let piece = STANDARD.decode(piece).map_err(|_| Problem::new("bad_file"))?;
        if file.metadata()?.len() != at || at + piece.len() as u64 > LARGEST {
            return Err(Problem::new("bad_file"));
        }
        std::io::Seek::seek(&mut file, std::io::SeekFrom::Start(at))?;
        file.write_all(&piece)?;
        drop(file);
        if last {
            fs::rename(part, self.at(id))?;
        }
        Ok(())
    }

    fn at(&self, id: &str) -> PathBuf {
        self.0.join(format!("{id}.zip"))
    }

    /// Those a chat can see, by name, the newest first.
    pub fn of(&self, store: &Store, chat: &str, project: &str) -> Result<Vec<(String, PathBuf)>> {
        let all = store.zips_of(chat, project)?;
        Ok(all.into_iter().map(|(id, name)| (name, self.at(&id))).filter(|(_, at)| at.is_file()).collect())
    }

    /// Drops those whose chat or project is gone.
    pub fn tidy(&self, store: &Store) {
        for file in fs::read_dir(&self.0).into_iter().flatten().flatten() {
            let id = file.path().file_stem().unwrap_or_default().to_string_lossy().to_string();
            if matches!(store.has_file(&id), Ok(false)) {
                let _ = fs::remove_file(file.path());
            }
        }
    }
}

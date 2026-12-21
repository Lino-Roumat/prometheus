use super::{new_id, Store};
use crate::problem::{Problem, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

/// The largest single file, so one picture cannot make every daily copy huge.
const MAX_BYTES: usize = 20 * 1024 * 1024;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct FileInfo {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub size: i64,
}

#[derive(Deserialize)]
pub struct NewFile {
    pub name: String,
    pub mime: String,
    pub size: i64,
    /// Words, for documents and code.
    pub text: Option<String>,
    /// Base64, for pictures.
    pub data: Option<String>,
}

pub struct StoredFile {
    pub info: FileInfo,
    pub mime: String,
    pub text: Option<String>,
    pub data: Option<Vec<u8>>,
}

impl Store {
    pub fn add_file(&self, f: NewFile) -> Result<FileInfo> {
        let data = match &f.data {
            Some(d) => Some(STANDARD.decode(d).map_err(|_| Problem::new("bad_file"))?),
            None => None,
        };
        let kind = match (&data, &f.text) {
            (Some(_), None) if f.mime.starts_with("image/") => "image",
            (None, Some(_)) => "text",
            _ => return Err(Problem::new("bad_file")),
        };
        if data.as_ref().map_or(0, Vec::len).max(f.text.as_ref().map_or(0, String::len)) > MAX_BYTES {
            return Err(Problem::new("file_too_big"));
        }
        let id = new_id();
        self.db().execute(
            "INSERT INTO files (id, name, kind, mime, size, text, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, f.name, kind, f.mime, f.size, f.text, data],
        )?;
        Ok(FileInfo { id, name: f.name, kind: kind.into(), size: f.size })
    }

    pub fn file(&self, id: &str) -> Result<StoredFile> {
        Ok(self.db().query_row("SELECT id, name, kind, size, mime, text, data FROM files WHERE id = ?1", [id], |r| {
            Ok(StoredFile {
                info: FileInfo { id: r.get(0)?, name: r.get(1)?, kind: r.get(2)?, size: r.get(3)? },
                mime: r.get(4)?,
                text: r.get(5)?,
                data: r.get(6)?,
            })
        })?)
    }

    /// The picture as a `data:` address the interface can show.
    pub fn picture(&self, id: &str) -> Result<String> {
        let f = self.file(id)?;
        let data = f.data.ok_or_else(|| Problem::new("not_found"))?;
        Ok(format!("data:{};base64,{}", f.mime, STANDARD.encode(data)))
    }
}

pub(super) fn of_message(db: &Connection, message_id: &str) -> Result<Vec<FileInfo>> {
    let mut q = db.prepare_cached(
        "SELECT f.id, f.name, f.kind, f.size FROM message_files m JOIN files f ON f.id = m.file_id WHERE m.message_id = ?1 ORDER BY m.position",
    )?;
    let rows = q
        .query_map([message_id], |r| Ok(FileInfo { id: r.get(0)?, name: r.get(1)?, kind: r.get(2)?, size: r.get(3)? }))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

pub(super) fn attach(db: &Connection, message_id: &str, files: &[String]) -> Result<()> {
    for (n, id) in files.iter().enumerate() {
        db.execute("INSERT INTO message_files (message_id, file_id, position) VALUES (?1, ?2, ?3)", params![message_id, id, n as i64])?;
    }
    Ok(())
}

pub(super) fn drop_unused(db: &Connection) -> Result<()> {
    db.execute("DELETE FROM files WHERE id NOT IN (SELECT file_id FROM message_files)", [])?;
    Ok(())
}

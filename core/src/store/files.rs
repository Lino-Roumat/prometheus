use super::links::{self, Link};
use super::zipped::{Zip, ZIP};
use super::{new_id, Store};
use crate::problem::{Problem, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};

/// The largest single file, so one picture cannot make every daily copy huge.
pub(super) const MAX_BYTES: usize = 20 * 1024 * 1024;

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub size: i64,
    /// For a zip: how many of its files can be read, and how many there are.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inside: Option<(i64, i64)>,
    /// How many older versions there are, from before a model changed it.
    #[serde(skip_serializing_if = "is_none")]
    pub versions: i64,
    /// When its words were last changed. Other than before means that there is something new to read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed_at: Option<i64>,
    /// Where it came from, when it was not from the person's PC.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<Link>,
}

fn is_none(n: &i64) -> bool {
    *n == 0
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
    /// What was found in a zip.
    pub zip: Option<Zip>,
    /// The zip itself follows, for a project with a folder. There it is worth something without words in it too.
    #[serde(default)]
    pub follows: bool,
}

pub struct StoredFile {
    pub info: FileInfo,
    pub mime: String,
    pub text: Option<String>,
    pub data: Option<Vec<u8>>,
    pub zip: Option<Zip>,
}

impl StoredFile {
    /// Its words, each with the name it has for the model. A picture has none. Of a zip these are all its files.
    pub fn texts(&self) -> Vec<(String, String)> {
        match (&self.zip, &self.text) {
            (Some(z), _) => z.files.iter().map(|f| (format!("{}/{}", self.info.name, f.name), f.text.clone())).collect(),
            (None, Some(t)) => vec![(self.info.name.clone(), t.clone())],
            _ => vec![],
        }
    }
}

impl Store {
    pub fn add_file(&self, f: NewFile) -> Result<FileInfo> {
        let zip = f.zip.map(|z| z.checked(f.follows)).transpose()?;
        let inside = zip.as_ref().map(Zip::count);
        // the zip itself is not kept here, only the words in it, see core/src/agent/zips.rs
        let (mime, text) = match &zip {
            Some(z) => (ZIP.into(), Some(serde_json::to_string(z)?)),
            None if f.mime == ZIP => return Err(Problem::new("bad_file")),
            None => (f.mime, f.text),
        };
        let data = match &f.data {
            Some(d) => Some(STANDARD.decode(d).map_err(|_| Problem::new("bad_file"))?),
            None => None,
        };
        let kind = match (&data, &text) {
            (Some(_), None) if mime.starts_with("image/") => "image",
            (None, Some(_)) => "text",
            _ => return Err(Problem::new("bad_file")),
        };
        if data.as_ref().map_or(0, Vec::len).max(text.as_ref().map_or(0, String::len)) > MAX_BYTES {
            return Err(Problem::new("file_too_big"));
        }
        let id = new_id();
        self.db().execute(
            "INSERT INTO files (id, name, kind, mime, size, text, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, f.name, kind, mime, f.size, text, data],
        )?;
        Ok(FileInfo { id, name: f.name, kind: kind.into(), size: f.size, inside, ..FileInfo::default() })
    }

    pub fn file(&self, id: &str) -> Result<StoredFile> {
        let sql = format!("SELECT f.id, f.name, f.kind, f.size, f.mime, f.text, f.data, f.changed_at, (SELECT count(*) FROM file_versions WHERE file_id = f.id), {} FROM files f LEFT JOIN links l ON l.file_id = f.id WHERE f.id = ?1", links::COLUMNS);
        let mut file = self.db().query_row(&sql, [id], |r| {
            Ok(StoredFile {
                info: FileInfo { id: r.get(0)?, name: r.get(1)?, kind: r.get(2)?, size: r.get(3)?, inside: None, changed_at: r.get(7)?, versions: r.get(8)?, link: links::read(r, 9)? },
                mime: r.get(4)?,
                text: r.get(5)?,
                data: r.get(6)?,
                zip: None,
            })
        })?;
        if file.mime == ZIP {
            let zip: Zip = serde_json::from_str(&file.text.take().unwrap_or_default())?;
            file.info.inside = Some(zip.count());
            file.zip = Some(zip);
        }
        Ok(file)
    }

    pub fn has_file(&self, id: &str) -> Result<bool> {
        Ok(self.db().query_row("SELECT EXISTS (SELECT 1 FROM files WHERE id = ?1)", [id], |r| r.get(0))?)
    }

    /// The zips given in a chat or to its project, the newest first: their ids and names.
    pub fn zips_of(&self, chat: &str, project: &str) -> Result<Vec<(String, String)>> {
        let sql = "SELECT f.id, f.name, m.created_at AS at FROM message_files x JOIN messages m ON m.id = x.message_id JOIN files f ON f.id = x.file_id WHERE m.chat_id = ?1 AND f.mime = ?3
            UNION SELECT f.id, f.name, p.created_at FROM project_files p JOIN files f ON f.id = p.file_id WHERE p.project_id = ?2 AND f.mime = ?3 ORDER BY at DESC";
        Ok(self.db().prepare_cached(sql)?.query_map([chat, project, ZIP], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?)
    }

    /// The picture as a `data:` address the interface can show.
    pub fn picture(&self, id: &str) -> Result<String> {
        let f = self.file(id)?;
        let data = f.data.ok_or_else(|| Problem::new("not_found"))?;
        Ok(format!("data:{};base64,{}", f.mime, STANDARD.encode(data)))
    }
}

/// What a list of files says of each. A zip is only counted, so its words are not read for that.
const ABOUT: &str = "f.id, f.name, f.kind, f.size,
    CASE f.mime WHEN 'application/zip' THEN json_array_length(f.text, '$.files') END,
    CASE f.mime WHEN 'application/zip' THEN json_array_length(f.text, '$.left') + json_array_length(f.text, '$.secret') END,
    (SELECT count(*) FROM file_versions v WHERE v.file_id = f.id), f.changed_at";

fn info(r: &Row) -> rusqlite::Result<FileInfo> {
    let (read, left): (Option<i64>, Option<i64>) = (r.get(4)?, r.get(5)?);
    Ok(FileInfo { id: r.get(0)?, name: r.get(1)?, kind: r.get(2)?, size: r.get(3)?, inside: read.zip(left).map(|(read, left)| (read, read + left)), versions: r.get(6)?, changed_at: r.get(7)?, link: links::read(r, 8)? })
}

pub(super) fn of_message(db: &Connection, message_id: &str) -> Result<Vec<FileInfo>> {
    let mut q = db.prepare_cached(&format!(
        "SELECT {ABOUT}, {} FROM message_files m JOIN files f ON f.id = m.file_id LEFT JOIN links l ON l.file_id = f.id WHERE m.message_id = ?1 ORDER BY m.position",
        links::COLUMNS,
    ))?;
    let rows = q.query_map([message_id], info)?.collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

pub(super) fn of_project(db: &Connection, project_id: &str) -> Result<Vec<FileInfo>> {
    let mut q = db.prepare_cached(&format!(
        "SELECT {ABOUT}, {} FROM project_files p JOIN files f ON f.id = p.file_id LEFT JOIN links l ON l.file_id = f.id WHERE p.project_id = ?1 ORDER BY p.created_at, p.rowid",
        links::COLUMNS,
    ))?;
    let rows = q.query_map([project_id], info)?.collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

pub(super) fn of_chat(db: &Connection, chat_id: &str) -> Result<Vec<String>> {
    let mut q = db.prepare("SELECT DISTINCT f.file_id FROM message_files f JOIN messages m ON m.id = f.message_id WHERE m.chat_id = ?1")?;
    let mut rows = q.query_map([chat_id], |r| r.get(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
    rows.extend(links::of_chat(db, chat_id)?);
    Ok(rows)
}

pub(super) fn attach(db: &Connection, message_id: &str, files: &[String]) -> Result<()> {
    for (n, id) in files.iter().enumerate() {
        db.execute("INSERT INTO message_files (message_id, file_id, position) VALUES (?1, ?2, ?3)", params![message_id, id, n as i64])?;
    }
    Ok(())
}

/// A change to a creation stays with it when the chat that made the change is gone.
const UNUSED: &str = "id NOT IN (SELECT file_id FROM message_files) AND id NOT IN (SELECT file_id FROM project_files)
    AND id NOT IN (SELECT l.file_id FROM links l JOIN messages m ON m.id = l.answer_id WHERE l.act = 'changed')";

/// Drops those of these files that nothing needs any more. Others may be waiting in a message box.
pub(super) fn drop_unused(db: &Connection, these: &[String]) -> Result<()> {
    let mut q = db.prepare(&format!("DELETE FROM files WHERE id = ?1 AND {UNUSED}"))?;
    for id in these {
        q.execute([id])?;
    }
    Ok(())
}

/// Only at start, when no message box can hold a file yet.
pub(super) fn drop_all_unused(db: &Connection) -> Result<()> {
    db.execute(&format!("DELETE FROM files WHERE {UNUSED}"), [])?;
    Ok(())
}

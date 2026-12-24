use super::{files, new_id, now, search, FileInfo, Store};
use crate::problem::{Problem, Result};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

/// A repository on GitHub that a project's folder is a copy of.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Repo {
    /// Its owner and its name, such as "lino/boat".
    pub name: String,
    /// The branch everything comes together in.
    pub main: String,
    pub private: bool,
    /// Nothing in it can change until the person opens it again.
    #[serde(default)]
    pub archived: bool,
    /// The pull request the folder was last on.
    pub pull: Option<Pull>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Pull {
    pub number: u64,
    pub title: String,
    pub branch: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub about: String,
    pub instructions: String,
    pub icon: String,
    pub colour: String,
    pub pinned: bool,
    pub created_at: i64,
    pub updated_at: i64,
    /// Where its own files are on this PC, if the person chose a folder.
    pub folder: Option<String>,
    pub repo: Option<Repo>,
    pub files: Vec<FileInfo>,
    /// The person put it away, with everything in it.
    pub archived: bool,
}

/// Only what is given is changed.
#[derive(Serialize, Deserialize, Default, Debug, Clone, PartialEq)]
#[serde(default)]
pub struct ProjectChange {
    pub name: Option<String>,
    pub about: Option<String>,
    pub instructions: Option<String>,
    pub icon: Option<String>,
    pub colour: Option<String>,
    pub pinned: Option<bool>,
    pub archived: Option<bool>,
}

const COLUMNS: &str = "id, name, about, instructions, icon, colour, pinned, created_at, updated_at, folder, repo, archived";

fn read(r: &Row) -> rusqlite::Result<Project> {
    Ok(Project {
        id: r.get(0)?,
        name: r.get(1)?,
        about: r.get(2)?,
        instructions: r.get(3)?,
        icon: r.get(4)?,
        colour: r.get(5)?,
        pinned: r.get(6)?,
        created_at: r.get(7)?,
        updated_at: r.get(8)?,
        folder: r.get(9)?,
        repo: r.get::<_, Option<String>>(10)?.and_then(|t| serde_json::from_str(&t).ok()),
        files: vec![],
        archived: r.get(11)?,
    })
}

fn load(db: &Connection, id: &str) -> Result<Project> {
    let mut p = db.query_row(&format!("SELECT {COLUMNS} FROM projects WHERE id = ?1"), [id], read)?;
    p.files = files::of_project(db, id)?;
    Ok(p)
}

fn name(c: &ProjectChange) -> Option<&str> {
    c.name.as_deref().map(str::trim).filter(|n| !n.is_empty())
}

impl Store {
    pub fn projects(&self) -> Result<Vec<Project>> {
        let db = self.db();
        let ids: Vec<String> = db
            .prepare("SELECT id FROM projects ORDER BY updated_at DESC, id")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        ids.iter().map(|id| load(&db, id)).collect()
    }

    pub fn project(&self, id: &str) -> Result<Project> {
        load(&self.db(), id)
    }

    pub fn new_project(&self, c: &ProjectChange) -> Result<Project> {
        let name = name(c).ok_or_else(|| Problem::new("bad_request"))?;
        let (id, t) = (new_id(), now());
        {
            let db = self.db();
            db.execute(
                "INSERT INTO projects (id, name, icon, colour, created_at, updated_at) VALUES (?1, ?2, 'cube', 'green', ?3, ?3)",
                params![id, name, t],
            )?;
        }
        self.change_project(&id, c)
    }

    pub fn change_project(&self, id: &str, c: &ProjectChange) -> Result<Project> {
        let db = self.db();
        let trimmed = |t: &Option<String>| t.as_deref().map(|t| t.trim().to_string());
        // pinning is not work on the project, so it keeps its place in the list
        let work = c.name.is_some() || c.about.is_some() || c.instructions.is_some();
        db.execute(
            "UPDATE projects SET name = coalesce(?2, name), about = coalesce(?3, about), instructions = coalesce(?4, instructions),
             icon = coalesce(?5, icon), colour = coalesce(?6, colour), pinned = coalesce(?7, pinned),
             archived = coalesce(?10, archived), updated_at = CASE WHEN ?8 THEN ?9 ELSE updated_at END WHERE id = ?1",
            params![id, name(c), trimmed(&c.about), trimmed(&c.instructions), c.icon, c.colour, c.pinned, work, now(), c.archived],
        )?;
        // its main chat goes by the name of the project
        if let Some(name) = name(c) {
            let main: Option<String> = db.query_row("SELECT id FROM chats WHERE project_id = ?1 AND main = 1", [id], |r| r.get(0)).optional()?;
            if let Some(chat) = main {
                db.execute("UPDATE chats SET title = ?2 WHERE id = ?1", params![chat, name])?;
                search::index_title(&db, &chat, name)?;
            }
        }
        load(&db, id)
    }

    /// Its instructions and files go. Its chats stay, each one as an ordinary chat.
    pub fn delete_project(&self, id: &str) -> Result<()> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let had: Vec<String> = files::of_project(&tx, id)?.into_iter().map(|f| f.id).collect();
        tx.execute("UPDATE chats SET main = 0 WHERE project_id = ?1", [id])?;
        tx.execute("DELETE FROM projects WHERE id = ?1", [id])?;
        files::drop_unused(&tx, &had)?;
        tx.commit()?;
        Ok(())
    }

    /// `None` takes the link away. The folder itself is never touched. Another folder is no longer known to
    /// belong to a repository.
    pub fn set_project_folder(&self, id: &str, folder: Option<&str>) -> Result<Project> {
        let db = self.db();
        db.execute("UPDATE projects SET repo = CASE WHEN folder IS ?2 THEN repo END, folder = ?2, updated_at = ?3 WHERE id = ?1", params![id, folder, now()])?;
        load(&db, id)
    }

    pub fn set_project_repo(&self, id: &str, repo: Option<&Repo>) -> Result<Project> {
        let db = self.db();
        let about = repo.map(serde_json::to_string).transpose()?;
        db.execute("UPDATE projects SET repo = ?2 WHERE id = ?1", params![id, about])?;
        load(&db, id)
    }

    pub fn add_project_file(&self, id: &str, file: &str) -> Result<Project> {
        let mut db = self.db();
        let tx = db.transaction()?;
        tx.execute("INSERT INTO project_files (project_id, file_id, created_at) VALUES (?1, ?2, ?3)", params![id, file, now()])?;
        tx.execute("UPDATE projects SET updated_at = ?2 WHERE id = ?1", params![id, now()])?;
        let p = load(&tx, id)?;
        tx.commit()?;
        Ok(p)
    }

    pub fn remove_project_file(&self, id: &str, file: &str) -> Result<Project> {
        let mut db = self.db();
        let tx = db.transaction()?;
        tx.execute("DELETE FROM project_files WHERE project_id = ?1 AND file_id = ?2", params![id, file])?;
        files::drop_unused(&tx, &[file.to_string()])?;
        let p = load(&tx, id)?;
        tx.commit()?;
        Ok(p)
    }
}

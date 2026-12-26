//! Changing the words of a file, with everything it said before.

use super::files::MAX_BYTES;
use super::{new_id, now, Store};
use crate::problem::{Problem, Result};
use rusqlite::{params, Connection, OptionalExtension};

/// The oldest go first. Each one is as long as the file was.
const KEPT: i64 = 50;

fn newest(db: &Connection, file: &str) -> Result<Option<(String, String)>> {
    Ok(db.query_row("SELECT id, answer_id FROM file_versions WHERE file_id = ?1 ORDER BY rowid DESC LIMIT 1", [file], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
}

/// The time also tells the screens apart what they have from what is new, so it always moves on.
const WRITE: &str = "UPDATE files SET text = ?2, size = ?3, changed_at = max(?4, coalesce(changed_at, 0) + 1) WHERE id = ?1";

impl Store {
    /// Puts other words into a file that says `before`. Returns the version that takes them out again, or None when
    /// the file says something else by now.
    pub fn rewrite_file(&self, file: &str, before: &str, words: &str, answer: &str) -> Result<Option<String>> {
        if words.len() > MAX_BYTES {
            return Err(Problem::new("file_too_big"));
        }
        let mut db = self.db();
        let tx = db.transaction()?;
        let is: String = tx.query_row("SELECT text FROM files WHERE id = ?1 AND text IS NOT NULL", [file], |r| r.get(0))?;
        if is != before {
            return Ok(None);
        }
        let version = match newest(&tx, file)? {
            Some((id, by)) if by == answer => id,
            _ => {
                let id = new_id();
                tx.execute("INSERT INTO file_versions (id, file_id, answer_id, created_at, text) VALUES (?1, ?2, ?3, ?4, ?5)", params![id, file, answer, now(), before])?;
                tx.execute("DELETE FROM file_versions WHERE file_id = ?1 AND rowid NOT IN (SELECT rowid FROM file_versions WHERE file_id = ?1 ORDER BY rowid DESC LIMIT ?2)", params![file, KEPT])?;
                id
            }
        };
        tx.execute(WRITE, params![file, words, words.len() as i64, now()])?;
        tx.commit()?;
        Ok(Some(version))
    }

    /// Takes back what one answer changed. False when the file was changed again since.
    pub fn take_back_file(&self, file: &str, version: &str) -> Result<bool> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let text: String = tx.query_row("SELECT text FROM file_versions WHERE id = ?1 AND file_id = ?2", [version, file], |r| r.get(0))?;
        if newest(&tx, file)?.is_none_or(|(id, _)| id != version) {
            return Ok(false);
        }
        tx.execute("DELETE FROM file_versions WHERE id = ?1", [version])?;
        tx.execute(WRITE, params![file, text, text.len() as i64, now()])?;
        tx.commit()?;
        Ok(true)
    }

    /// Stream previous contents oldest first, keeping just one version in memory.
    pub(crate) fn export_versions(&self, file: &str, mut save: impl FnMut(&str, &str, i64, &str) -> Result<()>) -> Result<()> {
        let db = self.db();
        let mut q = db.prepare_cached("SELECT id, answer_id, created_at, text FROM file_versions WHERE file_id = ?1 ORDER BY rowid")?;
        let mut rows = q.query([file])?;
        while let Some(r) = rows.next()? {
            save(&r.get::<_, String>(0)?, &r.get::<_, String>(1)?, r.get(2)?, &r.get::<_, String>(3)?)?;
        }
        Ok(())
    }

    /// What a file said in an older version, counted from 0, the oldest.
    pub fn older_words(&self, file: &str, n: i64) -> Result<String> {
        Ok(self.db().query_row("SELECT text FROM file_versions WHERE file_id = ?1 ORDER BY rowid LIMIT 1 OFFSET ?2", params![file, n], |r| r.get(0))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::NewFile;

    #[test]
    fn what_a_file_said_before_stays() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(&folder.path().join("a.db")).unwrap();
        let new = NewFile { name: "plan.md".into(), mime: "text/plain".into(), size: 3, text: Some("one".into()), data: None, zip: None, follows: false };
        let id = store.add_file(new).unwrap().id;
        let is = || store.file(&id).map(|f| (f.text.unwrap(), f.info.versions)).unwrap();
        let first = store.rewrite_file(&id, "one", "two", "a").unwrap().unwrap();
        // what one answer does is one step
        assert_eq!(store.rewrite_file(&id, "two", "three", "a").unwrap().as_ref(), Some(&first));
        let times = store.file(&id).unwrap().info.changed_at;
        let second = store.rewrite_file(&id, "three", "four", "b").unwrap().unwrap();
        assert!(store.file(&id).unwrap().info.changed_at > times);
        assert_eq!((is(), store.older_words(&id, 0).unwrap(), store.older_words(&id, 1).unwrap()), (("four".into(), 2), "one".into(), "three".into()));
        // somebody was quicker
        assert_eq!(store.rewrite_file(&id, "three", "five", "c").unwrap(), None);
        // newer work is worth more, and goes first
        assert!(!store.take_back_file(&id, &first).unwrap());
        assert!(store.take_back_file(&id, &second).unwrap() && store.take_back_file(&id, &first).unwrap());
        assert_eq!(is(), ("one".into(), 0));
        assert_eq!(store.take_back_file(&id, &first).unwrap_err().code, "not_found");
        for n in 0..KEPT + 5 {
            store.rewrite_file(&id, &is().0, &format!("{n}"), &format!("{n}")).unwrap();
        }
        assert_eq!((is().1, store.older_words(&id, 0).unwrap()), (KEPT, "4".into()));
    }
}

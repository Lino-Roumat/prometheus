use super::Store;
use crate::problem::Result;
use rusqlite::{params, OptionalExtension};
use serde_json::{Map, Value};

impl Store {
    /// The person's own choices. What the app remembers for itself is left out.
    pub fn settings(&self) -> Result<Value> {
        let db = self.db();
        let mut q = db.prepare("SELECT key, value FROM settings")?;
        let mut out = Map::new();
        for row in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (k, v) = row?;
            if k == "back" || k.starts_with(super::PRIVATE) {
                continue;
            }
            out.insert(k, serde_json::from_str(&v)?);
        }
        Ok(Value::Object(out))
    }

    pub fn setting(&self, key: &str) -> Result<Option<Value>> {
        let text: Option<String> = self.db().query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).optional()?;
        Ok(match text {
            Some(t) => Some(serde_json::from_str(&t)?),
            None => None,
        })
    }

    /// As if it had never been chosen.
    pub fn drop_setting(&self, key: &str) -> Result<()> {
        self.db().execute("DELETE FROM settings WHERE key = ?1", [key])?;
        Ok(())
    }

    pub fn set_setting(&self, key: &str, value: &Value) -> Result<()> {
        self.db().execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value.to_string()],
        )?;
        Ok(())
    }
}

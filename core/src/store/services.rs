use super::{now, Store};
use crate::models::Model;
use crate::problem::Result;
use rusqlite::params;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Service {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub url: String,
}

impl Store {
    pub fn services(&self) -> Result<Vec<Service>> {
        let db = self.db();
        let mut q = db.prepare("SELECT id, kind, name, url FROM services ORDER BY created_at, id")?;
        let rows = q
            .query_map([], |r| Ok(Service { id: r.get(0)?, kind: r.get(1)?, name: r.get(2)?, url: r.get(3)? }))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn save_service(&self, s: &Service) -> Result<()> {
        self.db().execute(
            "INSERT INTO services (id, kind, name, url, created_at) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (id) DO UPDATE SET name = excluded.name, url = excluded.url",
            params![s.id, s.kind, s.name, s.url, now()],
        )?;
        Ok(())
    }

    pub fn remove_service(&self, id: &str) -> Result<()> {
        self.db().execute("DELETE FROM services WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn chosen_models(&self, service_id: &str) -> Result<Vec<Model>> {
        let db = self.db();
        let mut q = db.prepare("SELECT about FROM chosen_models WHERE service_id = ?1 ORDER BY model_id")?;
        let rows: Vec<String> = q.query_map([service_id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(rows.iter().filter_map(|t| serde_json::from_str(t).ok()).collect())
    }

    pub fn choose_model(&self, service_id: &str, model: &Model, chosen: bool) -> Result<()> {
        let db = self.db();
        if chosen {
            db.execute(
                "INSERT OR REPLACE INTO chosen_models (service_id, model_id, about) VALUES (?1, ?2, ?3)",
                params![service_id, model.id, serde_json::to_string(model)?],
            )?;
        } else {
            db.execute("DELETE FROM chosen_models WHERE service_id = ?1 AND model_id = ?2", params![service_id, model.id])?;
        }
        Ok(())
    }

    pub fn favourites(&self) -> Result<Vec<String>> {
        let db = self.db();
        let mut q = db.prepare("SELECT model FROM favourites")?;
        let rows = q.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn set_favourite(&self, model: &str, on: bool) -> Result<()> {
        let sql = if on { "INSERT OR IGNORE INTO favourites (model) VALUES (?1)" } else { "DELETE FROM favourites WHERE model = ?1" };
        self.db().execute(sql, [model])?;
        Ok(())
    }
}

//! What models made. Only the screen can find these in the answers (`src/panel/find.ts`), so it is asked: any
//! screen that is open, on the PC or a phone.

use crate::events::{Event, Tell};
use crate::problem::{Problem, Result};
use crate::store::new_id;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::oneshot;

/// Reading through thousands of answers takes a moment.
const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Creation {
    pub id: String,
    pub name: String,
    /// "App or page", "Diagram" or "Document", as the screen calls it.
    pub kind: String,
    pub chat_id: String,
    /// When its last version was written.
    pub at: i64,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub archived: bool,
}

#[derive(Default)]
pub struct Creations(Mutex<HashMap<String, oneshot::Sender<Vec<Creation>>>>);

impl Creations {
    pub async fn all(&self, tell: &Tell) -> Result<Vec<Creation>> {
        let (id, (send, found)) = (new_id(), oneshot::channel());
        self.0.lock().unwrap_or_else(|e| e.into_inner()).insert(id.clone(), send);
        tell(Event::Creations { ask: id.clone() });
        let found = tokio::time::timeout(PATIENCE, found).await;
        self.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
        found.ok().and_then(|f| f.ok()).ok_or_else(|| Problem::new("no_screen"))
    }

    /// What a screen found. The first one to answer counts.
    pub fn found(&self, ask: &str, all: Vec<Creation>) {
        if let Some(send) = self.0.lock().unwrap_or_else(|e| e.into_inner()).remove(ask) {
            let _ = send.send(all);
        }
    }
}

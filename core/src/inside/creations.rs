//! What models made. Only the screen can find these in the answers (`src/panel/find.ts`), so it is asked.

use serde::Deserialize;
use std::time::Duration;

/// Reading through thousands of answers takes a moment.
pub const PATIENCE: Duration = Duration::from_secs(20);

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

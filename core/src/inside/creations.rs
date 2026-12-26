//! What models made. Only the screen can find these in the answers (`src/panel/find.ts`), so it is asked.

use serde::Deserialize;
use std::time::Duration;

/// Reading through thousands of answers takes a moment.
pub const PATIENCE: Duration = Duration::from_secs(20);
/// Before an answer begins, for the names of what was made in its project. Without a screen it goes on without them.
pub const SHORT: Duration = Duration::from_secs(5);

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
    /// It was changed in another chat than the one it was made in.
    #[serde(default)]
    pub shared: bool,
    /// "web", "diagram", "code" or "document".
    #[serde(default, rename = "is")]
    pub what: String,
    #[serde(default)]
    pub language: String,
    /// What it says now. Only of the one that was asked for.
    #[serde(default)]
    pub content: Option<String>,
}

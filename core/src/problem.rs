//! What went wrong, as a short code. The words the person reads live in the interface (`src/text`),
//! so every language is handled in one place. `detail` is the other program's own message, if any.

use rusqlite::ErrorCode;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub code: String,
    /// The app or service it is about, for example "Strata".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

pub type Result<T> = std::result::Result<T, Problem>;

impl Problem {
    pub fn new(code: &str) -> Self {
        Problem { code: code.into(), app: None, detail: None }
    }
    pub fn app(mut self, name: &str) -> Self {
        self.app = Some(name.into());
        self
    }
    pub fn detail(mut self, text: impl Into<String>) -> Self {
        let text = text.into().trim().chars().take(400).collect::<String>();
        self.detail = (!text.is_empty()).then_some(text);
        self
    }
    /// Removes a key from the message, in case a server repeats it.
    pub fn hide(mut self, key: Option<&str>) -> Self {
        if let (Some(d), Some(k)) = (&self.detail, key.filter(|k| !k.is_empty())) {
            self.detail = Some(d.replace(k, "[key]"));
        }
        self
    }
}

impl From<rusqlite::Error> for Problem {
    fn from(e: rusqlite::Error) -> Self {
        match e {
            rusqlite::Error::QueryReturnedNoRows => Problem::new("not_found"),
            e if matches!(e.sqlite_error_code(), Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)) => Problem::new("damaged").detail(e.to_string()),
            e => Problem::new("storage").detail(e.to_string()),
        }
    }
}

impl From<std::io::Error> for Problem {
    fn from(e: std::io::Error) -> Self {
        Problem::new("files").detail(e.to_string())
    }
}

impl From<serde_json::Error> for Problem {
    fn from(e: serde_json::Error) -> Self {
        Problem::new("bad_request").detail(e.to_string())
    }
}

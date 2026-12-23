//! Writing on GitHub: a comment, or a new issue. Always after the person said yes.

use super::GitHub;
use crate::problem::Result;
use crate::store::Repo;
use serde_json::{json, Value};

/// What a comment would be under.
pub struct Under {
    pub title: String,
    pub pull: bool,
}

impl GitHub {
    pub async fn under(&self, repo: &Repo, number: u64) -> Result<Under> {
        let it = self.api.get(&format!("/repos/{}/issues/{number}", repo.name)).await?;
        Ok(Under { title: it["title"].as_str().unwrap_or("").into(), pull: it["pull_request"].is_object() })
    }

    /// Answers with where it can be read.
    pub async fn comment(&self, repo: &Repo, number: u64, text: &str) -> Result<Value> {
        let made = self.api.post(&format!("/repos/{}/issues/{number}/comments", repo.name), &json!({ "body": text })).await?;
        Ok(json!({ "number": number, "url": made["html_url"] }))
    }

    pub async fn new_issue(&self, repo: &Repo, title: &str, text: &str) -> Result<Value> {
        let made = self.api.post(&format!("/repos/{}/issues", repo.name), &json!({ "title": title, "body": text })).await?;
        Ok(json!({ "number": made["number"], "url": made["html_url"] }))
    }
}

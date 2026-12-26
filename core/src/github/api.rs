//! Questions to GitHub. Every one goes through `send`, which adds the person's key and nothing else that is
//! theirs.

use super::sign_in::SignIn;
use super::Site;
use crate::problem::{Problem, Result};
use crate::wire::http;
use reqwest::{Method, Response, StatusCode};
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;

const LIMIT: Duration = Duration::from_secs(30);
const JSON: &str = "application/vnd.github+json";
const VERSION: &str = "2022-11-28";
/// As many as GitHub gives at once.
const PAGE: usize = 100;

pub struct Api {
    site: Site,
    sign_in: Arc<SignIn>,
}

impl Api {
    pub fn new(site: Site, sign_in: Arc<SignIn>) -> Api {
        Api { site, sign_in }
    }

    async fn send(&self, method: Method, path: &str, body: Option<&Value>) -> Result<Response> {
        let url = format!("{}{path}", self.site.api);
        let mut refused = None;
        loop {
            let key = self.sign_in.key(refused.as_deref()).await?;
            let mut q = http::client(&url, Some(LIMIT))?
                .request(method.clone(), &url)
                .bearer_auth(&key)
                .header("accept", JSON)
                .header("x-github-api-version", VERSION)
                .header("user-agent", super::AGENT);
            if let Some(b) = body {
                q = q.json(b);
            }
            let reply = q.send().await.map_err(super::silent)?;
            match reply.status() {
                // one new key, and if that one is refused as well the person has to sign in
                StatusCode::UNAUTHORIZED if refused.is_none() => refused = Some(key),
                s if s.is_success() || s.is_redirection() => return Ok(reply),
                _ => return Err(explain(reply).await.hide(Some(&key))),
            }
        }
    }

    pub async fn get(&self, path: &str) -> Result<Value> {
        read(self.send(Method::GET, path, None).await?).await
    }

    pub async fn post(&self, path: &str, body: &Value) -> Result<Value> {
        read(self.send(Method::POST, path, Some(body)).await?).await
    }

    pub async fn put(&self, path: &str, body: &Value) -> Result<Value> {
        read(self.send(Method::PUT, path, Some(body)).await?).await
    }

    pub async fn patch(&self, path: &str, body: &Value) -> Result<Value> {
        read(self.send(Method::PATCH, path, Some(body)).await?).await
    }

    /// Goes through the pages of a list until it ends or there are enough. `within` is where the list is.
    pub async fn list(&self, path: &str, within: Option<&str>, most: usize) -> Result<Vec<Value>> {
        let mut out: Vec<Value> = vec![];
        let sign = if path.contains('?') { '&' } else { '?' };
        for page in 1.. {
            let size = most.min(PAGE);
            let v = self.get(&format!("{path}{sign}per_page={size}&page={page}")).await?;
            let part = within.map_or(&v, |w| &v[w]).as_array().cloned().ok_or_else(|| Problem::new("github_partial"))?;
            let last = part.len() < size;
            out.extend(part);
            if last || out.len() >= most {
                break;
            }
        }
        out.truncate(most);
        Ok(out)
    }

    /// A partial list must never become a green check. Check the reported total on each page
    /// and reject duplicate records when new results move the page boundary.
    pub async fn checks(&self, path: &str, key: &str, identity: &str) -> Result<Vec<Value>> {
        let partial = || Problem::new("github_partial");
        let mut out = vec![];
        let mut seen = std::collections::HashSet::new();
        let mut expected = None;
        for page in 1..=30 {
            let mut v = self.get(&format!("{path}?per_page={PAGE}&page={page}")).await?;
            let total = v["total_count"].as_u64().ok_or_else(partial)?;
            if total > 30 * PAGE as u64 || expected.replace(total).is_some_and(|n| n != total) {
                return Err(partial());
            }
            let rows = v[key].as_array_mut().ok_or_else(partial)?;
            for item in rows.drain(..) {
                if item[identity].is_null() || !seen.insert(item[identity].to_string()) {
                    return Err(partial());
                }
                out.push(item);
            }
            if out.len() as u64 == total {
                return Ok(out);
            }
            if out.len() != page * PAGE || out.len() as u64 > total {
                return Err(partial());
            }
        }
        Err(partial())
    }

    /// What a check wrote. GitHub answers with the address of a file somewhere else, which gets no key.
    pub async fn log(&self, repo: &str, job: u64) -> Result<String> {
        let reply = self.send(Method::GET, &format!("/repos/{repo}/actions/jobs/{job}/logs"), None).await?;
        if !reply.status().is_redirection() {
            return reply.text().await.map_err(super::silent);
        }
        let to = reply.headers().get("location").and_then(|l| l.to_str().ok()).unwrap_or("");
        // plain http only between a test and itself
        if !to.starts_with("https://") && http::place_of(to) != http::place_of(&self.site.api) {
            return Err(Problem::new("github_trouble"));
        }
        let file = http::client(to, Some(LIMIT))?.get(to).header("user-agent", super::AGENT).send().await.map_err(super::silent)?;
        if !file.status().is_success() {
            return Err(Problem::new("github_missing"));
        }
        file.text().await.map_err(super::silent)
    }
}

async fn read(r: Response) -> Result<Value> {
    if !r.status().is_success() {
        return Err(Problem::new("github_missing"));
    }
    let text = r.text().await.map_err(super::silent)?;
    serde_json::from_str(&text).map_err(|_| Problem::new("github_trouble"))
}

async fn explain(r: Response) -> Problem {
    let status = r.status().as_u16();
    let none_left = r.headers().get("x-ratelimit-remaining").is_some_and(|n| n == "0") || r.headers().contains_key("retry-after");
    let v: Value = r.json().await.unwrap_or_default();
    // "Validation Failed" says little without the reasons under it
    let mut said: Vec<&str> = v["message"].as_str().into_iter().collect();
    said.extend(v["errors"].as_array().into_iter().flatten().filter_map(|e| e["message"].as_str().or(e.as_str())));
    let code = match status {
        401 => "github_signed_out",
        403 | 429 if none_left => "github_busy",
        429 => "github_busy",
        // "Repository was archived so is read-only."
        403 if said.iter().any(|s| s.contains("archived")) => "github_archived",
        403 => "github_not_allowed",
        404 | 410 => "github_missing",
        500.. => "github_trouble",
        _ => "github_refused",
    };
    Problem::new(code).detail(said.join(". "))
}

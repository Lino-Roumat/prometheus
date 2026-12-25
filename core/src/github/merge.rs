//! Merging a pull request. The person sees what it changes and how its tests went, and exactly that version is
//! merged: when something was added in the meantime, GitHub refuses.

use super::bring::on;
use super::bundle::One;
use super::look::{text, went_wrong};
use super::tools::Desk;
use super::why::{broke, together};
use super::GitHub;
use crate::agent::{is_secret, number, spec};
use crate::problem::{Problem, Result};
use crate::store::Repo;
use crate::tools::{At, Outcome, Tool, ToolSpec};
use async_trait::async_trait;
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

/// Files that are listed. A pull request with more says how many are missing.
const MOST: usize = 1000;
/// GitHub works out whether it can be merged only when somebody asks.
const TRIES: usize = 4;
const PAUSE: Duration = Duration::from_millis(1500);

/// A pull request that only needs the person's yes.
#[derive(PartialEq)]
struct Ready {
    base_sha: String,
    number: u64,
    title: String,
    url: String,
    by: String,
    into: String,
    /// The version the person sees.
    version: String,
    /// "merge", "squash" or "rebase".
    way: &'static str,
    /// The rules of the repository ask for something more first.
    blocked: bool,
    tests: Tests,
    files: Vec<One>,
    /// Files that are not listed.
    more: u64,
}

#[derive(Serialize, PartialEq)]
struct Tests {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    incomplete: Vec<String>,
    all: usize,
    waiting: usize,
    failed: Vec<String>,
}

/// GitHub's lines, written like the app writes its own.
fn lines(patch: &str) -> String {
    let mut out = String::new();
    for l in patch.lines().filter(|l| !l.starts_with('\\')) {
        match l.strip_prefix("@@ -") {
            // nothing is left out before the first line of a file
            Some(at) if out.is_empty() && matches!(at.split([',', ' ']).next(), Some("0" | "1")) => continue,
            Some(_) => out.push_str("..."),
            None => out.push_str(l),
        }
        out.push('\n');
    }
    out
}

fn one(f: &Value) -> One {
    let path = text(f, "filename").to_string();
    let (secret, moved) = (is_secret(&path), text(f, "status") == "renamed");
    let count = |key: &str| f[key].as_u64().unwrap_or(0) as usize;
    let (added, removed) = (count("additions"), count("deletions"));
    let same = moved && added + removed == 0;
    One {
        kind: match text(f, "status") {
            "added" | "copied" => "new",
            "removed" => "deleted",
            "renamed" => "moved",
            _ => "changed",
        },
        diff: f["patch"].as_str().map(lines).or(same.then(String::new)).filter(|_| !secret),
        path: if moved { format!("{} → {path}", text(f, "previous_filename")) } else { path },
        added,
        removed,
        secret,
        big: false,
    }
}

impl GitHub {
    async fn look_at_merge(&self, repo: &Repo, number: u64) -> Result<Ready> {
        let base = format!("/repos/{}", repo.name);
        let mut p = self.api.get(&format!("{base}/pulls/{number}")).await?;
        if p["state"] != "open" {
            return Err(Problem::new("github_over").detail(number.to_string()));
        }
        if p["draft"] == true {
            return Err(Problem::new("github_draft"));
        }
        for _ in 1..TRIES {
            if !p["mergeable"].is_null() {
                break;
            }
            tokio::time::sleep(PAUSE).await;
            p = self.api.get(&format!("{base}/pulls/{number}")).await?;
        }
        if p["mergeable"] == false {
            return Err(Problem::new("github_clash"));
        }
        let version = text(&p["head"], "sha").to_string();
        if version.is_empty() {
            return Err(Problem::new("github_trouble"));
        }
        let files = self.api.list(&format!("{base}/pulls/{number}/files"), None, MOST).await?;
        let (runs, _) = self.runs(repo, &version).await?;
        let about = self.api.get(&base).await?;
        let ways = [("allow_merge_commit", "merge"), ("allow_squash_merge", "squash"), ("allow_rebase_merge", "rebase")];
        Ok(Ready {
            base_sha: text(&p["base"], "sha").to_string(),
            number,
            title: text(&p, "title").into(),
            url: text(&p, "html_url").into(),
            by: text(&p["user"], "login").into(),
            into: text(&p["base"], "ref").into(),
            way: ways.iter().find(|(key, _)| about[*key] != false).map_or("merge", |(_, way)| way),
            blocked: p["mergeable_state"] == "blocked",
            tests: Tests {
                incomplete: runs.iter().filter(|r| super::look::incomplete(r))
                    .map(|r| format!("{} ({})", text(r, "name"), text(r, "conclusion"))).collect(),
                all: runs.len(),
                waiting: runs.iter().filter(|r| r["conclusion"].is_null()).count(),
                failed: runs.iter().filter(|r| went_wrong(r)).map(|r| text(r, "name").into()).collect(),
            },
            more: p["changed_files"].as_u64().unwrap_or(0).saturating_sub(files.len() as u64),
            files: files.iter().map(one).collect(),
            version,
        })
    }

    async fn merge(&self, repo: &Repo, r: &Ready) -> Result<()> {
        // The target or the checks can change while the confirmation is open.
        if &self.look_at_merge(repo, r.number).await? != r {
            return Err(Problem::new("github_moved"));
        }
        let path = format!("/repos/{}/pulls/{}", repo.name, r.number);
        let Err(p) = self.api.put(&format!("{path}/merge"), &json!({ "sha": r.version, "merge_method": r.way })).await else { return Ok(()) };
        // an answer can get lost on its way, so what GitHub has now decides
        let now = self.api.get(&path).await.unwrap_or_default();
        let same = text(&now["head"], "sha") == r.version;
        if now["merged"] == true && same {
            return Ok(());
        }
        let workflow = r.files.iter().any(|f| f.path.contains(".github/workflows/"));
        let code = match p.code.as_str() {
            _ if now.is_object() && !same => "github_moved",
            "github_not_allowed" if workflow => "github_workflow_merge",
            "github_refused" => "github_unmerged",
            other => other,
        };
        Err(Problem { code: code.into(), ..p })
    }
}

pub struct Merge(pub Arc<Desk>);

#[async_trait]
impl Tool for Merge {
    fn spec(&self) -> ToolSpec {
        let inputs = json!({ "number": { "type": "integer", "description": "The number of the pull request. Leave out for the one the folder is on." } });
        spec("merge_pull_request", "Merges an open pull request, so that it becomes part of the main version on GitHub. Only when the person asked for it. They see it first and decide.", inputs, &[])
    }
    // it can be right again after a repair
    fn repeats(&self) -> bool {
        true
    }
    fn starting(&self, inputs: &Value) -> Value {
        json!({ "number": number(inputs, "number") })
    }
    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let (d, mut shown) = (&self.0, self.starting(&inputs));
        let folder = d.folder();
        let repo = d.project().repo.unwrap_or_else(|| d.repo.clone());
        let here = on(&repo, folder.as_ref().and_then(|f| f.branch()).as_deref()).map(|p| p.number);
        let Some(n) = number(&inputs, "number").map(|n| n as u64).or(here) else {
            return Outcome::failed("Give the number of the pull request.", shown);
        };
        shown["number"] = json!(n);
        let ready = match d.github.look_at_merge(&repo, n).await {
            Ok(r) => r,
            Err(p) => return broke(p, shown),
        };
        // easily forgotten, and then missing in the main version
        let left = folder.filter(|_| here == Some(n)).and_then(|f| f.here(&repo.main).ok()).map_or(0, |h| h.changed);
        shown = together(shown, &json!({ "repo": repo.name, "title": ready.title, "url": ready.url }));
        let mut question = shown.clone();
        question["ask"] = json!({
            "what": "merge", "private": repo.private, "into": ready.into, "by": ready.by, "tests": ready.tests, "blocked": ready.blocked,
            "files": ready.files, "more": ready.more, "left": left,
        });
        let reply = at.ask(question).await;
        if !reply.yes {
            return Outcome::refused(&reply, shown);
        }
        // once begun it ends, so that it is never unclear whether it was merged
        let github = d.github.clone();
        let (said, url) = (format!("Pull request #{n} is merged into {}: {}.", ready.into, ready.url), ready.url.clone());
        let done = tokio::spawn(async move { github.merge(&repo, &ready).await });
        match done.await.unwrap_or_else(|e| Err(Problem::new("github_trouble").detail(e.to_string()))) {
            Ok(()) => Outcome::done(format!("{said} The project's folder is still as it was. Before you work on, use get_latest with \"main\"."), together(shown, &json!({ "sent": true, "url": url }))),
            Err(p) => broke(p, shown),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_reads_like_the_ones_of_the_app() {
        assert_eq!(lines("@@ -1,2 +1,2 @@\n-a\n+b\n c\n@@ -10,2 +10,3 @@ fn main\n x\n+y\n\\ No newline at end of file"), "-a\n+b\n c\n...\n x\n+y\n");
        assert_eq!(lines("@@ -12 +12 @@\n-a"), "...\n-a\n");
        assert_eq!(lines("@@ -0,0 +1 @@\n+a"), "+a\n");
    }

    #[test]
    fn files_that_may_hold_passwords_are_named_but_not_shown() {
        let f = one(&json!({ "filename": ".env", "status": "added", "additions": 1, "deletions": 0, "patch": "@@ -0,0 +1 @@\n+KEY=1" }));
        assert_eq!((f.kind, f.secret, f.diff), ("new", true, None));
        let moved = one(&json!({ "filename": "b.js", "previous_filename": "a.js", "status": "renamed", "additions": 0, "deletions": 0 }));
        assert_eq!((moved.path.as_str(), moved.diff.as_deref()), ("a.js → b.js", Some("")));
    }
}

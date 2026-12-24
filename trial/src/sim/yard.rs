//! The part of the pretend GitHub that is about whole repositories, and merging.

use super::github::{give, missing, no, Answer, Shared};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::Json;
use serde_json::{json, Value};

type Named = Path<(String, String)>;

pub fn repo(name: &str, private: bool) -> Value {
    let boat = name == "lino/boat";
    json!({
        "full_name": name, "default_branch": "main", "private": private, "archived": false, "description": if boat { json!("A small boat") } else { Value::Null },
        "pushed_at": if boat { "2026-12-22T10:00:00Z" } else { "2026-11-02T10:00:00Z" }, "html_url": format!("https://github.com/{name}"),
        "stargazers_count": if boat { 0 } else { 12 }, "forks_count": if boat { 0 } else { 2 }, "permissions": { "admin": true },
    })
}

/// What the test wants to happen to the next change. `Ok(true)` means it is done, but the answer gets lost.
fn next(s: &Shared) -> Result<bool, axum::response::Response> {
    match s.now.lock().unwrap().refuses.take() {
        Some((200, _)) => Ok(true),
        Some((status, why)) => Err(no(status, why)),
        None => Ok(false),
    }
}

pub async fn look(State(s): State<Shared>, h: HeaderMap, Path((owner, name)): Named) -> Answer {
    s.check(&h)?;
    let full = format!("{owner}/{name}");
    let now = s.now.lock().unwrap();
    give(now.repos.iter().find(|r| r["full_name"].as_str().unwrap().eq_ignore_ascii_case(&full)).cloned().ok_or_else(missing)?)
}

pub async fn change(State(s): State<Shared>, h: HeaderMap, Path((owner, name)): Named, Json(b): Json<Value>) -> Answer {
    s.check(&h)?;
    let lost = next(&s)?;
    let full = format!("{owner}/{name}");
    let mut now = s.now.lock().unwrap();
    now.written.push((full.clone(), b.clone()));
    let r = now.repos.iter_mut().find(|r| r["full_name"] == full.as_str()).ok_or_else(missing)?;
    if r["archived"] == true && b["archived"] != false {
        return Err(no(403, "Repository was archived so is read-only."));
    }
    for (key, v) in b.as_object().unwrap() {
        r[key] = v.clone();
    }
    if lost { Err(no(502, "Bad Gateway")) } else { give(r.clone()) }
}

pub async fn make(State(s): State<Shared>, h: HeaderMap, Json(b): Json<Value>) -> Answer {
    s.check(&h)?;
    let lost = next(&s)?;
    let full = format!("lino/{}", b["name"].as_str().unwrap());
    let mut now = s.now.lock().unwrap();
    if now.repos.iter().any(|r| r["full_name"] == full.as_str()) {
        let why = json!({ "message": "Repository creation failed.", "errors": [{ "resource": "Repository", "code": "custom", "field": "name", "message": "name already exists on this account" }] });
        return Err((StatusCode::UNPROCESSABLE_ENTITY, Json(why)).into_response());
    }
    now.written.push(("user/repos".into(), b.clone()));
    let mut r = repo(&full, b["private"] == true);
    r["description"] = b["description"].clone();
    now.repos.push(r.clone());
    s.harbour.make(&full);
    if b["auto_init"] == true {
        s.harbour.push(&full, "main", "Initial commit", &[("README.md", "# New\n")]);
    }
    if lost { Err(no(502, "Bad Gateway")) } else { Ok((StatusCode::CREATED, Json(r)).into_response()) }
}

pub fn branches_of(s: &Shared, repo: &str) -> Value {
    s.harbour.tip(repo, "main").iter().map(|t| json!({ "name": "main", "commit": { "sha": t } })).collect()
}

pub fn tree_of(s: &Shared, repo: &str, branch: &str) -> Answer {
    if s.harbour.tip(repo, branch).is_none() {
        return Err(no(409, "Git Repository is empty."));
    }
    let files: Vec<Value> = s.harbour.files(repo, branch).iter().map(|f| json!({ "path": f, "type": "blob" })).collect();
    give(json!({ "truncated": false, "tree": files }))
}

pub async fn branches(State(s): State<Shared>, h: HeaderMap, Path((owner, name)): Named) -> Answer {
    s.check(&h)?;
    give(branches_of(&s, &format!("{owner}/{name}")))
}

pub async fn tree(State(s): State<Shared>, h: HeaderMap, Path((owner, name, branch)): Path<(String, String, String)>) -> Answer {
    s.check(&h)?;
    tree_of(&s, &format!("{owner}/{name}"), &branch)
}

pub async fn merge(State(s): State<Shared>, h: HeaderMap, Path(number): Path<u64>, Json(b): Json<Value>) -> Answer {
    s.check(&h)?;
    let lost = next(&s)?;
    if s.find(number)?["head"]["sha"] != b["sha"] {
        return Err(no(409, "Head branch was modified. Review and try the merge again."));
    }
    s.merge(number);
    s.now.lock().unwrap().written.push((format!("pulls/{number}/merge"), b));
    if lost { Err(no(502, "Bad Gateway")) } else { give(json!({ "merged": true, "message": "Pull Request successfully merged" })) }
}

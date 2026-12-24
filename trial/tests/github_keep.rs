//! The GitHub connector: merging, and whole repositories.

mod common;
use common::boat::*;
use common::QWEN;
use serde_json::{json, Value};

fn merge(number: u64) -> (&'static str, Value) {
    ("merge_pull_request", json!({ "number": number }))
}

fn change(change: &str, name: &str) -> (&'static str, Value) {
    ("change_repository", json!({ "change": change, "name": name }))
}

/// What went wrong in the first step.
fn problem(m: &Value) -> &str {
    m["steps"][0]["shown"]["problem"]["code"].as_str().unwrap_or("nothing")
}

#[tokio::test]
async fn merging_shows_everything_first_and_merges_that() {
    let b = Boat::new().await;
    let no = b.begin(&[merge(7)]).await;
    let m = b.t.until(&no, |m, _| asking(m).is_some()).await;
    let shown = &asking(&m).unwrap()["shown"];
    assert_eq!((&shown["title"], &shown["repo"], &shown["number"]), (&json!("A taller mast"), &json!("lino/boat"), &json!(7)));
    assert_eq!(
        shown["ask"],
        json!({
            "what": "merge", "private": true, "into": "main", "by": "lino", "blocked": false, "more": 0, "left": 0,
            "tests": { "all": 2, "waiting": 0, "failed": ["tests"] },
            "files": [{ "kind": "changed", "path": "src/sail.js", "added": 1, "removed": 1, "diff": "-export const height = 4\n+export const height = 9\n export const width = 2\n", "secret": false }],
        })
    );
    b.t.call("reply", json!({ "id": asking(&m).unwrap()["id"], "yes": false })).await;
    assert_eq!(states(&b.t.done(&no).await), ["refused"]);
    assert_eq!((b.written(), b.hub.harbour.read("lino/boat", "main", "src/sail.js").unwrap().contains("= 4")), (0, true));

    // the folder is on it, so no number is needed, and what was not sent is not forgotten
    b.all(&[latest("7")]).await;
    b.write("src/old.js", "export const oars = 4\n");
    let tip = b.hub.harbour.tip("lino/boat", "taller-mast").unwrap();
    let (m, asked) = b.agree(&[("merge_pull_request", json!({})), latest("main")]).await;
    assert_eq!((states(&m), &asked[0]["ask"]["left"]), (vec!["done", "done"], &json!(1)), "{m}");
    assert_eq!(b.hub.now.lock().unwrap().written[0], ("pulls/7/merge".into(), json!({ "sha": tip, "merge_method": "merge" })));
    assert_eq!((b.read("src/sail.js").contains("= 9"), b.read("src/old.js").contains("= 4")), (true, true));
    assert_eq!(b.state().await, json!({ "branch": "main", "changed": 1, "unsent": 0 }));

    let again = b.all(&[merge(7)]).await;
    assert_eq!((states(&again), problem(&again)), (vec!["failed"], "github_over"));
}

#[tokio::test]
async fn nothing_is_merged_that_the_person_did_not_see() {
    let b = Boat::new().await;
    let id = b.begin(&[merge(7)]).await;
    let m = b.t.until(&id, |m, _| asking(m).is_some()).await;
    b.hub.harbour.push("lino/boat", "taller-mast", "Slip this in", &[("src/sail.js", "export const height = 99\n")]);
    b.t.call("reply", json!({ "id": asking(&m).unwrap()["id"], "yes": true })).await;
    let m = b.t.done(&id).await;
    assert_eq!((states(&m), problem(&m), b.written()), (vec!["failed"], "github_moved", 0));

    let set = |key: &str, v: Value| b.hub.now.lock().unwrap().issues[1][key] = v;
    set("clashes", json!(true));
    assert_eq!(problem(&b.all(&[merge(7)]).await), "github_clash");
    set("clashes", json!(false));
    set("draft", json!(true));
    assert_eq!(problem(&b.all(&[merge(7)]).await), "github_draft");
    set("draft", json!(false));

    b.hub.now.lock().unwrap().refuses = Some((405, "At least 1 approving review is required."));
    let (m, _) = b.agree(&[merge(7)]).await;
    assert_eq!((problem(&m), &m["steps"][0]["shown"]["problem"]["detail"]), ("github_unmerged", &json!("At least 1 approving review is required.")));

    b.hub.now.lock().unwrap().refuses = Some((403, "Resource not accessible by integration"));
    assert_eq!(problem(&b.agree(&[merge(7)]).await.0), "github_not_allowed");

    // GitHub did it, and only its answer got lost
    b.hub.now.lock().unwrap().refuses = Some((200, ""));
    let (m, _) = b.agree(&[merge(7)]).await;
    assert_eq!((states(&m), b.written()), (vec!["done"], 1), "{m}");
}

#[tokio::test]
async fn a_repository_is_archived_and_shown_only_after_a_yes() {
    let b = Boat::new().await;
    b.hub.harbour.push("lino/boat", "main", "Oops", &[(".env", "KEY=1\n"), ("notes.md", "a\n")]);
    b.hub.harbour.remove("lino/boat", "main", ".env");
    let (m, asked) = b.agree(&[("change_repository", json!({ "change": "make_public" }))]).await;
    assert_eq!(asked[0]["ask"], json!({ "what": "change_repo", "private": true, "stars": 0, "forks": 0, "ours": false, "passwords": { "found": [".env"], "all": true } }));
    assert_eq!((states(&m), &b.project().await["repo"]["private"]), (vec!["done"], &json!(false)), "{m}");
    assert_eq!(b.hub.now.lock().unwrap().written[0], ("lino/boat".into(), json!({ "private": false })));

    // the same again changes nothing and asks nothing
    let same = b.all(&[change("make_public", "boat")]).await;
    assert_eq!((states(&same), problem(&same)), (vec!["failed"], "github_same"));

    // archived, nothing can be sent, until it is opened again
    let (_, asked) = b.agree(&[change("archive", "lino/boat")]).await;
    assert_eq!((asked.len(), &b.project().await["repo"]["archived"]), (1, &json!(true)));
    b.write("src/old.js", "export const oars = 4\n");
    let m = b.all(&[send("More oars"), change("make_private", "")]).await;
    assert_eq!((states(&m), problem(&m)), (vec!["failed", "failed"], "github_archived"));
    let (m, _) = b.agree(&[change("unarchive", ""), send("More oars")]).await;
    assert_eq!((states(&m), &b.project().await["repo"]["archived"]), (vec!["done", "done"], &json!(false)));

    // one that no project works on, looked at on GitHub itself
    let (_, asked) = b.agree(&[change("make_private", "pier")]).await;
    assert_eq!(asked[0]["ask"], json!({ "what": "change_repo", "private": false, "stars": 12, "forks": 2, "ours": false, "passwords": null }));
    let unknown = b.all(&[change("archive", "ferry")]).await;
    assert_eq!(states(&unknown), ["failed"]);
    let said = unknown["body"].as_str().unwrap();
    assert!(said.contains("There is no lino/ferry") && said.contains("lino/boat, lino/pier"), "{said}");
}

#[tokio::test]
async fn permissions_are_missing_before_anything_is_asked() {
    let b = Boat::new().await;
    b.hub.now.lock().unwrap().permissions = json!({ "contents": "write", "administration": "read" });
    for step in [change("archive", ""), ("create_repository", json!({ "name": "ferry" }))] {
        let m = b.all(&[step]).await;
        assert_eq!((states(&m), &m["steps"][0]["shown"]["problem"]), (vec!["failed"], &json!({ "code": "github_permission", "detail": "https://github.com/settings/installations/1" })));
    }
    assert_eq!(b.written(), 0);
}

#[tokio::test]
async fn repositories_are_reached_from_any_chat() {
    let (t, hub) = connected().await;
    let ask = |words: &'static str| t.call("ask", json!({ "text": words, "model": QWEN, "effort": "off" }));
    let id = ask("Use: list_repositories {} then create_repository {\"name\": \"my ferry\", \"about\": \"Over the lake\"}").await["chat"]["id"].as_str().unwrap().to_string();
    let m = t.until(&id, |m, _| asking(m).is_some()).await;
    let step = asking(&m).unwrap();
    assert_eq!((&step["shown"]["repo"], &step["shown"]["ask"]), (&json!("lino/my-ferry"), &json!({ "what": "create_repo", "private": true, "about": "Over the lake", "files": [], "kept": [], "there": false, "joins": false })));
    t.call("reply", json!({ "id": step["id"], "yes": true })).await;
    assert_eq!(states(&t.done(&id).await), ["done", "done"]);
    assert_eq!(hub.now.lock().unwrap().written[0], ("user/repos".into(), json!({ "name": "my-ferry", "description": "Over the lake", "private": true, "auto_init": true })));
}

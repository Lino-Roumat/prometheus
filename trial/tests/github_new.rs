//! The GitHub connector: a project that is not on GitHub yet gets a repository of its own.

mod common;
use common::boat::*;
use serde_json::{json, Value};
use std::fs;

/// A project git does not know yet.
async fn ferry() -> Boat {
    let b = Boat::new().await;
    let at = b.parent.path().join("ferry");
    fs::create_dir_all(at.join("node_modules/x")).unwrap();
    for (name, text) in [("index.html", "<h1>Ferry</h1>\n"), (".gitignore", "node_modules/\n"), ("node_modules/x/a.js", "1"), (".env", "KEY=1\n")] {
        fs::write(at.join(name), text).unwrap();
    }
    b.t.app.set_folder(&b.project, &at).unwrap();
    Boat { at, ..b }
}

fn create(name: &str) -> (&'static str, Value) {
    ("create_repository", json!({ "name": name }))
}

fn problem(m: &Value) -> &str {
    m["steps"][0]["shown"]["problem"]["code"].as_str().unwrap_or("nothing")
}

#[tokio::test]
async fn a_new_project_goes_to_github_with_everything_the_person_saw() {
    let b = ferry().await;
    let make = || ("create_repository", json!({ "name": "ferry", "about": "Over the lake", "public": true }));

    let no = b.begin(&[make()]).await;
    let m = b.t.until(&no, |m, _| asking(m).is_some()).await;
    let ask = &asking(&m).unwrap()["shown"]["ask"];
    assert_eq!((&ask["private"], &ask["kept"], &ask["joins"], ask["files"].as_array().unwrap().len()), (&json!(false), &json!([".env"]), &json!(true), 2));
    assert_eq!(ask["files"][1], json!({ "kind": "new", "path": "index.html", "added": 1, "removed": 0, "diff": "+<h1>Ferry</h1>\n", "secret": false }));
    b.t.call("reply", json!({ "id": asking(&m).unwrap()["id"], "yes": false })).await;
    b.t.done(&no).await;
    assert_eq!((b.written(), b.at.join(".git").exists()), (0, false), "looking leaves nothing behind");

    let (m, _) = b.agree(&[make()]).await;
    assert_eq!((states(&m), &m["steps"][0]["shown"]["url"]), (vec!["done"], &json!(format!("{}/lino/ferry", b.t.world.addresses.github.web))), "{m}");
    assert_eq!(b.hub.harbour.files("lino/ferry", "main"), [".gitignore", "index.html"]);
    assert_eq!(b.hub.harbour.log("lino/ferry", "main", "%an <%ae> %s"), ["lino <42+lino@users.noreply.github.com> First version"]);
    assert!(!b.hub.harbour.everything("lino/ferry").contains("KEY="));
    assert_eq!(b.project().await["repo"], json!({ "name": "lino/ferry", "main": "main", "private": false, "archived": false, "pull": null }));
    assert_eq!(b.state().await, json!({ "branch": "main", "changed": 0, "unsent": 0 }), "the file with passwords waits for nothing");
    assert_eq!(b.git(&["--no-optional-locks", "status", "--porcelain"]), "?? .env");

    // undo takes the connection out of the folder, and nothing else
    let undone = b.t.call("undo_changes", json!({ "id": m["id"], "edited": "ask" })).await;
    assert_eq!((undone["is"].as_str(), b.at.join(".git").exists(), b.at.join("index.html").exists()), (Some("done"), false, true), "{undone}");
}

#[tokio::test]
async fn versions_saved_on_this_pc_stay_here() {
    let b = ferry().await;
    b.git(&["init", "-q", "-b", "main"]);
    b.write("index.html", "<h1>My password is swordfish</h1>\n");
    b.git(&["add", "index.html"]);
    b.git(&["commit", "-q", "-m", "By hand"]);
    b.write("index.html", "<h1>Ferry</h1>\n");
    let mine = b.git(&["rev-parse", "HEAD"]);
    let (m, _) = b.agree(&[create("ferry")]).await;
    assert_eq!(states(&m), ["done"], "{m}");
    assert!(!b.hub.harbour.everything("lino/ferry").contains("swordfish"));
    assert_eq!(b.git(&["rev-parse", "before-github"]), mine);
    assert_eq!(b.state().await, json!({ "branch": "main", "changed": 0, "unsent": 0 }));

    // from then on it works like any other
    b.write("index.html", "<h1>A larger ferry</h1>\n");
    let (m, _) = b.agree(&[("get_latest", json!({}))]).await;
    assert_eq!(states(&m), ["done"], "{m}");

    // one that belongs to something else is left alone
    b.t.call("leave_repo", json!({ "id": b.project })).await;
    let (_, asked) = b.agree(&[create("raft")]).await;
    assert_eq!((&asked[0]["ask"]["joins"], &asked[0]["ask"]["files"], &b.project().await["repo"]), (&json!(false), &json!([]), &Value::Null));
}

#[tokio::test]
async fn a_repository_that_stayed_empty_is_filled_later() {
    let b = ferry().await;
    // GitHub has no room for this name, twice for different reasons
    assert_eq!(problem(&b.all(&[create("pier/../x")]).await), "github_name");
    assert_eq!(problem(&b.all(&[create("mara/ferry")]).await), "github_name_own");
    assert_eq!(problem(&b.all(&[create("boat")]).await), "github_name_taken");

    // what GitHub would refuse is said before anybody is asked
    fs::File::create(b.at.join("film.mp4")).unwrap().set_len(101 * 1024 * 1024).unwrap();
    let m = b.all(&[create("ferry")]).await;
    assert_eq!((problem(&m), &m["steps"][0]["shown"]["problem"]["detail"]), ("github_huge", &json!("film.mp4")));
    fs::remove_file(b.at.join("film.mp4")).unwrap();
    fs::create_dir_all(b.at.join(".github/workflows")).unwrap();
    b.write(".github/workflows/x.yml", "on: push\n");
    assert_eq!(problem(&b.all(&[create("ferry")]).await), "github_workflow");
    fs::remove_dir_all(b.at.join(".github")).unwrap();

    let (m, asked) = b.agree(&[create("pier")]).await;
    assert_eq!((states(&m), &asked[0]["ask"]["there"]), (vec!["done"], &json!(true)), "{m}");
    assert_eq!((b.written(), b.hub.harbour.files("lino/pier", "main").len()), (0, 2), "it was there, so none was made");
    assert_eq!(b.project().await["repo"]["name"], "lino/pier");
}

#[tokio::test]
async fn the_person_makes_one_on_the_project_page() {
    let b = ferry().await;
    let look = || b.t.call("look_new_repo", json!({ "id": b.project }));
    let seen = look().await;
    assert_eq!((&seen["joins"], &seen["kept"], seen["files"].as_array().unwrap().len()), (&json!(true), &json!([".env"]), 2));
    let mut wanted = json!({ "id": b.project, "name": "Ferry", "private": true, "mark": seen["mark"] });
    b.write("index.html", "<h1>Changed meanwhile</h1>\n");
    assert_eq!((b.t.code("create_repo", wanted.clone()).await.as_str(), b.written()), ("github_changed", 0));
    wanted["mark"] = look().await["mark"].clone();
    let made = b.t.call("create_repo", wanted).await;
    assert_eq!((&made["repo"], &made["project"]["repo"]["name"]), (&json!("lino/Ferry"), &json!("lino/Ferry")));
    assert_eq!(b.state().await["changed"], 0);

    // without anything in the folder it begins with what GitHub makes
    let empty = b.parent.path().join("empty");
    fs::create_dir(&empty).unwrap();
    b.t.app.set_folder(&b.project, &empty).unwrap();
    assert_eq!(look().await, json!({ "joins": true, "files": [], "kept": [], "mark": null }));
    // GitHub made it, and only its answer got lost
    b.hub.now.lock().unwrap().refuses = Some((200, ""));
    b.t.call("create_repo", json!({ "id": b.project, "name": "raft", "private": true, "mark": null })).await;
    assert_eq!((b.state().await, empty.join("README.md").exists()), (json!({ "branch": "main", "changed": 0, "unsent": 0 }), true));
}

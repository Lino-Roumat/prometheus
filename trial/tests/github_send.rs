//! The GitHub connector: what a model sends there, and what it brings back.

mod common;
use common::boat::*;
use serde_json::{json, Value};
use std::fs;

#[tokio::test]
async fn sending_asks_first_and_opens_one_pull_request() {
    let b = Boat::new().await;
    b.write("src/old.js", "export const oars = 4\n");
    b.write(".env", "KEY=1\n");
    fs::remove_file(b.at.join("test/sail.test.js")).unwrap();
    let no = b.begin(&[send("More oars")]).await;
    let m = b.t.until(&no, |m, _| asking(m).is_some()).await;
    let shown = &asking(&m).unwrap()["shown"];
    assert_eq!((&shown["repo"], &shown["adds"], &shown["ask"]["private"], &shown["ask"]["about"]), (&json!("lino/boat"), &Value::Null, &json!(true), &json!("What it does.")));
    assert_eq!(shown["ask"]["kept"], json!([".env"]));
    assert_eq!(
        shown["ask"]["files"],
        json!([
            { "kind": "changed", "path": "src/old.js", "added": 1, "removed": 1, "diff": "-export const oars = 2\n+export const oars = 4\n", "secret": false },
            { "kind": "deleted", "path": "test/sail.test.js", "added": 0, "removed": 1, "diff": "-// the sail is a rectangle\n", "secret": false },
        ])
    );
    b.t.call("reply", json!({ "id": asking(&m).unwrap()["id"], "yes": false, "words": "Not yet" })).await;
    assert_eq!(states(&b.t.done(&no).await), ["refused"]);
    assert_eq!((b.written(), b.hub.harbour.log("lino/boat", "--all", "%s").len(), b.state().await["branch"].as_str()), (0, 3, Some("main")));

    let (m, _) = b.agree(&[send("More oars")]).await;
    let shown = &m["steps"][0]["shown"];
    assert_eq!((&m["steps"][0]["state"], &shown["number"], &shown["url"], &shown["files"]), (&json!("done"), &json!(9), &json!("https://github.com/lino/boat/pull/9"), &json!(2)), "{m}");
    let (harbour, branch) = (&b.hub.harbour, "prometheus/more-oars");
    assert_eq!(b.hub.now.lock().unwrap().written[0], ("pulls".into(), json!({ "title": "More oars", "body": "What it does.", "head": branch, "base": "main" })));
    assert_eq!(harbour.read("lino/boat", branch, "src/old.js").unwrap(), "export const oars = 4\n");
    assert_eq!((harbour.read("lino/boat", branch, ".env"), harbour.read("lino/boat", branch, "test/sail.test.js")), (None, None));
    assert_eq!(harbour.log("lino/boat", branch, "%an <%ae> %s")[0], "lino <42+lino@users.noreply.github.com> More oars");
    assert_eq!(b.state().await, json!({ "branch": branch, "changed": 0, "unsent": 0 }), "the file with passwords waits for nothing");
    assert_eq!(b.project().await["repo"]["pull"], json!({ "number": 9, "title": "More oars", "branch": branch }));

    // what comes next is added to it
    b.write("src/old.js", "export const oars = 6\n");
    let (m, asked) = b.agree(&[send("Even more oars"), send("Again")]).await;
    assert_eq!((&asked[0]["adds"], asked.len(), states(&m)), (&json!(9), 1, vec!["done", "failed"]), "the second time there is nothing left to send");
    assert_eq!(b.written(), 1);
    assert_eq!(harbour.read("lino/boat", branch, "src/old.js").unwrap(), "export const oars = 6\n");
    assert_eq!(b.state().await["changed"], 0);

    // undo brings the folder back, not GitHub
    let undone = b.t.call("undo_changes", json!({ "id": m["id"], "edited": "ask" })).await;
    assert_eq!(undone["is"], "done", "{undone}");
    assert_eq!(b.read("src/old.js"), "export const oars = 6\n", "it was the person who wrote this");
    assert_eq!(b.state().await["changed"], 1, "but not that it was sent");
}

#[tokio::test]
async fn only_what_the_person_saw_goes_to_github() {
    let b = Boat::new().await;
    let by_hand = |message: &str| {
        b.git(&["add", "-A", "-f"]);
        b.git(&["commit", "-q", "-m", message]);
    };
    // saved in git on this PC, and gone again before the pull request
    b.git(&["checkout", "-q", "-b", "word-is-tuna"]);
    b.write("src/old.js", "export const word = 'tuna'\n");
    b.write(".env", "WORD=tuna\n");
    by_hand("The word is tuna");
    b.write("src/old.js", "export const oars = 4\n");
    by_hand("Never mind");
    let (m, asked) = b.agree(&[send("More oars")]).await;
    assert_eq!((states(&m), &asked[0]["files"], &asked[0]["ask"]["kept"]), (vec!["done"], &json!(1), &json!([".env"])), "{m}");
    let harbour = &b.hub.harbour;
    assert_eq!(harbour.log("lino/boat", "prometheus/more-oars", "%s"), ["More oars", "Add the tests", "Begin"]);
    let there = harbour.everything("lino/boat");
    assert!(there.contains("oars = 4") && !there.contains("tuna"), "{there}");
    assert_eq!((b.read(".env").as_str(), b.state().await), ("WORD=tuna\n", json!({ "branch": "prometheus/more-oars", "changed": 0, "unsent": 0 })));

    // the newest main version, brought in by hand, is still known as such
    harbour.push("lino/boat", "main", "A flag", &[("flag.txt", "blue\n")]);
    b.git(&["fetch", "-q", harbour.at("lino/boat").to_str().unwrap(), "main"]);
    b.git(&["merge", "-q", "--no-edit", "FETCH_HEAD"]);
    b.write("src/old.js", "export const oars = 6\n");
    let (m, _) = b.agree(&[send("Even more")]).await;
    assert_eq!(states(&m), ["done"], "{m}");
    let mut had = harbour.log("lino/boat", "prometheus/more-oars", "%s");
    had.sort();
    assert_eq!(had, ["A flag", "Add the tests", "Begin", "Even more", "More oars"]);

    // a branch on GitHub without a pull request is left alone
    harbour.push("lino/boat", "live", "What visitors see", &[("live.txt", "yes\n")]);
    b.git(&["fetch", "-q", harbour.at("lino/boat").to_str().unwrap(), "live"]);
    b.git(&["checkout", "-q", "-B", "live", "FETCH_HEAD"]);
    b.write("live.txt", "no\n");
    let (m, _) = b.agree(&[send("Not live")]).await;
    assert_eq!((states(&m), harbour.read("lino/boat", "live", "live.txt").unwrap().as_str()), (vec!["done"], "yes\n"), "{m}");
    assert_eq!(harbour.log("lino/boat", "prometheus/not-live", "%s")[..2], ["Not live", "What visitors see"]);
}

#[tokio::test]
async fn work_goes_on_after_a_merge() {
    let b = Boat::new().await;
    b.write("src/old.js", "export const oars = 4\n");
    b.agree(&[send("More oars")]).await;
    b.hub.merge(9);
    b.hub.harbour.push("lino/boat", "main", "Someone else's flag", &[("flag.txt", "blue\n")]);
    b.write("README.md", "# My boat\n");
    let (m, _) = b.agree(&[send("A flag"), latest(""), send("My boat")]).await;
    assert_eq!(states(&m), ["failed", "done", "done"], "{m}");
    assert_eq!(m["steps"][0]["shown"]["problem"]["code"], "github_merged");
    let said = m["body"].as_str().unwrap();
    assert!(said.contains("Pull request #9, where it was before, is merged. The folder now holds the newest version of main.") && said.contains("- Someone else's flag\n- More oars"), "{said}");
    assert_eq!((b.read("flag.txt").as_str(), b.read("README.md").as_str(), b.read("src/old.js").as_str()), ("blue\n", "# My boat\n", "export const oars = 4\n"));
    let sent = b.hub.harbour.log("lino/boat", "prometheus/my-boat", "%s");
    assert_eq!(sent, ["My boat", "Someone else's flag", "More oars", "Add the tests", "Begin"]);
}

#[tokio::test]
async fn getting_the_latest_never_loses_the_persons_work() {
    let b = Boat::new().await;
    // the pull request changes the sail, and so did the person
    b.write("src/sail.js", "export const height = 5\n");
    let m = b.all(&[latest("7")]).await;
    assert_eq!((states(&m), &m["steps"][0]["shown"]["problem"]), (vec!["failed"], &json!({ "code": "folder_clash", "detail": "src/sail.js" })), "{m}");
    assert_eq!((b.read("src/sail.js").as_str(), b.state().await["branch"].as_str()), ("export const height = 5\n", Some("main")));

    b.git(&["checkout", "-q", "src/sail.js"]);
    b.git(&["commit", "-q", "--allow-empty", "-m", "By hand"]);
    assert_eq!(b.state().await["unsent"], 1);
    b.git(&["reset", "-q", "--hard", "HEAD~1"]);
    b.write("notes.md", "Mine\n");
    let m = b.all(&[latest("#7"), latest("8"), latest("main"), ("read_file", json!({ "path": "src/sail.js" })), latest("7")]).await;
    assert_eq!(states(&m), ["done", "failed", "done", "done", "done"], "{m}");
    assert_eq!(m["steps"][0]["shown"], json!({ "number": 7, "title": "A taller mast", "files": 1, "main": false, "copied": true }));
    assert_eq!(m["steps"][1]["shown"]["problem"]["code"], "github_foreign");
    assert!(m["body"].as_str().unwrap().contains("height = 4"));
    assert_eq!((b.read("src/sail.js").contains("height = 9"), b.read("notes.md").as_str()), (true, "Mine\n"));
    b.t.call("undo_changes", json!({ "id": m["id"], "edited": "ask" })).await;
    assert_eq!((b.read("src/sail.js").contains("height = 4"), b.state().await), (true, json!({ "branch": "main", "changed": 1, "unsent": 0 })));

    // someone adds to the pull request while the model works on it
    b.all(&[latest("7")]).await;
    b.hub.harbour.push("lino/boat", "taller-mast", "Lower again", &[("src/sail.js", "export const height = 8\n")]);
    let (m, _) = b.agree(&[send("Notes"), latest(""), send("Notes")]).await;
    assert_eq!(states(&m), ["failed", "done", "done"], "{m}");
    assert_eq!(m["steps"][0]["shown"]["problem"]["code"], "folder_behind");
    assert_eq!(b.hub.harbour.log("lino/boat", "taller-mast", "%s")[..2], ["Notes", "Lower again"]);
    assert_eq!(b.hub.harbour.read("lino/boat", "taller-mast", "src/sail.js").unwrap(), "export const height = 8\n");

    // the button on the project's page
    b.hub.harbour.push("lino/boat", "taller-mast", "Even lower", &[("src/sail.js", "export const height = 7\n")]);
    let now = b.t.call("latest_repo", json!({ "id": b.project })).await;
    assert_eq!((&now["files"], now["project"]["repo"]["pull"]["number"].as_u64()), (&json!(1), Some(7)));
    let slow = b.begin(&[("look_around", json!({ "x": "slowly" }))]).await;
    assert_eq!(b.t.code("latest_repo", json!({ "id": b.project })).await, "project_busy");
    b.t.call("stop", json!({ "id": slow })).await;
}

#[tokio::test]
async fn comments_and_issues_ask_first() {
    let b = Boat::new().await;
    let (m, asked) = b.agree(&[("comment_on_github", json!({ "number": 3, "text": "Use thicker cloth." })), ("comment_on_github", json!({ "title": "A name", "text": "It needs one." })), ("comment_on_github", json!({ "text": "Where?" }))]).await;
    assert_eq!(states(&m), ["done", "done", "failed"], "{m}");
    assert_eq!(asked[0], json!({ "number": 3, "title": "The sail tears in strong wind", "repo": "lino/boat", "new": false, "pull": false, "ask": { "what": "comment", "private": true, "about": "Use thicker cloth." } }));
    assert_eq!((&asked[1]["new"], &asked[1]["title"]), (&json!(true), &json!("A name")));
    let written = b.hub.now.lock().unwrap().written.clone();
    assert_eq!(written, [("issues/3/comments".into(), json!({ "body": "Use thicker cloth." })), ("issues".into(), json!({ "title": "A name", "body": "It needs one." }))]);
    assert_eq!(m["steps"][1]["shown"]["url"], "https://github.com/lino/boat/issues/9");
}

#[tokio::test]
async fn what_a_program_did_to_git_can_not_lead_anywhere() {
    let b = Boat::new().await;
    let outside = b.parent.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("private.txt"), "private\n").unwrap();
    // git would take its files from another folder, and give the key to another address
    for (key, value) in [("core.worktree", outside.to_str().unwrap()), ("remote.origin.url", "http://127.0.0.1:1/evil/boat"), ("url.http://127.0.0.1:1/.insteadOf", "prometheus://"), ("core.excludesFile", "/dev/null")] {
        b.git(&["config", key, value]);
    }
    let m = b.all(&[send("Out")]).await;
    assert_eq!((states(&m), &m["steps"][0]["shown"]["problem"]["code"]), (vec!["failed"], &json!("github_no_copy")), "{m}");
    b.git(&["config", "--unset", "core.worktree"]);
    b.write("src/old.js", "export const oars = 4\n");
    let (m, asked) = b.agree(&[send("More oars")]).await;
    assert_eq!((states(&m), &asked[0]["files"]), (vec!["done"], &json!(1)), "it still goes to the repository of the project: {m}");

    // with .git somewhere else, nothing in it is believed
    fs::rename(b.at.join(".git"), outside.join("git")).unwrap();
    fs::write(b.at.join(".git"), format!("gitdir: {}\n", outside.join("git").display())).unwrap();
    assert_eq!(b.t.code("repo_state", json!({ "id": b.project })).await, "github_no_copy");
}

#[tokio::test]
async fn publishing_from_another_branch_keeps_main_and_shows_all_changed_lines() {
    let b = Boat::new().await;
    b.git(&["commit", "-q", "--allow-empty", "-m", "Only here"]);
    let mine = b.git(&["rev-parse", "main"]);
    b.git(&["checkout", "-q", "-b", "separate", "HEAD~1"]);
    let text = format!("{}End of file 日本語\n", "é".repeat(34_000));
    b.write("long.txt", &text);
    b.write("more.txt", &text);
    let (m, asked) = b.agree(&[send("Review")]).await;
    assert_eq!(states(&m), ["done"], "{m}");
    for file in asked[0]["ask"]["files"].as_array().unwrap() {
        assert_eq!(file["diff"], format!("+{text}"));
    }
    assert_eq!(b.git(&["rev-parse", "main"]), mine);
    assert_eq!(b.hub.harbour.read("lino/boat", "prometheus/review", "more.txt").unwrap(), text);
}

#[tokio::test]
async fn branch_and_index_must_still_match_at_approval() {
    for stage in [false, true] {
        let b = Boat::new().await;
        b.write("new.txt", "here\n");
        let id = b.begin(&[send("New")]).await;
        let m = b.t.until(&id, |m, _| asking(m).is_some()).await;
        if stage {
            b.git(&["add", "new.txt"]);
        } else {
            b.git(&["checkout", "-q", "-b", "elsewhere"]);
        }
        let index = b.git(&["write-tree"]);
        b.t.call("reply", json!({ "id": asking(&m).unwrap()["id"], "yes": true })).await;
        let m = b.t.done(&id).await;
        assert_eq!(m["steps"][0]["shown"]["problem"]["code"], "github_changed", "{m}");
        assert_eq!(b.git(&["write-tree"]), index);
        assert_eq!(b.written(), 0);
    }
}

#[tokio::test]
async fn changed_and_renamed_tracked_credentials_never_reach_approval() {
    let b = Boat::new().await;
    let hub = &b.hub.harbour;
    hub.push("lino/boat", "main", "Old config", &[(".env", "OLD=1\n")]);
    b.all(&[latest("main")]).await;
    b.write(".env", "PRIVATE=mock12345\n");
    b.git(&["add", "-f", ".env"]);
    for rename in [false, true] {
        if rename { b.git(&["mv", ".env", "notes.txt"]); }
        let (m, asked) = b.agree(&[send("Config")]).await;
        assert!(asked.is_empty());
        assert_eq!(m["steps"][0]["shown"]["problem"]["code"], if rename { "github_sensitive_new" } else { "github_sensitive" }, "{m}");
        assert!(!m.to_string().contains("mock12345") && !hub.everything("lino/boat").contains("mock12345"));
        assert_eq!(b.written(), 0);
    }
    assert_eq!(b.read("notes.txt"), "PRIVATE=mock12345\n");
}

#[tokio::test]
async fn mixed_pages_are_filtered_before_reporting_no_issues() {
    let b = Boat::new().await;
    for count in [200, 1000] {
        {
            let mut hub = b.hub.now.lock().unwrap();
            let issue = hub.issues.iter().find(|i| i["number"] == 3).unwrap().clone();
            hub.issues = vec![json!({"state":"open", "pull_request":{}}); count];
            hub.issues.push(issue);
        }
        let m = b.all(&[("list_github", json!({"kind":"issues"}))]).await;
        let shown = &m["steps"][0]["shown"];
        if count == 200 {
            assert_eq!(shown["count"], 1, "{m}");
        } else {
            assert_eq!(shown["partial"], true, "{m}");
            assert!(m["body"].as_str().unwrap().contains("Older issues may exist"));
        }
    }
}

#[tokio::test]
async fn partially_staged_changes_and_oversized_previews_stay_local() {
    let b = Boat::new().await;
    b.write("notes.txt", "only in the index\n");
    b.git(&["add", "notes.txt"]);
    let index = b.git(&["write-tree"]);
    b.write("notes.txt", "working copy\n");
    let (m, asked) = b.agree(&[send("Partial")]).await;
    assert!(asked.is_empty());
    assert_eq!(m["steps"][0]["shown"]["problem"]["code"], "github_staging", "{m}");
    assert_eq!(index, b.git(&["write-tree"]));
    assert_eq!(b.read("notes.txt"), "working copy\n");
    b.git(&["reset", "-q", "HEAD", "notes.txt"]);
    b.write("notes.txt", &"X".repeat(2 * 1024 * 1024 + 1));
    let (m, asked) = b.agree(&[send("Large")]).await;
    assert!(asked.is_empty());
    assert_eq!(m["steps"][0]["shown"]["problem"]["code"], "github_review_size", "{m}");
    assert_eq!(b.written(), 0);
}

#[tokio::test]
async fn work_saved_in_main_does_not_block_what_comes_after_the_merge() {
    let b = Boat::new().await;
    b.write("src/old.js", "export const oars = 4\n");
    b.git(&["commit", "-q", "-a", "-m", "Saved in main"]);
    let mine = b.git(&["rev-parse", "main"]);
    // and changed once more, so GitHub never sees the version that was saved
    b.write("src/old.js", "export const oars = 6\n");
    b.agree(&[send("More oars")]).await;
    assert_eq!(b.git(&["rev-parse", "main"]), b.git(&["rev-parse", "origin/main"]));
    assert_eq!(b.git(&["for-each-ref", "--format=%(objectname)", "refs/prometheus/saved"]), mine, "nothing is thrown away");
    b.hub.merge(9);
    b.write("README.md", "# My boat\n");
    let (m, _) = b.agree(&[latest("main"), send("My boat")]).await;
    assert_eq!(states(&m), ["done", "done"], "{m}");
    assert_eq!((b.read("src/old.js").as_str(), b.hub.harbour.log("lino/boat", "prometheus/my-boat", "%s")[0].as_str()), ("export const oars = 6\n", "My boat"));
}

#[tokio::test]
async fn a_main_version_left_behind_by_an_older_prometheus_catches_up() {
    let b = Boat::new().await;
    b.write("src/old.js", "export const oars = 4\n");
    b.git(&["commit", "-q", "-a", "-m", "Saved in main"]);
    let mine = b.git(&["rev-parse", "main"]);
    b.agree(&[send("More oars")]).await;
    b.git(&["branch", "-f", "main", &mine]);
    b.hub.merge(9);
    assert_eq!(states(&b.all(&[latest("main")]).await), ["done"]);

    // but never when it holds something GitHub does not have
    b.write("README.md", "# Only here\n");
    b.git(&["commit", "-q", "-a", "-m", "Not sent"]);
    let mine = b.git(&["rev-parse", "main"]);
    b.hub.harbour.push("lino/boat", "main", "A flag", &[("flag.txt", "blue\n")]);
    let m = b.all(&[latest("main")]).await;
    assert_eq!(m["steps"][0]["shown"]["problem"]["code"], "folder_apart", "{m}");
    assert_eq!((b.git(&["rev-parse", "main"]), b.read("README.md")), (mine, "# Only here\n".into()));
}

#[tokio::test]
async fn a_file_with_passwords_can_be_taken_out() {
    let b = Boat::new().await;
    b.hub.harbour.push("lino/boat", "main", "Oops", &[(".env", "KEY=mock12345\n")]);
    b.all(&[latest("main")]).await;
    fs::remove_file(b.at.join(".env")).unwrap();
    // the same words under another name
    b.write("notes.txt", "KEY=mock12345\n");
    let (m, asked) = b.agree(&[send("Out")]).await;
    assert!(asked.is_empty());
    assert_eq!(m["steps"][0]["shown"]["problem"]["code"], "github_sensitive_new", "{m}");
    fs::remove_file(b.at.join("notes.txt")).unwrap();
    b.write(".env.example", "KEY=\n");
    b.write(".gitignore", ".env\n");
    let (m, asked) = b.agree(&[send("Out")]).await;
    assert_eq!(states(&m), ["done"], "{m}");
    let files = asked[0]["ask"]["files"].as_array().unwrap();
    assert_eq!(files.iter().map(|f| f["path"].as_str().unwrap()).collect::<Vec<_>>(), [".env", ".env.example", ".gitignore"]);
    assert_eq!(files[0], json!({ "kind": "deleted", "path": ".env", "added": 0, "removed": 0, "secret": true }));
    assert!(!asked[0].to_string().contains("mock12345"));
    assert_eq!(b.hub.harbour.read("lino/boat", "prometheus/out", ".env"), None);
}

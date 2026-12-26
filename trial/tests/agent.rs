//! The coding agent: a model that works in the folder of a project.

mod common;
use common::*;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

struct Work {
    t: Trial,
    project: String,
    _folder: tempfile::TempDir,
    at: PathBuf,
}

impl Work {
    async fn new(files: &[(&str, &str)]) -> Work {
        let t = Trial::new(&["strata"]).await;
        let folder = tempfile::tempdir().unwrap();
        let at = folder.path().join("boat");
        fs::create_dir(&at).unwrap();
        for (path, text) in files {
            fs::create_dir_all(at.join(path).parent().unwrap()).unwrap();
            fs::write(at.join(path), text).unwrap();
        }
        let project = t.call("save_project", json!({ "name": "Boat" })).await["id"].as_str().unwrap().to_string();
        let p = t.app.set_folder(&project, &at).unwrap();
        assert!(p["folder"].as_str().unwrap().ends_with("boat"));
        Work { t, project, _folder: folder, at }
    }

    /// Lets the pretend model use these tools one after the other. Returns the chat.
    async fn begin(&self, steps: &[(&str, Value)]) -> String {
        let uses: Vec<String> = steps.iter().map(|(name, inputs)| format!("{name} {inputs}")).collect();
        self.say(&format!("Use: {}", uses.join(" then "))).await
    }

    async fn say(&self, words: &str) -> String {
        let v = self.t.call("ask", json!({ "projectId": self.project, "text": words, "model": QWEN, "effort": "off" })).await;
        v["chat"]["id"].as_str().unwrap().into()
    }

    async fn all(&self, steps: &[(&str, Value)]) -> Value {
        let id = self.begin(steps).await;
        self.t.done(&id).await
    }

    fn read(&self, path: &str) -> Option<String> {
        fs::read_to_string(self.at.join(path)).ok()
    }

    /// Waits until a step asks, answers it, and gives back what was asked.
    async fn reply(&self, chat: &str, yes: bool, words: &str) -> Value {
        let m = self.t.until(chat, |m, _| asking(m).is_some()).await;
        let step = asking(&m).unwrap();
        self.t.call("reply", json!({ "id": step["id"], "yes": yes, "words": words })).await;
        self.t.until(chat, |m, _| asking(m).is_none_or(|s| s["id"] != step["id"])).await;
        step["shown"]["ask"].clone()
    }
}

fn shell(unix: &str, windows: &str) -> String {
    if cfg!(windows) { windows } else { unix }.into()
}

fn asking(m: &Value) -> Option<&Value> {
    m["steps"].as_array().unwrap().iter().find(|s| s["state"] == "asking")
}

fn states(m: &Value) -> Vec<&str> {
    m["steps"].as_array().unwrap().iter().map(|s| s["state"].as_str().unwrap()).collect()
}

fn changes(m: &Value) -> Vec<(&str, &str)> {
    m["changes"]["changes"].as_array().unwrap().iter().map(|c| (c["kind"].as_str().unwrap(), c["path"].as_str().unwrap())).collect()
}

#[tokio::test]
async fn files_are_read_changed_and_made_without_asking_and_undone() {
    let w = Work::new(&[("src/sail.js", "let sail = 1\nlet mast = 2\n"), ("README.md", "A boat\n"), (".gitignore", "built\n"), ("built/x.js", "")]).await;
    let m = w
        .all(&[
            ("list_files", json!({})),
            ("find_text", json!({ "text": "mast" })),
            ("read_file", json!({ "path": "src/sail.js" })),
            ("edit_file", json!({ "path": "src/sail.js", "old_text": "let mast = 2", "new_text": "let mast = 3" })),
            ("write_file", json!({ "path": "docs/how.md", "text": "Pull the rope.\n" })),
        ])
        .await;
    assert_eq!(states(&m), ["done"; 5], "{m}");
    let open = |path: &str| w.t.app.file_of(m["id"].as_str().unwrap(), path).map_err(|p| p.code);
    assert!(open("docs/how.md").unwrap().ends_with("how.md"));
    for no in ["src/sail.js", "README.md", "../x.txt"] {
        assert_eq!(open(no).unwrap_err(), "not_found", "not one to look at, or not from this answer");
    }
    let body = m["body"].as_str().unwrap();
    assert!(body.contains("README.md") && body.contains("src/sail.js:2: let mast = 2") && !body.contains("built/"), "{body}");
    assert_eq!(m["steps"][3]["shown"]["diff"], " let sail = 1\n-let mast = 2\n+let mast = 3\n");
    assert_eq!(changes(&m), [("new", "docs/how.md"), ("changed", "src/sail.js")]);
    assert_eq!(w.read("src/sail.js").unwrap(), "let sail = 1\nlet mast = 3\n");
    let asked = &w.t.world.state.questions("strata")[0];
    let told = asked["messages"][0]["content"].as_str().unwrap();
    assert!(told.contains("Never say that something works") && !told.contains("write all of it again"));

    let seen = w.t.call("see_change", json!({ "id": m["id"], "path": "src/sail.js" })).await;
    assert_eq!(seen, json!({ "diff": " let sail = 1\n-let mast = 2\n+let mast = 3\n", "added": 1, "removed": 1 }));
    assert_eq!(w.t.call("see_change", json!({ "id": m["id"], "path": "docs/how.md" })).await["diff"], "+Pull the rope.\n");

    let undone = w.t.call("undo_changes", json!({ "id": m["id"], "edited": "ask" })).await;
    assert_eq!(undone, json!({ "is": "done", "kept": [], "failed": [] }));
    assert_eq!((w.read("src/sail.js").unwrap().contains("mast = 2"), w.read("docs/how.md")), (true, None));
    // and the model is told, or it would build on what is gone
    let next = w.t.call("ask", json!({ "chatId": m["chatId"], "text": "And now?", "model": QWEN, "effort": "off" })).await;
    w.t.done(next["chat"]["id"].as_str().unwrap()).await;
    let asked = w.t.world.state.questions("strata").pop().unwrap();
    assert!(asked["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap().starts_with("[I undid every change"), "{asked}");
    w.t.call("undo_changes", json!({ "id": m["id"], "back": true, "edited": "ask" })).await;
    assert_eq!(w.read("docs/how.md").unwrap(), "Pull the rope.\n");
    // the person changed it meanwhile, so they are asked
    fs::write(w.at.join("src/sail.js"), "mine\n").unwrap();
    let asks = w.t.call("undo_changes", json!({ "id": m["id"], "edited": "ask" })).await;
    assert_eq!(asks, json!({ "is": "asks", "edited": ["src/sail.js"] }));
    w.t.call("undo_changes", json!({ "id": m["id"], "edited": "keep" })).await;
    assert_eq!((w.read("src/sail.js").unwrap().as_str(), w.read("docs/how.md")), ("mine\n", None));
}

#[tokio::test]
async fn a_question_that_changes_nothing_leaves_no_trace() {
    let w = Work::new(&[("a.txt", "a")]).await;
    let m = w.all(&[("read_file", json!({ "path": "a.txt" })), ("run", json!({ "command": "echo hello", "why": "say hello" }))]).await;
    assert_eq!((states(&m), &m["changes"]), (vec!["done", "done"], &Value::Null));
    assert_eq!(m["steps"][1]["shown"]["output"], "hello");
    assert_eq!(w.t.code("undo_changes", json!({ "id": m["id"], "edited": "ask" })).await, "not_found");
}

#[tokio::test]
async fn deleting_asks_only_for_what_was_there_before() {
    let w = Work::new(&[("old.txt", "old"), ("keep.txt", "keep")]).await;
    let id = w
        .begin(&[
            ("write_file", json!({ "path": "new.txt", "text": "new" })),
            ("delete", json!({ "path": "new.txt" })),
            ("delete", json!({ "path": "old.txt" })),
            ("delete", json!({ "path": "keep.txt" })),
        ])
        .await;
    assert_eq!(w.reply(&id, true, "").await, json!({ "what": "delete", "path": "old.txt", "folder": false, "undo": true, "secret": false }));
    w.t.until(&id, |m, _| asking(m).is_some_and(|s| s["shown"]["path"] == "keep.txt")).await;
    w.reply(&id, false, "I still need that one").await;
    let m = w.t.done(&id).await;
    assert_eq!(states(&m), ["done", "done", "done", "refused"]);
    assert!(m["body"].as_str().unwrap().contains("They said: I still need that one"));
    assert_eq!((w.read("old.txt"), w.read("keep.txt").as_deref()), (None, Some("keep")));
    assert_eq!(changes(&m), [("deleted", "old.txt")]);
}

#[tokio::test]
async fn passwords_and_places_outside_ask() {
    let w = Work::new(&[(".env", "TOKEN=abcdefgh12345\n")]).await;
    fs::write(w.at.parent().unwrap().join("letter.txt"), "dear").unwrap();
    let id = w
        .begin(&[
            ("read_file", json!({ "path": ".env" })),
            ("read_file", json!({ "path": ".env" })),
            ("read_file", json!({ "path": "../letter.txt" })),
            ("write_file", json!({ "path": "../letter.txt", "text": "x" })),
            ("find_text", json!({ "text": "abcdefgh" })),
        ])
        .await;
    assert_eq!(w.reply(&id, true, "").await["what"], "secret");
    // the second time it was already allowed
    let outside = w.reply(&id, true, "").await;
    assert_eq!(outside["what"], "readOutside");
    assert!(outside["path"].as_str().unwrap().ends_with("letter.txt"));
    let m = w.t.until(&id, |m, _| asking(m).is_some_and(|s| s["shown"]["ask"]["what"] == "changeOutside")).await;
    assert_eq!(asking(&m).unwrap()["shown"]["diff"], "+x\n");
    w.reply(&id, false, "").await;
    let m = w.t.done(&id).await;
    assert_eq!(states(&m), ["done", "done", "done", "refused", "done"]);
    assert!(m["body"].as_str().unwrap().contains("may hold passwords: .env"));
    assert_eq!(fs::read_to_string(w.at.parent().unwrap().join("letter.txt")).unwrap(), "dear");
}

#[tokio::test]
async fn programs_run_ask_for_the_internet_and_never_show_passwords() {
    let w = Work::new(&[(".env", "TOKEN=abcdefgh12345\n")]).await;
    let id = w
        .begin(&[
            ("run", json!({ "command": shell("echo \"abcdefgh12345 $INTERNET\" > out.txt; cat out.txt", "Set-Content out.txt \"abcdefgh12345 $env:INTERNET\"; Get-Content out.txt"), "why": "x" })),
            ("run", json!({ "command": shell("echo $INTERNET", "$env:INTERNET"), "why": "Fetch the parts", "internet": true })),
            ("run", json!({ "command": "echo bad; exit 4", "why": "x" })),
        ])
        .await;
    assert_eq!(w.reply(&id, true, "").await, json!({ "what": "run", "internet": true, "deletes": false, "secret": null }));
    let m = w.t.done(&id).await;
    let output = |n: usize| m["steps"][n]["shown"]["output"].as_str().unwrap();
    assert_eq!((output(0), output(1), output(2)), ("[hidden] no", "yes", "bad"));
    assert_eq!((states(&m), &m["steps"][2]["shown"]["code"]), (vec!["done", "done", "failed"], &json!(4)));
    assert_eq!(changes(&m), [("new", "out.txt")], "what a program made is known too");
}

#[cfg(unix)]
#[tokio::test]
async fn a_program_that_goes_on_ends_with_the_answer() {
    let w = Work::new(&[]).await;
    let m = w
        .all(&[
            ("run", json!({ "command": "echo ready; while true; do date +%N > beat; sleep 0.05; done", "why": "x", "seconds": 1 })),
            ("check_program", json!({ "program": 1, "seconds": 1 })),
        ])
        .await;
    assert_eq!(states(&m), ["done", "done"]);
    assert!(m["body"].as_str().unwrap().contains("Still running") && m["body"].as_str().unwrap().contains("as program 1"));
    let last = w.read("beat");
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(w.read("beat"), last);
}

#[tokio::test]
async fn a_file_the_model_does_not_know_is_not_replaced() {
    let w = Work::new(&[("a.txt", "precious\n")]).await;
    let write = ("write_file", json!({ "path": "a.txt", "text": "new\n" }));
    let m = w.all(&[write.clone(), ("read_file", json!({ "path": "a.txt" })), write]).await;
    assert_eq!(states(&m), ["failed", "done", "done"]);
    assert_eq!(w.read("a.txt").unwrap(), "new\n");
}

#[tokio::test]
async fn stopping_while_it_asks_means_no() {
    let w = Work::new(&[("old.txt", "old")]).await;
    let id = w.begin(&[("write_file", json!({ "path": "b.txt", "text": "b" })), ("delete", json!({ "path": "old.txt" }))]).await;
    let m = w.t.until(&id, |m, _| asking(m).is_some()).await;
    let step = asking(&m).unwrap()["id"].clone();
    // nothing can be undone while it works
    assert_eq!(w.t.code("undo_changes", json!({ "id": m["id"], "edited": "ask" })).await, "still_answering");
    w.t.call("stop", json!({ "id": id })).await;
    let m = w.t.done(&id).await;
    assert_eq!((m["state"].as_str(), states(&m)), (Some("stopped"), vec!["done", "stopped"]));
    assert_eq!(changes(&m), [("new", "b.txt")], "what it did before can still be undone");
    assert_eq!(w.t.code("reply", json!({ "id": step, "yes": true })).await, "not_asking");
    assert!(w.read("old.txt").is_some());
}

#[tokio::test]
async fn a_folder_that_is_too_wide_or_gone_is_refused() {
    let w = Work::new(&[]).await;
    let set = |f: &Path| w.t.app.set_folder(&w.project, f).unwrap_err().code;
    assert_eq!(set(Path::new("/")), "folder_refused");
    assert_eq!(set(w.t.folder.path()), "folder_refused");
    assert_eq!(set(Path::new("/not/there")), "folder_missing");
    fs::remove_dir_all(&w.at).unwrap();
    let id = w.say("hello").await;
    assert_eq!(w.t.done(&id).await["problem"]["code"], "folder_missing");
    assert_eq!(w.t.call("forget_folder", json!({ "id": w.project })).await["folder"], Value::Null);
}

#[tokio::test]
async fn it_looks_something_up_and_works_in_the_same_answer() {
    let w = Work::new(&[("knots.txt", "bowline\n")]).await;
    let words = r#"Use: web_search {"query":"reef knot"} then edit_file {"path":"knots.txt","old_text":"bowline","new_text":"reef knot"}"#;
    let v = w.t.call("ask", json!({ "projectId": w.project, "text": words, "model": QWEN, "effort": "off", "web": true })).await;
    let m = w.t.done(v["chat"]["id"].as_str().unwrap()).await;
    assert_eq!(states(&m), ["done", "done"], "{m}");
    assert_eq!((w.read("knots.txt").unwrap().as_str(), changes(&m)), ("reef knot\n", vec![("changed", "knots.txt")]));
    let told = w.t.world.state.questions("strata")[0]["messages"][0]["content"].to_string();
    assert!(told.contains("You can search the web") && told.contains("in the folder of the person's project"), "{told}");
}

#[tokio::test]
async fn online_project_lookup_keeps_the_pc_path_local() {
    let w = Work::new(&[]).await;
    w.t.connect_online().await;
    let text = r#"Use: look_in_prometheus {"what":"projects","words":"Boat"}"#;
    // Windows can expand the short name of the temporary directory when the folder is connected.
    let path = w.t.app.folder_of(&w.project).unwrap().unwrap();
    let local = w.t.ask(None, QWEN, text).await;
    let local_reply = w.t.done(&local).await;
    let details = local_reply["body"].as_str().unwrap();
    assert!(details.contains(&format!("Folder on this PC: {path}")), "{details}");
    let model = "openrouter::google/gemma-4-31b:free";
    let chat = w.t.call("ask", json!({ "projectId": w.project, "text": text, "model": model, "effort": "off" })).await;
    let message = w.t.done(chat["chat"]["id"].as_str().unwrap()).await;
    let said = message["body"].as_str().unwrap();
    assert!(said.contains("Folder on this PC: connected") && !said.contains(&path), "{said}");
    let other = w.t.ask(None, model, text).await;
    let message = w.t.done(&other).await;
    let said = message["body"].as_str().unwrap();
    assert!(said.contains("Open it for its details") && !said.contains("Folder on this PC"), "{said}");
}

#[tokio::test]
async fn read_file_can_continue_inside_the_last_line() {
    let text = format!("first\n{}THE END", "b".repeat(90_000));
    let w = Work::new(&[("a.txt", &text)]).await;
    let first = w.all(&[("read_file", json!({ "path": "a.txt", "from_line": 2 }))]).await;
    assert!(first["body"].as_str().unwrap().contains("[Read on with from_line 2, from_char "));
    let last = w.all(&[("read_file", json!({ "path": "a.txt", "from_line": 2, "from_char": "90001" }))]).await;
    assert!(last["body"].as_str().unwrap().trim_end().ends_with("THE END"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_project_leaves_its_folder_and_no_copies() {
    let w = Work::new(&[("a.txt", "before")]).await;
    let kept = || fs::read_dir(w.t.folder.path().join("undo")).map_or(0, |d| d.count());
    let m = w.all(&[("write_file", json!({ "path": "b.txt", "text": "new" }))]).await;
    assert_eq!(changes(&m), [("new", "b.txt")]);
    // another project works in a folder of its own
    let elsewhere = tempfile::tempdir().unwrap();
    let other = w.t.call("save_project", json!({ "name": "Car" })).await["id"].clone();
    w.t.app.set_folder(other.as_str().unwrap(), elsewhere.path()).unwrap();
    let words = format!("Use: write_file {}", json!({ "path": "c.txt", "text": "car" }));
    let chat = w.t.call("ask", json!({ "projectId": other, "text": words, "model": QWEN, "effort": "off" })).await["chat"]["id"].as_str().unwrap().to_string();
    let car = w.t.done(&chat).await;
    assert_eq!(kept(), 2);

    // it is changing files when it goes
    let busy = w.begin(&[("write_file", json!({ "path": "d.txt", "text": "late" })), ("delete", json!({ "path": "a.txt" }))]).await;
    w.t.until(&busy, |m, _| asking(m).is_some()).await;
    w.t.call("delete_project", json!({ "id": w.project })).await;
    assert_eq!((w.read("a.txt").as_deref(), w.read("b.txt").as_deref(), w.read("d.txt").as_deref()), (Some("before"), Some("new"), Some("late")));
    wait_for("the copies to go", async || kept() == 1).await;
    let undone = w.t.call("undo_changes", json!({ "id": car["id"], "edited": "ask" })).await;
    assert_eq!((undone["is"].as_str(), elsewhere.path().join("c.txt").exists()), (Some("done"), false), "the other project can still be undone");
    assert!(!w.t.events.lock().unwrap().iter().any(|e| matches!(e, prometheus_core::events::Event::Problem { .. })));
}

#[tokio::test]
async fn searches_show_the_match_and_resume_at_the_next_result() {
    let source = (1..=450).map(|i| format!("{}reef{i:03}\n", "海".repeat(300))).collect::<String>();
    let w = Work::new(&[("a.txt", &source), (".env", "reef_private")]).await;
    let first = w.all(&[("find_text", json!({"text":"reef"}))]).await;
    let shown = &first["steps"][0]["shown"];
    let next = shown["to"].as_u64().unwrap() + 1;
    assert_eq!(shown["count"], 450);
    assert!(next > 1 && next <= 450);
    let body = first["body"].as_str().unwrap();
    assert!(body.contains("reef001") && body.contains(&format!("from_match {next}.")));
    assert!(!body.contains("reef_private") && !body.contains(&format!("reef{next:03}")));
    let second = w.all(&[("find_text", json!({"text":"reef","from_match":next}))]).await;
    assert_eq!(second["steps"][0]["shown"]["from"], next);
    assert!(second["body"].as_str().unwrap().contains(&format!("reef{next:03}")));
    let last = w.all(&[("find_text", json!({"text":"reef","from_match":"450"}))]).await;
    let end = last["body"].as_str().unwrap();
    assert!(end.contains("reef450") && !end.contains("reef449") && !end.contains("from_match"));
}

#[tokio::test]
async fn a_read_after_a_write_in_one_batch_sees_the_new_file() {
    let w = Work::new(&[("mast.txt", "before")]).await;
    let read = r#"read_file {"path":"mast.txt"}"#;
    let write = r#"edit_file {"path":"mast.txt","old_text":"before","new_text":"after"}"#;
    let id = w.say(&format!("Use: {read} + {read} + {write} + {read}")).await;
    let m = w.t.done(&id).await;
    assert_eq!(states(&m), ["done"; 4]);
    assert_eq!(m["steps"][1]["shown"]["reused"], true);
    assert!(m["steps"][3]["shown"]["reused"].is_null());
    let body = m["body"].as_str().unwrap();
    assert!(body.contains("before") && body.contains("after"), "{body}");
    assert_eq!(w.read("mast.txt").unwrap(), "after");
}

#[tokio::test]
async fn an_ambiguous_edit_gives_line_numbers_and_changes_nothing() {
    let source = "first\nold\nsecond\nold\n";
    let w = Work::new(&[("notes.md", source)]).await;
    let m = w.all(&[("edit_file", json!({"path":"notes.md","old_text":"old","new_text":"new"}))]).await;
    assert_eq!(states(&m), ["failed"]);
    assert!(m["body"].as_str().unwrap().contains("2, 4"));
    assert_eq!(w.read("notes.md").unwrap(), source);
    let m = w.all(&[("edit_file", json!({"path":"notes.md","old_text":"second\nold","new_text":"second\nnew"}))]).await;
    assert_eq!(states(&m), ["done"]);
    assert_eq!(w.read("notes.md").unwrap(), "first\nold\nsecond\nnew\n");
}

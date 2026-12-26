//! What models made in the other conversations of a project, and what the person links to a question.

mod common;
use common::*;
use prometheus_core::events::Event;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::future::Future;
use std::time::Duration;

const PAGE: &str = "<title>Harbour</title>\n<h1>The harbour</h1>\n<p>Three boats</p>\n";
const FREE: &str = "openrouter::google/gemma-4-31b:free";

struct Dock {
    t: Trial,
    project: String,
}

impl Dock {
    async fn new() -> Dock {
        let t = Trial::new(&["strata"]).await;
        let project = t.call("save_project", json!({ "name": "Ship" })).await["id"].as_str().unwrap().to_string();
        Dock { t, project }
    }

    /// Stands for a screen that is open. It knows only pages that begin an answer.
    async fn found(&self, project: &Value, whole: &Value) -> Vec<Value> {
        let part = self.t.call("creations", json!({ "from": 0, "projectId": project })).await;
        let mut out: Vec<Value> = vec![];
        for c in part["chats"].as_array().unwrap() {
            let versions = c["versions"].as_array().unwrap();
            for a in c["answers"].as_array().unwrap() {
                let Some((name, rest)) = a["body"].as_str().unwrap().strip_prefix("```html ").and_then(|b| b.split_once('\n')) else { continue };
                let id = format!("{}/0", a["id"].as_str().unwrap());
                let last = versions.iter().rfind(|v| v["creation"] == id);
                let content = last.map_or(rest.split("```").next().unwrap(), |v| v["content"].as_str().unwrap());
                out.push(json!({ "id": id, "name": name, "kind": "Page", "is": "web", "language": "html", "chatId": c["chatId"], "at": a["createdAt"], "shared": last.is_some(), "content": (*whole == id).then_some(content) }));
            }
            // the chat it was made in is gone
            for v in versions.iter().filter(|v| v["gone"] == true && v["changed"] == true) {
                out.push(json!({ "id": v["creation"], "name": v["name"], "kind": "Page", "is": "web", "language": "html", "chatId": c["chatId"], "at": v["at"], "shared": true, "content": (*whole == v["creation"]).then_some(&v["content"]) }));
            }
        }
        out
    }

    /// Lets the screen answer while something happens.
    async fn seen<T>(&self, what: impl Future<Output = T>) -> T {
        let screen = async {
            let mut done = HashSet::new();
            loop {
                let asks: Vec<_> = self.t.events.lock().unwrap().iter().filter_map(|e| if let Event::Creations { ask, project_id, whole } = e { Some((ask.clone(), json!(project_id), json!(whole))) } else { None }).collect();
                for (ask, project, whole) in asks {
                    if done.insert(ask.clone()) {
                        self.t.call("creations_found", json!({ "ask": ask, "all": self.found(&project, &whole).await })).await;
                    }
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        tokio::select! { out = what => out, () = screen => unreachable!() }
    }

    async fn ask(&self, to: Value, model: &str, words: &str) -> (String, Value) {
        let mut args = json!({ "text": words, "model": model, "effort": "off" });
        args.as_object_mut().unwrap().extend(to.as_object().unwrap().clone());
        let id = self.t.call("ask", args).await["chat"]["id"].as_str().unwrap().to_string();
        let m = self.seen(self.t.done(&id)).await;
        (id, m)
    }

    async fn main(&self, words: &str) -> (String, Value) {
        self.ask(json!({ "projectId": self.project, "main": true }), QWEN, words).await
    }

    async fn thread(&self, words: &str) -> (String, Value) {
        self.ask(json!({ "projectId": self.project }), QWEN, words).await
    }

    async fn on(&self, chat: &str, words: &str) -> Value {
        self.ask(json!({ "chatId": chat }), QWEN, words).await.1
    }

    async fn versions(&self, chat: &str) -> Vec<Value> {
        self.t.chat(chat).await["versions"].as_array().unwrap().clone()
    }

    fn asked(&self, app: &str) -> Value {
        self.t.world.state.questions(app).pop().unwrap()
    }

    fn may(&self) -> Vec<String> {
        let q = self.asked("strata");
        let tools = q["tools"].as_array().cloned().unwrap_or_default();
        let show = tools.iter().find(|t| t["function"]["name"] == "show_project_file");
        show.map_or(vec![], |t| serde_json::from_value(t["function"]["parameters"]["properties"]["name"]["enum"].clone()).unwrap())
    }
}

fn write(page: &str) -> String {
    format!("Write this:\n```html Harbour\n{page}```")
}

fn change(find: &str, put: &str) -> String {
    format!("Use: change_project_file {}", json!({ "name": "Harbour", "old_text": find, "new_text": put }))
}

fn last_words(q: &Value) -> String {
    q["messages"].as_array().unwrap().iter().rfind(|m| m["role"] == "user").unwrap()["content"].as_str().unwrap().into()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_thread_opens_and_changes_what_the_main_chat_made() {
    let d = Dock::new().await;
    let (main, made) = d.main(&write(PAGE)).await;
    let id = format!("{}/0", made["id"].as_str().unwrap());

    let (thread, m) = d.thread(r#"Use: show_project_file {"name":"Harbour"}"#).await;
    assert_eq!(d.may(), ["Harbour"]);
    assert!(m["body"].as_str().unwrap().contains("<p>Three boats</p>"), "{m}");
    let v = d.versions(&thread).await;
    assert_eq!((&v[0]["creation"], &v[0]["content"], &v[0]["changed"], &v[0]["message"]), (&json!(id), &json!(PAGE), &json!(false), &m["id"]));
    assert_eq!(m["steps"][0]["shown"], json!({ "did": "show", "version": v[0]["file"], "name": "Harbour" }));
    // nothing is different where it was made
    assert_eq!(d.versions(&main).await, Vec::<Value>::new());

    let m = d.on(&thread, &format!("{} then change_project_file {}", change("Three", "Four"), json!({ "name": "Harbour", "old_text": "The harbour", "new_text": "The big harbour" }))).await;
    let now = PAGE.replace("Three", "Four").replace("The harbour", "The big harbour");
    let there = d.versions(&main).await;
    // both changes of one answer are one version
    assert_eq!(there.len(), 1, "{there:?}");
    assert_eq!((&there[0]["content"], &there[0]["message"], &there[0]["chat"], &there[0]["gone"]), (&json!(now), &Value::Null, &json!(thread), &json!(false)));
    assert!(d.t.events.lock().unwrap().iter().any(|e| matches!(e, Event::Versions { chats } if chats.contains(&main) && chats.contains(&thread))));

    // the main chat is told, because its own words are old now
    let said = d.on(&main, "How many boats?").await;
    assert!(last_words(&d.asked("strata")).contains("[Changed in another conversation of this project since you wrote it: \"Harbour\"."), "{said}");
    assert_eq!(d.may(), ["Harbour"]);
    d.on(&main, &change("Four", "Five")).await;
    assert!(d.versions(&thread).await.iter().all(|v| v["content"] != json!(now.replace("Four", "Five"))));
    // once it was read and changed there, it is told no more
    d.on(&main, "And now?").await;
    assert!(!last_words(&d.asked("strata")).contains("[Changed in another conversation"));
    // the thread works on with the newest one
    let again = d.on(&thread, r#"Use: show_project_file {"name":"Harbour"}"#).await;
    assert!(again["body"].as_str().unwrap().contains("Five boats"), "{again}");

    // something else came after it, so it can't be taken back
    assert_eq!(d.t.code("undo_step", json!({ "id": m["steps"][0]["id"] })).await, "undo_late");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_is_taken_back_everywhere() {
    let d = Dock::new().await;
    let (main, _) = d.main(&write(PAGE)).await;
    let (thread, m) = d.thread(&change("Three", "Four")).await;
    assert_eq!(d.versions(&main).await.len(), 1);
    d.t.call("undo_step", json!({ "id": m["steps"][0]["id"] })).await;
    assert_eq!((d.versions(&main).await.len(), d.versions(&thread).await.len()), (0, 0));
    let m = d.t.done(&thread).await;
    assert_eq!(m["steps"][0]["shown"]["undone"], json!(true));
    let shown = d.on(&thread, r#"Use: show_project_file {"name":"Harbour"}"#).await;
    assert!(shown["body"].as_str().unwrap().contains("Three boats"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_lasts_when_either_chat_is_deleted() {
    let d = Dock::new().await;
    let (main, _) = d.main(&write(PAGE)).await;
    let (thread, _) = d.thread(&change("Three", "Four")).await;
    d.t.call("delete_chat", json!({ "id": thread })).await;
    let v = d.versions(&main).await;
    assert_eq!((v.len(), &v[0]["chat"]), (1, &Value::Null));
    let (other, _) = d.thread(&change("Four", "Five")).await;
    d.t.call("delete_chat", json!({ "id": main })).await;
    let v = d.versions(&other).await;
    assert_eq!((&v[0]["gone"], v[0]["content"].as_str().unwrap().contains("Five")), (&json!(true), true));
    // the next thread still finds it
    let (last, m) = d.thread(r#"Use: show_project_file {"name":"Harbour"}"#).await;
    assert!(m["body"].as_str().unwrap().contains("Five boats"), "{m}");
    for id in [other, last] {
        d.t.call("delete_chat", json!({ "id": id })).await;
    }
    d.thread("hello").await;
    assert_eq!(d.may(), Vec::<String>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_same_project_is_reached_and_nothing_local_goes_online() {
    let d = Dock::new().await;
    d.t.connect_online().await;
    d.main(&write(PAGE)).await;
    let other = d.t.call("save_project", json!({ "name": "Plane" })).await["id"].clone();
    d.ask(json!({ "projectId": other }), QWEN, "hello").await;
    assert_eq!(d.may(), Vec::<String>::new());
    d.ask(json!({}), QWEN, "hello").await;
    assert_eq!(d.may(), Vec::<String>::new());
    d.ask(json!({ "projectId": d.project }), FREE, "hello").await;
    let q = d.asked("online").to_string();
    assert!(!q.contains("Harbour") && !q.contains("Three boats"), "{q}");
    // what an online model made is there for one
    let (_, m) = d.ask(json!({ "projectId": other }), FREE, &write(PAGE)).await;
    assert_eq!(m["state"], "done");
    d.ask(json!({ "projectId": other }), FREE, "hello").await;
    // the local chat beside it doesn't matter
    assert!(d.asked("online").to_string().contains("Harbour"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_linked_creation_goes_with_the_question() {
    let d = Dock::new().await;
    let (main, made) = d.main(&write(PAGE)).await;
    let id = format!("{}/0", made["id"].as_str().unwrap());
    let copy = json!({ "id": id, "name": "Harbour", "kind": "web", "language": "html", "content": PAGE });
    let file = d.t.call("link_creation", copy.clone()).await;
    assert_eq!(file["link"], json!({ "creation": id, "kind": "web", "language": "html", "local": true }));

    // outside of the project it is a copy that the answer changes itself
    let (chat, _) = d.ask(json!({ "files": [file["id"]] }), QWEN, "What is this?").await;
    let q = d.asked("strata");
    assert!(last_words(&q).contains("<p>Three boats</p>") && last_words(&q).starts_with("[I linked \"Harbour\", a copy of something made earlier. You can change it without a tool"), "{q}");
    assert!(q["messages"][0]["content"].as_str().unwrap().contains("<<<<<<< SEARCH"));
    let v = d.versions(&chat).await;
    assert_eq!((&v[0]["creation"], &v[0]["content"], &v[0]["changed"]), (&json!(id), &json!(PAGE), &json!(false)));
    assert_eq!(d.versions(&main).await, Vec::<Value>::new());

    // in the project the tool changes it for everybody
    let file = d.t.call("link_creation", copy).await;
    d.ask(json!({ "projectId": d.project, "files": [file["id"]] }), QWEN, "What is this?").await;
    assert!(last_words(&d.asked("strata")).contains("[I linked \"Harbour\", which was made in this project. To change it, call change_project_file with this name.]"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_linked_conversation_is_read_as_it_was() {
    let d = Dock::new().await;
    let (main, _) = d.main("Write this: The storm comes on Friday.").await;
    let file = d.t.call("link_chat", json!({ "id": main })).await;
    assert_eq!((&file["name"], &file["link"]["chat"], &file["link"]["local"]), (&json!("Ship"), &json!(main), &json!(true)));
    d.on(&main, "Write this: No, on Sunday.").await;
    let (chat, _) = d.ask(json!({ "files": [file["id"]] }), QWEN, "When is the storm?").await;
    let said = last_words(&d.asked("strata"));
    assert!(said.contains("## The person\n\nWrite this: The storm comes on Friday.\n\n## The answer\n\nThe storm comes on Friday."), "{said}");
    assert!(!said.contains("Sunday") && said.ends_with("When is the storm?"), "{said}");
    // it stays when the conversation goes
    d.t.call("delete_chat", json!({ "id": main })).await;
    d.on(&chat, "Are you sure?").await;
    assert!(d.asked("strata").to_string().contains("on Friday"));
    assert_eq!(d.t.code("link_chat", json!({ "id": main })).await, "not_found");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_branch_keeps_what_was_changed_elsewhere_apart() {
    let d = Dock::new().await;
    let (main, made) = d.main(&write(PAGE)).await;
    d.on(&main, "Thanks").await;
    let branch = d.t.call("branch", json!({ "id": d.t.done(&main).await["id"] })).await["chat"]["id"].as_str().unwrap().to_string();
    d.thread(&change("Three", "Four")).await;
    assert_eq!(d.versions(&main).await.len(), 1);
    // the copy is a creation of its own
    assert_eq!(d.versions(&branch).await, Vec::<Value>::new());
    assert_ne!(d.t.chat(&branch).await["messages"][1]["id"], made["id"]);
}

//! What a model does in Prometheus itself when the person asks for it.

mod common;
use common::game::asking;
use common::*;
use prometheus_core::events::Event;
use serde_json::{json, Value};
use std::time::Duration;

const FREE: &str = "openrouter::google/gemma-4-31b:free";

struct Inside(Trial);

impl Inside {
    async fn new() -> Inside {
        Inside(Trial::new(&["strata"]).await)
    }

    /// Lets the model use a tool in a new conversation. Returns the conversation and the step once it is over.
    async fn does(&self, tool: &str, inputs: Value) -> (String, Value) {
        self.does_as(QWEN, tool, inputs).await
    }

    async fn does_as(&self, model: &str, tool: &str, inputs: Value) -> (String, Value) {
        let chat = self.0.ask(None, model, &format!("Use: {tool} {inputs}")).await;
        let m = self.0.done(&chat).await;
        (chat, m["steps"][0].clone())
    }

    /// The same for something that asks first.
    async fn asks(&self, tool: &str, inputs: Value) -> (String, Value) {
        let chat = self.0.ask(None, QWEN, &format!("Use: {tool} {inputs}")).await;
        let m = self.0.until(&chat, |m, _| asking(m).is_some()).await;
        (chat, asking(&m).unwrap().clone())
    }

    async fn reply(&self, chat: &str, step: &Value, mut reply: Value) -> Value {
        reply["id"] = step["id"].clone();
        self.0.call("reply", reply).await;
        self.0.done(chat).await["steps"][0].clone()
    }

    async fn undo(&self, step: &Value) {
        self.0.call("undo_step", json!({ "id": step["id"] })).await;
    }

    async fn start(&self) -> Value {
        self.0.call("start", json!({})).await
    }

    async fn project(&self, name: &str) -> Value {
        self.0.call("save_project", json!({ "name": name })).await
    }

    async fn projects(&self) -> Vec<Value> {
        self.start().await["projects"].as_array().unwrap().clone()
    }

    async fn facts(&self) -> Vec<String> {
        let all = self.0.call("memories", json!({})).await;
        all.as_array().unwrap().iter().map(|m| m["text"].as_str().unwrap().into()).collect()
    }

    /// What the model was told after it used the tool, as the pretend one repeats it.
    async fn found(&self, chat: &str) -> String {
        self.0.done(chat).await["body"].as_str().unwrap().split_once("I found: ").unwrap().1.trim().into()
    }

    /// A chat with something the pretend model answered.
    async fn talked(&self, words: &str) -> String {
        let chat = self.0.ask(None, QWEN, words).await;
        self.0.done(&chat).await;
        chat
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_setting_changes_at_once_and_can_be_taken_back() {
    let i = Inside::new().await;
    let (chat, step) = i.does("change_in_prometheus", json!({ "what": "setting", "name": "theme", "to": "dark" })).await;
    assert_eq!((&step["state"], &step["shown"]["names"], &step["shown"]["to"]), (&json!("done"), &json!(["theme"]), &json!("dark")));
    assert_eq!(step["shown"]["go"], json!({ "view": "settings", "part": "look" }));
    assert_eq!(i.start().await["settings"]["theme"], "dark");
    assert_eq!(i.found(&chat).await, "theme is dark now.");

    i.undo(&step).await;
    assert_eq!(i.start().await["settings"]["theme"], Value::Null, "it was never chosen before");
    let m = i.0.done(&chat).await;
    assert_eq!((&m["steps"][0]["shown"]["undone"], &m["steps"][0]["shown"]["back"]), (&json!(true), &Value::Null));
    assert_eq!(i.0.code("undo_step", json!({ "id": step["id"] })).await, "bad_request", "only once");
    // the model hears of it with the next question
    i.0.ask(Some(&chat), QWEN, "And now?").await;
    i.0.done(&chat).await;
    assert!(i.0.world.state.questions("strata").iter().any(|q| q["messages"].to_string().contains("The person took this back afterwards")));

    // what the person chose since is worth more
    let (_, step) = i.does("change_in_prometheus", json!({ "what": "setting", "name": "theme", "to": "dark" })).await;
    i.0.call("set", json!({ "key": "theme", "value": "light" })).await;
    assert_eq!(i.0.code("undo_step", json!({ "id": step["id"] })).await, "undo_late");
    assert_eq!(i.start().await["settings"]["theme"], "light");

    let (chat, step) = i.does("change_in_prometheus", json!({ "what": "setting", "name": "theme", "to": "pink" })).await;
    assert_eq!(step["state"], "failed");
    assert!(i.found(&chat).await.contains("theme can be: light, dark, windows."));
    let (chat, step) = i.does("change_in_prometheus", json!({ "what": "setting", "name": "running programs", "to": "on" })).await;
    assert_eq!((&step["state"], &step["shown"]["go"]["part"]), (&json!("failed"), &json!("programs")));
    assert!(i.found(&chat).await.starts_with("Only the person can do this."));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_conversation_begins_and_is_answered_by_itself() {
    let i = Inside::new().await;
    let (chat, step) = i.does("add_to_prometheus", json!({ "what": "conversation", "name": "Boat trip", "text": "Write this: Pack light." })).await;
    let id = step["shown"]["go"]["chat"].as_str().unwrap().to_string();
    let m = i.0.done(&id).await;
    assert_eq!(m["body"], "Pack light.");
    let new = i.0.chat(&id).await;
    assert_eq!((&new["chat"]["title"], &new["chat"]["parent"], &new["messages"][0]["writtenBy"]), (&json!("Boat trip"), &Value::Null, &json!("asked")));
    assert!(i.0.done(&chat).await["brings"].as_array().unwrap().is_empty());
    // a conversation that a model began can't go on doing things in the app, until the person writes in it
    let asked = |words: &str| i.0.world.state.questions("strata").into_iter().find(|q| q["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap().starts_with(words)).unwrap();
    assert!(!asked("Write this: Pack light.")["tools"].to_string().contains("_prometheus"));
    i.0.ask(Some(&id), QWEN, "And shoes?").await;
    i.0.done(&id).await;
    assert!(asked("And shoes?")["tools"].to_string().contains("add_to_prometheus"));
    // the person has gone on with it, so it stays
    assert_eq!(i.0.code("undo_step", json!({ "id": step["id"] })).await, "undo_late");

    let (_, step) = i.does("add_to_prometheus", json!({ "what": "conversation", "text": "Say something slowly" })).await;
    let id = step["shown"]["go"]["chat"].clone();
    i.undo(&step).await;
    assert_eq!(i.0.code("chat", json!({ "id": id })).await, "not_found");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_is_made_filled_and_changed() {
    let i = Inside::new().await;
    let (_, made) = i.does("add_to_prometheus", json!({ "what": "project", "name": "Garden", "text": "Answer in short lists.", "about": "The new garden" })).await;
    let id = made["shown"]["go"]["project"].clone();
    let p = i.projects().await[0].clone();
    assert_eq!((&p["id"], &p["name"], &p["instructions"], &p["about"]), (&id, &json!("Garden"), &json!("Answer in short lists."), &json!("The new garden")));
    let (chat, twice) = i.does("add_to_prometheus", json!({ "what": "project", "name": "garden" })).await;
    assert_eq!(twice["state"], "failed");
    assert!(i.found(&chat).await.contains("already"));

    // what it answered before becomes a file
    let chat = i.talked("Write this: Plant the tulips in October.").await;
    let use_it = json!({ "what": "file", "name": "Plan", "text": "last answer", "project": "Garden" });
    i.0.ask(Some(&chat), QWEN, &format!("Use: add_to_prometheus {use_it}")).await;
    let file = i.0.done(&chat).await["steps"][0].clone();
    let files = i.projects().await[0]["files"].clone();
    assert_eq!((&files[0]["name"], &file["shown"]["place"]), (&json!("Plan.md"), &json!("Garden")));
    assert_eq!(i.0.call("file_words", json!({ "id": files[0]["id"] })).await, "Plant the tulips in October.");
    assert_eq!(i.0.code("undo_step", json!({ "id": made["id"] })).await, "undo_late", "a project with something in it stays");

    // into the project, and out of it again
    let (_, moved) = i.does("change_in_prometheus", json!({ "what": "conversation", "field": "project", "to": "garden" })).await;
    assert_eq!(moved["shown"]["to"], "Garden");
    let here = moved["shown"]["go"]["chat"].as_str().unwrap().to_string();
    assert_eq!(i.0.chat(&here).await["chat"]["projectId"], id);
    i.undo(&moved).await;
    assert_eq!(i.0.chat(&here).await["chat"]["projectId"], Value::Null);

    let (_, more) = i.does("change_in_prometheus", json!({ "what": "project", "name": "Garden", "field": "add_to_instructions", "to": "Use metres." })).await;
    assert_eq!(i.projects().await[0]["instructions"], "Answer in short lists.\nUse metres.");
    i.undo(&more).await;
    assert_eq!(i.projects().await[0]["instructions"], "Answer in short lists.");
    let (_, leaf) = i.does("change_in_prometheus", json!({ "what": "project", "name": "Garden", "field": "icon", "to": "Leaf" })).await;
    assert_eq!((&leaf["state"], &i.projects().await[0]["icon"]), (&json!("done"), &json!("leaf")));

    i.undo(&file).await;
    let (_, step) = i.does("add_to_prometheus", json!({ "what": "project", "name": "Mistake" })).await;
    i.undo(&step).await;
    assert_eq!(i.projects().await.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_person_decides_what_goes() {
    let i = Inside::new().await;
    let (a, b, c) = (i.talked("Write this: one").await, i.talked("Write this: two").await, i.talked("Write this: three").await);
    for (id, title) in [(&a, "Old a"), (&b, "Old b"), (&c, "Old c")] {
        i.0.call("change_chat", json!({ "id": id, "title": title })).await;
    }
    let use_it = json!({ "what": "conversation", "names": ["Old a", "old b", "Old z"], "how": "archive" });
    let (chat, step) = i.asks("remove_from_prometheus", use_it.clone()).await;
    let ask = &step["shown"]["ask"];
    assert_eq!((&ask["what"], &ask["items"][0]["name"], &ask["items"][1]["name"], ask["items"].as_array().unwrap().len()), (&json!("remove"), &json!("Old a"), &json!("Old b"), 2));
    assert_eq!(i.0.chat(&a).await["chat"]["archived"], false, "nothing happens before the yes");
    let step = i.reply(&chat, &step, json!({ "yes": true, "picked": [1] })).await;
    assert_eq!((&step["state"], &step["shown"]["names"]), (&json!("done"), &json!(["Old b"])));
    let said = i.found(&chat).await;
    assert!(said.contains("The person kept: \"Old a\"") && said.contains("no conversation called \"Old z\""), "{said}");
    assert_eq!((&i.0.chat(&a).await["chat"]["archived"], &i.0.chat(&b).await["chat"]["archived"]), (&json!(false), &json!(true)));
    i.undo(&step).await;
    assert_eq!(i.0.chat(&b).await["chat"]["archived"], false);

    let (chat, step) = i.asks("remove_from_prometheus", use_it).await;
    let step = i.reply(&chat, &step, json!({ "yes": false })).await;
    assert_eq!(step["state"], "refused");
    assert_eq!(i.0.chat(&a).await["chat"]["archived"], false);

    let (chat, step) = i.asks("remove_from_prometheus", json!({ "what": "conversation", "names": ["Old a", "Old b"], "how": "delete" })).await;
    let step = i.reply(&chat, &step, json!({ "yes": true })).await;
    assert_eq!(step["shown"]["back"], Value::Null, "what is deleted can't be brought back");
    assert_eq!(i.0.code("chat", json!({ "id": a })).await, "not_found");

    // the conversation it is asked in goes once it has said so
    let (chat, step) = i.asks("remove_from_prometheus", json!({ "what": "conversation", "names": ["this"], "how": "delete" })).await;
    assert_eq!(step["shown"]["ask"]["here"], true);
    i.0.call("reply", json!({ "id": step["id"], "yes": true })).await;
    for _ in 0..500 {
        if i.0.try_call("chat", json!({ "id": chat })).await.is_err() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("still there");
}

/// As a small model wrote them.
#[tokio::test(flavor = "multi_thread")]
async fn what_a_small_model_leaves_out_is_understood() {
    let i = Inside::new().await;
    let (chat, step) = i.does("change_in_prometheus", json!({ "what": "conversation", "name": "this conversation", "to": "Fish" })).await;
    assert_eq!((&step["state"], &step["shown"]["field"], &i.0.chat(&chat).await["chat"]["title"]), (&json!("done"), &json!("name"), &json!("Fish")));
    let (chat, step) = i.does("change_in_prometheus", json!({ "what": "setting", "name": "web_search", "to": "false" })).await;
    assert_eq!((&step["state"], &step["shown"]["what"], &i.0.chat(&chat).await["chat"]["web"]), (&json!("done"), &json!("conversation"), &json!(false)));
    assert_eq!(i.start().await["settings"]["web"], Value::Null, "the other conversations keep it");
    let (chat, _) = i.does("change_in_prometheus", json!({ "what": "conversation", "to": "on" })).await;
    assert!(i.found(&chat).await.starts_with("Nothing was done yet."));
}

/// A conversation is called after what was asked in it, so the request holds the same words as what it is about.
#[tokio::test(flavor = "multi_thread")]
async fn a_word_finds_all_that_are_about_it_and_not_the_request() {
    let i = Inside::new().await;
    for title in ["Printer does not print", "Old printer trouble", "Boat"] {
        let id = i.talked("hello").await;
        i.0.call("change_chat", json!({ "id": id, "title": title })).await;
    }
    let chat = i.0.ask(None, QWEN, r#"Delete chats about printers. Use: remove_from_prometheus {"what":"conversation","names":["printers"],"how":"delete"}"#).await;
    let m = i.0.until(&chat, |m, _| asking(m).is_some()).await;
    let mut names: Vec<_> = asking(&m).unwrap()["shown"]["ask"]["items"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap().to_string()).collect();
    names.sort();
    assert_eq!(names, ["Old printer trouble", "Printer does not print"]);
    i.reply(&chat, asking(&m).unwrap(), json!({ "yes": false })).await;

    let chat = i.0.ask(None, QWEN, r#"What about my boat? Use: look_in_prometheus {"what":"conversations","words":"boat"}"#).await;
    i.0.done(&chat).await;
    let said = i.found(&chat).await;
    assert!(said.contains("\"Boat\"") && !said.contains("What about"), "{said}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_goes_with_its_main_conversation() {
    let i = Inside::new().await;
    let project = i.project("Boat").await["id"].clone();
    let main = i.0.call("ask", json!({ "projectId": project, "main": true, "text": "Hello", "model": QWEN, "effort": "off" })).await["chat"]["id"].as_str().unwrap().to_string();
    i.0.done(&main).await;
    let (chat, step) = i.does("remove_from_prometheus", json!({ "what": "conversation", "names": ["Boat"], "how": "archive" })).await;
    assert_eq!(step["state"], "failed");
    assert!(i.found(&chat).await.contains("main conversation of a project"));
    assert_eq!(i.0.code("change_chat", json!({ "id": main, "archived": true })).await, "bad_request");

    let (chat, step) = i.asks("remove_from_prometheus", json!({ "what": "project", "names": ["Boat"], "how": "archive" })).await;
    assert_eq!(step["shown"]["ask"]["items"][0]["about"], json!({ "chats": 1, "files": 0 }));
    i.reply(&chat, &step, json!({ "yes": true })).await;
    assert_eq!(i.projects().await[0]["archived"], true);
    let (_, step) = i.does("remove_from_prometheus", json!({ "what": "project", "names": ["Boat"], "how": "bring_back" })).await;
    assert_eq!((&step["state"], &step["shown"]["go"]["project"]), (&json!("done"), &project));
    assert_eq!(i.projects().await[0]["archived"], false);

    let (chat, step) = i.asks("remove_from_prometheus", json!({ "what": "project", "names": ["Boat"], "how": "delete" })).await;
    i.reply(&chat, &step, json!({ "yes": true })).await;
    assert!(i.projects().await.is_empty());
    assert_eq!(i.0.chat(&main).await["chat"]["projectId"], Value::Null, "its conversations stay");
}

#[tokio::test(flavor = "multi_thread")]
async fn memory_is_kept_changed_and_forgotten() {
    let i = Inside::new().await;
    let (_, saved) = i.does("add_to_prometheus", json!({ "what": "memory", "text": "You have a boat. Learn this: you: You have two boats." })).await;
    assert_eq!(i.facts().await, ["You have a boat. Learn this: you: You have two boats."]);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(i.facts().await.len(), 1, "the question is not read for facts again");
    i.undo(&saved).await;
    assert!(i.facts().await.is_empty());

    for text in ["You have a boat.", "You live in Lyon."] {
        i.0.call("write_fact", json!({ "text": text, "kind": "you" })).await;
    }
    let (_, step) = i.does("change_in_prometheus", json!({ "what": "memory", "name": "You have a boat", "to": "You have a sailing boat." })).await;
    assert!(i.facts().await.contains(&"You have a sailing boat.".to_string()));
    i.undo(&step).await;
    assert!(i.facts().await.contains(&"You have a boat.".to_string()));

    let (chat, step) = i.asks("remove_from_prometheus", json!({ "what": "memory", "names": ["everything"], "how": "delete" })).await;
    assert_eq!(step["shown"]["ask"]["items"].as_array().unwrap().len(), 2);
    let step = i.reply(&chat, &step, json!({ "yes": true })).await;
    assert!(i.facts().await.is_empty());
    i.undo(&step).await;
    assert_eq!(i.facts().await.len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn creations_are_found_by_the_screen() {
    let i = Inside::new().await;
    let made = i.talked("code").await;
    let answer = i.0.done(&made).await["id"].as_str().unwrap().to_string();
    let mark = format!("{answer}/0");
    let all = json!([{ "id": mark, "name": "water.glsl", "kind": "Document", "chatId": made, "at": 1 }]);
    // stands for a screen that is open
    let screen = async |chat: &str| {
        for _ in 0..500 {
            let ask = i.0.events.lock().unwrap().iter().rev().find_map(|e| if let Event::Creations { ask } = e { Some(ask.clone()) } else { None });
            if let Some(ask) = ask {
                i.0.call("creations_found", json!({ "ask": ask, "all": all })).await;
            }
            let m = i.0.chat(chat).await["messages"].as_array().unwrap().last().unwrap().clone();
            if m["state"] == "done" || asking(&m).is_some() {
                return m;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("nothing happened")
    };
    let chat = i.0.ask(None, QWEN, &format!("Use: look_in_prometheus {}", json!({ "what": "creations" }))).await;
    let m = screen(&chat).await;
    assert!(m["body"].as_str().unwrap().contains("- \"water.glsl\" (document, made in"), "{m}");

    let chat = i.0.ask(None, QWEN, &format!("Use: remove_from_prometheus {}", json!({ "what": "creation", "names": ["water.glsl"], "how": "archive" }))).await;
    let m = screen(&chat).await;
    let step = i.reply(&chat, asking(&m).unwrap(), json!({ "yes": true })).await;
    let marks = i.0.call("creations", json!({ "from": 0 })).await["marked"].clone();
    assert_eq!((&marks[0]["id"], &marks[0]["hidden"]), (&json!(mark), &json!(true)));
    i.undo(&step).await;
    assert_eq!(i.0.call("creations", json!({ "from": 0 })).await["marked"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn models_and_connectors() {
    let i = Inside::new().await;
    i.0.connect_online().await;
    let (chat, _) = i.does("look_in_prometheus", json!({ "what": "connectors" })).await;
    let said = i.found(&chat).await;
    assert!(said.contains("- \"GitHub\" (not connected)") && said.contains("\"OpenRouter\" (online service, connected, "), "{said}");
    let (chat, _) = i.does("look_in_prometheus", json!({ "what": "models", "words": "qwen4" })).await;
    let said = i.found(&chat).await;
    assert!(said.contains("answers here"), "{said}");

    let (_, step) = i.does("change_in_prometheus", json!({ "what": "setting", "name": "model_for_new_conversations", "to": "qwen4" })).await;
    assert_eq!((&step["state"], &i.start().await["settings"]["model"]), (&json!("done"), &json!(QWEN)));
    let (_, step) = i.does("change_in_prometheus", json!({ "what": "model", "name": "this", "field": "favourite", "to": "true" })).await;
    assert_eq!(i.start().await["favourites"], json!([QWEN]));
    i.undo(&step).await;
    assert_eq!(i.start().await["favourites"], json!([]));

    // what a local model answered stays here, unless the person says otherwise
    let (chat, step) = i.asks("change_in_prometheus", json!({ "what": "conversation", "field": "model", "to": "gemma-4-31b" })).await;
    assert_eq!((&step["shown"]["ask"]["what"], &step["shown"]["ask"]["service"]), (&json!("to_cloud"), &json!("OpenRouter")));
    let refused = i.reply(&chat, &step, json!({ "yes": false })).await;
    assert_eq!((&refused["state"], &i.0.chat(&chat).await["chat"]["model"]), (&json!("refused"), &json!(QWEN)));

    let (chat, step) = i.asks("remove_from_prometheus", json!({ "what": "connector", "names": ["OpenRouter"], "how": "delete" })).await;
    i.reply(&chat, &step, json!({ "yes": true })).await;
    assert!(!i.0.call("sources", json!({})).await.to_string().contains("OpenRouter"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_model_online_learns_nothing_that_stays_here() {
    let i = Inside::new().await;
    i.0.connect_online().await;
    i.talked("My secret garden").await;
    i.0.call("write_fact", json!({ "text": "You have a boat.", "kind": "you" })).await;
    let (chat, _) = i.does_as(FREE, "look_in_prometheus", json!({ "what": "conversations" })).await;
    let said = i.found(&chat).await;
    assert!(!said.contains("secret") && said.contains("1 conversations were answered by models on the person's PC"), "{said}");
    let (chat, _) = i.does_as(FREE, "look_in_prometheus", json!({ "what": "conversations", "words": "My secret garden" })).await;
    assert!(!i.found(&chat).await.contains("You said"));
    let (chat, step) = i.does_as(FREE, "look_in_prometheus", json!({ "what": "memory" })).await;
    assert_eq!(step["state"], "failed");
    assert!(!i.found(&chat).await.contains("boat"));

    // it can save what it is told, and turning memory on for it is the person's to decide
    i.does_as(FREE, "add_to_prometheus", json!({ "what": "memory", "text": "You like tea." })).await;
    assert_eq!(i.facts().await.len(), 2);
    let (chat, step) = i.asks("change_in_prometheus", json!({ "what": "setting", "name": "memory_for_cloud_models", "to": "on" })).await;
    assert_eq!(step["shown"]["ask"]["what"], "memory_cloud");
    i.reply(&chat, &step, json!({ "yes": true })).await;
    assert_eq!(i.start().await["settings"]["memoryCloud"], true);
}

#[tokio::test(flavor = "multi_thread")]
async fn writing_in_an_archived_conversation_brings_it_back() {
    let i = Inside::new().await;
    let chat = i.talked("Hello").await;
    i.0.call("change_chat", json!({ "id": chat, "archived": true })).await;
    assert_eq!(i.0.chat(&chat).await["chat"]["archived"], true);
    i.0.ask(Some(&chat), QWEN, "Still there?").await;
    i.0.done(&chat).await;
    assert_eq!(i.0.chat(&chat).await["chat"]["archived"], false);
}

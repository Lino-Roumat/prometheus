//! Threads in a project: its main chat, the work it shares out, and chats branched off from others.

mod common;
use common::*;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const FREE: &str = "openrouter::google/gemma-4-31b:free";

struct Game {
    t: Trial,
    project: String,
}

fn asking(m: &Value) -> Option<&Value> {
    m["steps"].as_array()?.iter().find(|s| s["state"] == "asking")
}

/// The words that let the pretend model share out these jobs.
fn give(jobs: &[(&str, &str)]) -> String {
    let threads: Vec<Value> = jobs.iter().map(|(name, job)| json!({ "name": name, "job": job })).collect();
    format!("Use: start_threads {}", json!({ "threads": threads }))
}

impl Game {
    async fn new() -> Game {
        let t = Trial::new(&["strata"]).await;
        let project = t.call("save_project", json!({ "name": "Video game" })).await["id"].as_str().unwrap().to_string();
        Game { t, project }
    }

    /// Asks in the main chat. Returns its id.
    async fn main(&self, words: &str) -> String {
        self.with(QWEN, true, words).await
    }

    async fn with(&self, model: &str, main: bool, words: &str) -> String {
        let v = self.t.call("ask", json!({ "projectId": self.project, "main": main, "text": words, "model": model, "effort": "off" })).await;
        v["chat"]["id"].as_str().unwrap().into()
    }

    /// Shares out jobs and answers the question about them.
    async fn share(&self, jobs: &[(&str, &str)], reply: Value) -> String {
        let main = self.main(&give(jobs)).await;
        self.answer(&main, reply).await;
        main
    }

    async fn answer(&self, main: &str, mut reply: Value) {
        let m = self.t.until(main, |m, _| asking(m).is_some()).await;
        reply["id"] = asking(&m).unwrap()["id"].clone();
        self.t.call("reply", reply).await;
    }

    async fn chats(&self) -> Vec<Value> {
        self.t.call("chats", json!({})).await.as_array().unwrap().clone()
    }

    async fn thread(&self, name: &str) -> Value {
        self.chats().await.into_iter().find(|c| c["title"] == name).unwrap_or_else(|| panic!("no thread {name}"))
    }

    async fn id(&self, name: &str) -> String {
        self.thread(name).await["id"].as_str().unwrap().into()
    }

    /// Waits until the main chat has answered this many questions, and gives back all its messages.
    async fn answered(&self, main: &str, times: usize) -> Vec<Value> {
        let since = Instant::now();
        while since.elapsed() < PATIENCE {
            let c = self.t.chat(main).await;
            let all = c["messages"].as_array().unwrap();
            if all.len() == times * 2 && c["running"].is_null() {
                return all.clone();
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("waited too long: {}", self.t.chat(main).await);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_has_one_main_chat_with_its_name() {
    let g = Game::new().await;
    let thread = g.with(QWEN, false, "What makes a good title?").await;
    let main = g.main("Hello").await;
    g.t.done(&main).await;
    assert_eq!(g.main("And again").await, main);
    g.t.done(&main).await;
    g.t.done(&thread).await;
    let c = g.t.chat(&main).await["chat"].clone();
    assert_eq!((&c["title"], &c["main"], &c["last"]), (&json!("Video game"), &json!(true), &json!("done")));
    assert_eq!(g.t.chat(&thread).await["chat"]["main"], false);

    g.t.call("save_project", json!({ "id": g.project, "name": "Space game" })).await;
    assert_eq!(g.t.chat(&main).await["chat"]["title"], "Space game");
    let other = g.t.call("save_project", json!({ "name": "Other" })).await;
    assert_eq!(g.t.code("change_chat", json!({ "id": main, "projectId": other["id"] })).await, "bad_request");
    // without its project it is a chat like any other
    g.t.call("delete_project", json!({ "id": g.project })).await;
    let c = g.t.chat(&main).await["chat"].clone();
    assert_eq!((&c["main"], &c["projectId"]), (&json!(false), &Value::Null));
}

#[tokio::test(flavor = "multi_thread")]
async fn work_is_shared_out_after_a_yes_and_comes_back() {
    let g = Game::new().await;
    let jobs = [("Act one", "Write this: The hero leaves home."), ("Act two", "Write this: The hero is betrayed."), ("Music", "Write this: Drums.")];
    let main = g.main("My game is about a lighthouse").await;
    g.t.done(&main).await;
    let notes = g.t.call("add_file", json!({ "name": "notes.txt", "mime": "text/plain", "size": 23, "text": "The hero is called Ada." })).await;
    let asked = json!({ "projectId": g.project, "main": true, "text": give(&jobs), "files": [notes["id"]], "model": QWEN, "effort": "off" });
    g.t.call("ask", asked).await;
    let m = g.t.until(&main, |m, _| asking(m).is_some()).await;
    let shown = &asking(&m).unwrap()["shown"];
    assert_eq!((&shown["ask"]["what"], &shown["threads"][1]["name"]), (&json!("threads"), &json!("Act two")));
    assert_eq!(g.chats().await.len(), 1, "nothing starts before the yes");

    g.answer(&main, json!({ "yes": true, "picked": [0, 1] })).await;
    let all = g.answered(&main, 3).await[2..].to_vec();
    let started = all[1]["steps"][0]["shown"]["threads"].as_array().unwrap().clone();
    assert_eq!(started.len(), 2);
    assert_eq!(started[0]["chat"], g.id("Act one").await);
    assert!(all[1]["body"].as_str().unwrap().contains("The person left out \"Music\""));

    let back = &all[2];
    assert_eq!((&back["writtenBy"], &back["body"]), (&json!("results"), &json!("")));
    assert_eq!(back["brings"].as_array().unwrap().iter().map(|b| b["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Act one", "Act two"]);
    let read = all[3]["body"].as_str().unwrap();
    assert!(read.contains("<thread name=\"Act one\">\nThe hero leaves home.") && read.contains("The hero is betrayed.") && read.contains("\"Act two\" (done)"), "{read}");

    let thread = g.thread("Act one").await;
    assert_eq!((&thread["given"], &thread["named"], &thread["last"]), (&json!(true), &json!(true), &json!("done")));
    let job = &g.t.chat(thread["id"].as_str().unwrap()).await["messages"][0];
    assert_eq!((&job["writtenBy"], &job["body"]), (&json!("job"), &json!("Write this: The hero leaves home.")));
    // the thread is told what it is, and nobody learns about the person from the words of a model
    let told: Vec<String> = g.t.world.state.questions("strata").iter().map(|q| q["messages"].to_string()).filter(|q| q.contains("This chat is a thread")).collect();
    assert_eq!(told.len(), 2);
    assert!(told.iter().all(|q| q.contains("My game is about a lighthouse") && q.contains("The hero is called Ada.") && !q.contains("You said:")), "{told:?}");
    let learned = g.t.world.state.learned_from();
    assert!(learned.iter().all(|q| !q.to_string().contains("Write this: The hero") || q.to_string().contains("start_threads")), "{learned:?}");

    // it is brought once, and the next question only gets what is short
    g.main("Thanks").await;
    let all = g.answered(&main, 4).await;
    assert_eq!(all[6]["brings"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_starts_after_a_no() {
    let g = Game::new().await;
    let main = g.share(&[("Act one", "x"), ("Act two", "y")], json!({ "yes": false, "words": "Only one act" })).await;
    let m = g.t.done(&main).await;
    assert_eq!((&m["steps"][0]["state"], &m["steps"][0]["shown"]["words"]), (&json!("refused"), &json!("Only one act")));
    assert_eq!(g.chats().await.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_thread_can_be_given_more_to_do() {
    let g = Game::new().await;
    let main = g.share(&[("Act one", "Write this: The hero leaves home.")], json!({ "yes": true })).await;
    g.answered(&main, 2).await;
    let first = g.id("Act one").await;
    g.share(&[("act one", "Write this: The hero takes a boat.")], json!({ "yes": true })).await;
    let all = g.answered(&main, 4).await;
    assert_eq!(all[6]["brings"][0]["thread"], json!(first));
    assert!(all[7]["body"].as_str().unwrap().contains("The hero takes a boat."));
    assert_eq!(g.t.chat(&first).await["messages"].as_array().unwrap().len(), 4);
    assert_eq!(g.chats().await.len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_person_goes_first_and_hears_what_is_done() {
    let g = Game::new().await;
    let jobs = [("Act one", "Write this: The hero leaves home."), ("Act two", "slowly"), ("Act three", "slowly")];
    let main = g.share(&jobs, json!({ "yes": true })).await;
    // it says that they started before the first of them begins
    g.t.until(&main, |m, _| m["steps"][0]["state"] == "done").await;
    assert_eq!(g.t.chat(&g.id("Act one").await).await["messages"][1]["state"], "waiting");
    g.t.done(&main).await;
    g.t.done(&g.id("Act one").await).await;
    // act two is being written, act three waits, and this passes it
    let third = json!(g.id("Act three").await);
    let now = g.t.call("start", json!({})).await;
    assert!(now["busy"].as_array().unwrap().contains(&third) && now["waiting"] == json!([third]), "{now}");
    g.main("How far are you?").await;
    let all = g.answered(&main, 2).await;
    assert_eq!(all[2]["brings"].as_array().unwrap().len(), 1);
    let read = all[3]["body"].as_str().unwrap();
    assert!(read.contains("The hero leaves home.") && read.contains("\"Act three\" (working)") && read.contains("How far are you?"), "{read}");
    // the others come once both are done
    let all = g.answered(&main, 3).await;
    assert_eq!(all[4]["brings"].as_array().unwrap().iter().map(|b| b["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Act two", "Act three"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn stopping_all_is_quiet_and_going_on_brings_the_rest() {
    let g = Game::new().await;
    let main = g.share(&[("Act one", "slowly"), ("Act two", "slowly")], json!({ "yes": true })).await;
    g.t.done(&main).await;
    g.t.call("stop_threads", json!({ "id": main })).await;
    for name in ["Act one", "Act two"] {
        assert_eq!(g.t.done(&g.id(name).await).await["state"], "stopped");
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(g.t.chat(&main).await["messages"].as_array().unwrap().len(), 2);

    g.t.call("resume_threads", json!({ "id": main })).await;
    let all = g.answered(&main, 2).await;
    assert!(all[2]["brings"].as_array().unwrap().iter().all(|b| b["answer"].is_string()));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_thread_is_not_waited_for() {
    let g = Game::new().await;
    let main = g.share(&[("Act one", "Write this: The hero leaves home."), ("Act two", "slowly")], json!({ "yes": true })).await;
    g.t.done(&main).await;
    g.t.done(&g.id("Act one").await).await;
    g.t.call("delete_chat", json!({ "id": g.id("Act two").await })).await;
    let all = g.answered(&main, 2).await;
    assert_eq!(all[2]["brings"].as_array().unwrap().iter().map(|b| b["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Act one"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_main_chat_leaves_the_old_one_as_a_thread() {
    let g = Game::new().await;
    let old = g.share(&[("Act one", "slowly")], json!({ "yes": true })).await;
    g.t.done(&old).await;
    g.t.call("end_main", json!({ "id": g.project, "title": "Main chat until today" })).await;
    let c = g.t.chat(&old).await["chat"].clone();
    assert_eq!((&c["title"], &c["main"], &c["projectId"]), (&json!("Main chat until today"), &json!(false), &json!(g.project)));
    let new = g.main("Hello").await;
    assert_ne!(new, old);
    // what the old one asked for still comes back to it, and it hands out nothing more
    let all = g.answered(&old, 2).await;
    assert_eq!(all[2]["brings"][0]["name"], "Act one");
    let chats = g.chats().await.len();
    let m = g.t.done(&g.t.ask(Some(&old), QWEN, &give(&[("Act two", "x")])).await).await;
    assert_eq!((&m["steps"][0]["state"], g.chats().await.len()), (&json!("failed"), chats));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_thread_that_failed_comes_later() {
    let g = Game::new().await;
    let main = g.share(&[("Act one", "break"), ("Act two", "Write this: The end.")], json!({ "yes": true })).await;
    let all = g.answered(&main, 2).await;
    let brings = all[2]["brings"].as_array().unwrap();
    let missing: Vec<&Value> = brings.iter().filter(|b| b["answer"].is_null()).collect();
    assert_eq!((brings.len(), &missing[0]["name"]), (2, &json!("Act one")));
    assert!(all[3]["body"].as_str().unwrap().contains("did not finish"));
    // the person says it another way in the thread, and what comes of it goes to the main chat as well
    let act = g.id("Act one").await;
    g.t.ask(Some(&act), QWEN, "Write this: A start.").await;
    let all = g.answered(&main, 3).await;
    assert!(all[5]["body"].as_str().unwrap().contains("A start."));
}

#[tokio::test(flavor = "multi_thread")]
async fn threads_read_each_other_and_nothing_local_goes_online() {
    let g = Game::new().await;
    g.t.connect_online().await;
    let old = g.with(QWEN, false, "Write this: The villain is a [1] robot.").await;
    g.t.done(&old).await;
    g.t.call("change_chat", json!({ "id": old, "title": "The villain" })).await;
    // without a main chat, chats of a project don't know of each other
    let other = g.with(QWEN, false, "Use: read_thread {\"name\":\"The villain\"}").await;
    assert_eq!(g.t.done(&other).await["steps"], json!([]));
    // its name holds the same word until the model finds a better one, and then "villain" could be either
    g.t.call("delete_chat", json!({ "id": other })).await;

    let main = g.main("Use: read_thread {\"name\":\"villain\"}").await;
    let m = g.t.done(&main).await;
    assert_eq!(m["steps"][0]["shown"], json!({ "name": "The villain", "chat": old }));
    assert!(m["body"].as_str().unwrap().contains("The villain is a [1] robot."));

    g.with(FREE, true, "Use: read_thread {\"name\":\"The villain\"}").await;
    g.t.done(&main).await;
    let asked = g.t.world.state.asked.lock().unwrap().iter().rfind(|(app, _)| app == "online").unwrap().1.clone();
    assert!(!asked["tools"].to_string().contains("The villain"), "{asked}");
    let threads = asked["messages"].to_string();
    assert!(!threads.contains("The threads of this project"), "{threads}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_branch_is_a_chat_of_its_own() {
    let g = Game::new().await;
    let chat = g.with(QWEN, false, "code one").await;
    let first = g.t.done(&chat).await;
    g.t.ask(Some(&chat), QWEN, "Second question").await;
    g.t.done(&chat).await;

    let v = g.t.call("branch", json!({ "id": first["id"] })).await;
    let branch = v["chat"]["id"].as_str().unwrap().to_string();
    let messages = v["messages"].as_array().unwrap();
    assert_eq!((messages.len(), &messages[1]["copied"], &messages[1]["body"]), (2, &json!(true), &first["body"]));
    assert_eq!((&v["chat"]["branchOf"], &v["chat"]["projectId"]), (&json!(chat), &json!(g.project)));
    assert_eq!(v["chat"]["title"], g.t.chat(&chat).await["chat"]["title"]);
    // what was made before is still only there once
    assert_eq!(g.t.call("creations", json!({ "from": 0 })).await["chats"].as_array().unwrap().len(), 1);

    g.t.ask(Some(&branch), QWEN, "Another way").await;
    assert_eq!(g.t.chat(&branch).await["chat"]["title"], "Another way");
    g.t.done(&branch).await;
    assert_eq!(g.t.chat(&branch).await["messages"].as_array().unwrap().len(), 4);
    assert_eq!(g.t.chat(&chat).await["messages"].as_array().unwrap().len(), 4);
    assert_eq!(g.t.chat(&chat).await["messages"][2]["body"], "Second question");
    // a branch of a branch, and the original goes
    let again = g.t.call("branch", json!({ "id": g.t.done(&branch).await["id"] })).await;
    g.t.call("delete_chat", json!({ "id": chat })).await;
    let left = g.t.chat(&branch).await;
    assert_eq!((&left["chat"]["branchOf"], left["messages"].as_array().unwrap().len()), (&Value::Null, 4));
    assert_eq!(again["chat"]["branchOf"], json!(branch));
    assert_eq!(g.t.code("branch", json!({ "id": messages[0]["id"] })).await, "bad_request");
}

#[tokio::test(flavor = "multi_thread")]
async fn only_one_thread_at_a_time_changes_the_folder() {
    let g = Game::new().await;
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("story.txt"), "Once").unwrap();
    g.t.app.set_folder(&g.project, folder.path()).unwrap();
    let write = |path: &str| format!("write_file {}", json!({ "path": path, "text": "x" }));
    // the first one changes a file, then goes on for a while
    let one = g.with(QWEN, false, &format!("Use: {} then run {}", write("one.txt"), json!({ "command": "sleep 7", "why": "waits" }))).await;
    g.t.until(&one, |m, _| m["steps"].as_array().unwrap().len() == 2).await;
    let two = g.with(QWEN, false, &format!("Use: {}", write("two.txt"))).await;
    let waits = g.t.until(&two, |m, _| m["steps"][0]["shown"]["waits"] == true).await;
    assert_eq!(waits["steps"][0]["state"], "running");
    assert!(!folder.path().join("two.txt").exists());
    let m = g.t.done(&two).await;
    assert_eq!(m["steps"][0]["state"], "done", "{m}");
    assert!(folder.path().join("one.txt").exists() && folder.path().join("two.txt").exists());
}

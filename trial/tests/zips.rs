//! Zips: what is kept of them, and what the model gets when they are longer than its memory.

mod common;
use common::*;
use serde_json::{json, Value};
use std::io::Read;

/// Holds 4,096 tokens, about 14,000 letters.
const SMALL: &str = "ollama::qwen3:8b";

fn found(files: &[(&str, &str)], left: &[&str]) -> Value {
    let files: Vec<Value> = files.iter().map(|(n, t)| json!({ "name": n, "text": t })).collect();
    json!({ "name": "sea.zip", "mime": "application/zip", "size": 9, "zip": { "files": files, "left": left } })
}

fn filler(times: usize) -> String {
    "The tide rises and falls twice a day along most coasts.\n".repeat(times)
}

async fn ask(t: &Trial, chat: Option<&str>, model: &str, text: &str, files: &[&Value]) -> (String, Value) {
    let ids: Vec<&Value> = files.iter().map(|f| &f["id"]).collect();
    let v = t.call("ask", json!({ "chatId": chat, "text": text, "files": ids, "model": model, "effort": "off" })).await;
    let id: String = v["chat"]["id"].as_str().unwrap().into();
    let m = t.done(&id).await;
    assert_eq!(m["state"], "done", "{m}");
    (id, m)
}

fn sent(t: &Trial) -> Vec<String> {
    let all = t.world.state.questions("ollama").last().unwrap()["messages"].clone();
    all.as_array().unwrap().iter().map(|m| m["content"].as_str().unwrap().to_string()).collect()
}

#[tokio::test]
async fn every_file_in_a_zip_reaches_the_model_except_passwords() {
    let t = Trial::new(&["ollama"]).await;
    let zip = t.call("add_file", found(&[("app/main.rs", "fn main() {}"), ("app/.env", "KEY=hunter2")], &["app/logo.png"])).await;
    assert_eq!((&zip["kind"], &zip["inside"]), (&json!("text"), &json!([1, 3])));
    let (chat, m) = ask(&t, None, GEMMA, "what is this?", &[&zip]).await;
    let question = &sent(&t)[1];
    assert_eq!(question, "[About sea.zip: Prometheus can't read these files in it: app/logo.png. These may hold passwords, so they were left out: app/.env.]\n\n<file name=\"sea.zip/app/main.rs\">\nfn main() {}\n</file>\n\nwhat is this?");
    assert_eq!(m["filesLeft"], Value::Null);
    // the person sees the same as the model
    assert_eq!(t.chat(&chat).await["messages"][0]["files"][0]["inside"], json!([1, 3]));
    let kept = t.call("zip_files", json!({ "id": zip["id"] })).await;
    assert_eq!(kept, json!({ "files": [{ "name": "app/main.rs", "text": "fn main() {}" }], "left": ["app/logo.png"], "secret": ["app/.env"] }));
    assert!(!std::fs::read(t.folder.path().join("prometheus.db")).unwrap().windows(7).any(|w| w == b"hunter2"));
}

#[tokio::test]
async fn a_zip_without_words_is_refused() {
    let t = Trial::new(&[]).await;
    assert_eq!(t.code("add_file", found(&[], &["a.png"])).await, "zip_no_text");
    assert_eq!(t.code("add_file", json!({ "name": "a.zip", "mime": "application/zip", "size": 1, "text": "not opened" })).await, "bad_file");
}

#[tokio::test]
async fn a_zip_too_long_for_the_model_gives_the_parts_closest_to_each_question() {
    let t = Trial::new(&["ollama"]).await;
    let keeper = format!("{}The lighthouse keeper is Maren.\n{}", filler(300), filler(300));
    let boats = format!("{}The ferry is called Solveig.\n{}", filler(300), filler(300));
    let zip = t.call("add_file", found(&[("people.md", &keeper), ("boats.md", &boats)], &[])).await;
    let (chat, m) = ask(&t, None, SMALL, "Who keeps the lighthouse? Write this: Maren", &[&zip]).await;
    assert_eq!(m["filesLeft"], json!({ "partial": 0, "attached": 1, "pictures": 0 }));
    let question = sent(&t).pop().unwrap();
    assert!(question.contains("keeper is Maren") && question.contains("In sea.zip there are: people.md, boats.md.") && question.ends_with("Who keeps the lighthouse? Write this: Maren"), "{question}");

    // the next question finds something else in it, and the chat is not forgotten
    let (_, m) = ask(&t, Some(&chat), SMALL, "What is the ferry called?", &[]).await;
    assert_eq!((&m["filesLeft"]["attached"], &m["leftOut"]), (&json!(1), &json!(0)));
    let all = sent(&t);
    assert_eq!(all[1], "[sea.zip was added here. It comes with the last question.]\n\nWho keeps the lighthouse? Write this: Maren");
    assert!(all[3].contains("ferry is called Solveig") && all[3].ends_with("What is the ferry called?"));
}

#[tokio::test]
async fn a_short_file_stays_complete_beside_a_long_zip() {
    let t = Trial::new(&["ollama"]).await;
    let zip = t.call("add_file", found(&[("long.md", &filler(600))], &[])).await;
    let note = t.call("add_file", json!({ "name": "note.txt", "mime": "text/plain", "size": 5, "text": "Bring rope." })).await;
    let (_, m) = ask(&t, None, SMALL, "tide?", &[&note, &zip]).await;
    assert_eq!(m["filesLeft"]["attached"], 1);
    assert!(sent(&t).pop().unwrap().contains("<file name=\"note.txt\">\nBring rope.\n</file>"));
}

#[tokio::test]
async fn a_file_is_not_forgotten_when_the_chat_gets_long() {
    let t = Trial::new(&["ollama"]).await;
    let note = t.call("add_file", json!({ "name": "note.txt", "mime": "text/plain", "size": 5, "text": "The code word is Rigel." })).await;
    let (chat, _) = ask(&t, None, SMALL, "keep this", &[&note]).await;
    for _ in 0..4 {
        ask(&t, Some(&chat), SMALL, &format!("tell me {}", filler(40)), &[]).await;
    }
    let (_, m) = ask(&t, Some(&chat), SMALL, "and the code word?", &[]).await;
    assert!(m["leftOut"].as_i64().unwrap() > 0);
    assert_eq!(m["filesLeft"], Value::Null);
    assert!(sent(&t).pop().unwrap().contains("The code word is Rigel."));
}

#[tokio::test]
async fn a_zip_in_a_project_is_used_and_exported() {
    let t = Trial::new(&["ollama"]).await;
    let p = t.call("save_project", json!({ "name": "Sea" })).await["id"].clone();
    let keeper = format!("{}The lighthouse keeper is Maren.\n{}", filler(400), filler(400));
    let zip = t.call("add_file", found(&[("people.md", &keeper), ("boats.md", "Boats leave at nine.")], &["map.png"])).await;
    let now = t.call("add_project_file", json!({ "id": p, "file": zip["id"] })).await;
    assert_eq!(now["files"][0]["inside"], json!([2, 3]));

    let own = t.call("add_file", found(&[("own.md", &format!("{}My own boat is Vega.\n", filler(400)))], &[])).await;
    let v = t.call("ask", json!({ "projectId": p, "text": "Who keeps the lighthouse, and which boat is mine?", "files": [own["id"]], "model": SMALL, "effort": "off" })).await;
    let m = t.done(v["chat"]["id"].as_str().unwrap()).await;
    assert_eq!((&m["state"], &m["filesLeft"]), (&json!("done"), &json!({ "partial": 1, "attached": 1, "pictures": 0 })));
    let all = sent(&t);
    assert!(all[0].contains("In sea.zip there are: people.md, boats.md. Prometheus can't read these files in it: map.png."), "{}", all[0]);
    assert!(all[1].contains("keeper is Maren") && all[1].contains("boat is Vega"), "{}", all[1]);

    let to = t.folder.path().join("all.zip");
    t.app.export(&to).await.unwrap();
    let mut out = String::new();
    zip::ZipArchive::new(std::fs::File::open(&to).unwrap()).unwrap().by_name("Projects/Sea/Files/sea.zip.txt").unwrap().read_to_string(&mut out).unwrap();
    assert!(out.starts_with("===== people.md =====\n\nThe tide") && out.contains("Boats leave at nine."));
}

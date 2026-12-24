//! What is saved about the things models made.

mod common;
use common::*;
use serde_json::{json, Value};
use std::fs;

const PAGE: &str = "Write this: Here:\n```html Clock\n<p>now</p>\n```";

async fn made(t: &Trial, chat: Option<&str>) -> (String, String) {
    let chat = t.ask(chat, GEMMA, PAGE).await;
    let answer = t.done(&chat).await;
    (chat, format!("{}/6", answer["id"].as_str().unwrap()))
}

#[tokio::test]
async fn what_the_person_does_in_a_creation_is_kept() {
    let t = Trial::new(&["ollama"]).await;
    let (chat, id) = made(&t, None).await;
    let kept = || t.call("creation_kept", json!({ "id": id }));
    let keep = |changes: Value| t.try_call("creation_keep", json!({ "id": id, "changes": changes }));
    assert_eq!(kept().await, json!({}));
    keep(json!({ "days": "1", "name": "Ada" })).await.unwrap();
    keep(json!({ "days": "2", "name": null })).await.unwrap();
    assert_eq!(kept().await, json!({ "days": "2" }));
    // too much changes nothing
    assert_eq!(keep(json!({ "days": "3", "all": "x".repeat(2_500_000) })).await.unwrap_err().code, "creation_full");
    assert_eq!(kept().await, json!({ "days": "2" }));
    assert_eq!(t.code("creation_keep", json!({ "id": "nobody/0", "changes": { "a": "b" } })).await, "not_found");

    let to = t.folder.path().join("all.zip");
    t.app.export(&to).await.unwrap();
    let mut zip = zip::ZipArchive::new(fs::File::open(&to).unwrap()).unwrap();
    let all: Value = serde_json::from_reader(zip.by_name("everything.json").unwrap()).unwrap();
    assert_eq!(all["creations"], json!([{ "id": id, "pinned": false, "hidden": false, "kept": { "days": "2" } }]));

    t.call("creation_forget", json!({ "id": id })).await;
    assert_eq!(kept().await, json!({}));
    keep(json!({ "days": "1" })).await.unwrap();
    t.call("delete_chat", json!({ "id": chat })).await;
    assert_eq!(kept().await, json!({}), "it goes with its chat");
}

#[tokio::test]
async fn all_chats_are_looked_through_for_creations() {
    let t = Trial::new(&["ollama"]).await;
    let (first, id) = made(&t, None).await;
    let plain = t.ask(None, GEMMA, "only words").await;
    t.done(&plain).await;
    let (second, _) = made(&t, None).await;
    let look = || t.call("creations", json!({ "from": 0 }));
    let found = look().await;
    let chats: Vec<&Value> = found["chats"].as_array().unwrap().iter().map(|c| &c["chatId"]).collect();
    assert_eq!(chats, [&json!(second), &json!(first)]);
    let answer = &found["chats"][1]["answers"][0];
    assert_eq!(format!("{}/6", answer["id"].as_str().unwrap()), id);
    assert!(answer["body"].as_str().unwrap().starts_with("Here:\n```html Clock"));
    assert_eq!((&found["marked"], &found["next"]), (&json!([]), &Value::Null));

    t.call("creation_mark", json!({ "id": id, "pinned": true })).await;
    t.call("creation_mark", json!({ "id": id, "hidden": true })).await;
    assert_eq!(look().await["marked"], json!([{ "id": id, "pinned": true, "hidden": true }]));

    // an answer that was replaced is no longer on screen, so what is in it isn't listed
    let chat = t.chat(&first).await;
    t.call("again", json!({ "messageId": chat["messages"][1]["id"], "model": GEMMA, "effort": "off" })).await;
    t.done(&first).await;
    let found = look().await;
    assert_eq!(found["chats"][0]["answers"].as_array().unwrap().len(), 1);
    assert_ne!(format!("{}/6", found["chats"][0]["answers"][0]["id"].as_str().unwrap()), id);
}

#[tokio::test]
async fn a_change_in_a_branch_brings_what_it_changes() {
    let t = Trial::new(&["ollama"]).await;
    let (chat, id) = made(&t, None).await;
    let branch = t.call("branch", json!({ "id": id.split('/').next().unwrap() })).await["chat"]["id"].as_str().unwrap().to_string();
    let answers = |found: &Value| found["chats"].as_array().unwrap().iter().find(|c| c["chatId"] == json!(branch)).map(|c| c["answers"].as_array().unwrap().iter().map(|a| a["copied"].as_bool().unwrap()).collect::<Vec<_>>());
    assert_eq!(answers(&t.call("creations", json!({ "from": 0 })).await), None, "nothing was written in it");
    made(&t, Some(&branch)).await;
    assert_eq!(answers(&t.call("creations", json!({ "from": 0 })).await), Some(vec![false]));
    t.ask(Some(&branch), GEMMA, "Write this: ```html Clock\n<<<<<<< SEARCH\n<p>now</p>\n=======\n<p>later</p>\n>>>>>>> REPLACE\n```").await;
    t.done(&branch).await;
    assert_eq!(answers(&t.call("creations", json!({ "from": 0 })).await), Some(vec![true, false, false]));
    assert_ne!(chat, branch);
    // the model is told how to write one, but not before there is something to change
    let asked = t.world.state.questions("ollama");
    let told = |n: usize| asked[n]["messages"][0]["content"].as_str().unwrap().contains("<<<<<<< SEARCH\n");
    assert_eq!((told(0), told(asked.len() - 1)), (false, true));
}

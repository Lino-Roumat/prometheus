//! Boundaries between chats, providers and the person's saved work.
mod common;
use common::*;
use common::game::asking;
use serde_json::json;
use std::io::Read;

const ONLINE: &str = "openrouter::google/gemma-4-31b:free";
const READ: &str = r#"Use: look_in_prometheus {"what":"memory"}"#;

#[tokio::test(flavor = "multi_thread")]
async fn paused_and_project_facts_stay_out_of_unrelated_calls() {
    let t = Trial::new(&["strata"]).await;
    t.connect_online().await;
    let project = t.call("save_project", json!({"name":"Sail"})).await;
    t.call("write_fact", json!({"kind":"project","projectId":project["id"],"text":"PrivateSail"})).await;
    t.call("write_fact", json!({"kind":"you","text":"LocalMarker"})).await;
    t.call("set", json!({"key":"memoryCloud","value":true})).await;
    let outside = t.ask(None, ONLINE, READ).await;
    let reply = t.done(&outside).await;
    assert!(!reply.to_string().contains("PrivateSail"));
    assert!(reply["body"].as_str().unwrap().contains("LocalMarker"));
    t.call("set", json!({"key":"memory","value":false})).await;
    for model in [QWEN, ONLINE] {
        let id = t.ask(None, model, READ).await;
        let answer = t.done(&id).await;
        assert_eq!(answer["steps"][0]["state"], "failed");
        assert!(!answer.to_string().contains("LocalMarker"));
    }
    t.call("set", json!({"key":"memoryCloud","value":false})).await;
    t.ask(Some(&outside), ONLINE, "Next question").await;
    t.done(&outside).await;
    let requests = t.world.state.questions("online");
    let last = requests.last().unwrap()["messages"].to_string();
    assert!(last.contains("Next question") && !last.contains("LocalMarker"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_local_memory_result_is_not_replayed_to_a_cloud_model() {
    let t = Trial::new(&["strata"]).await;
    t.connect_online().await;
    t.call("write_fact", json!({"kind":"you","text":"LocalMarker"})).await;
    let id = t.ask(None, QWEN, READ).await;
    assert!(t.done(&id).await["body"].as_str().unwrap().contains("LocalMarker"));
    t.ask(Some(&id), ONLINE, "Next question").await;
    t.done(&id).await;
    let calls = t.world.state.questions("online");
    assert!(!calls.is_empty());
    assert!(calls.iter().all(|q| !q["messages"].to_string().contains("LocalMarker")));
}

#[tokio::test(flavor = "multi_thread")]
async fn undo_keeps_an_edited_first_turn() {
    let t = Trial::new(&["strata"]).await;
    let chat = t.ask(None, QWEN, r#"Use: add_to_prometheus {"what":"conversation","text":"Hello"}"#).await;
    let step = t.done(&chat).await["steps"][0].clone();
    let id = step["shown"]["go"]["chat"].as_str().unwrap();
    t.done(id).await;
    let first = t.chat(id).await["messages"][0]["id"].clone();
    t.call("again", json!({"messageId":first,"text":"My revision","model":QWEN,"effort":"off"})).await;
    t.done(id).await;
    assert_eq!(t.code("undo_step", json!({"id":step["id"]})).await, "undo_late");
    assert_eq!(t.chat(id).await["messages"][0]["body"], "My revision");
}

#[tokio::test]
async fn exports_preserve_neighbours_and_exclude_restart_drafts() {
    let t = Trial::new(&[]).await;
    let part = t.folder.path().join("all.part");
    let zip = part.with_extension("zip");
    std::fs::write(&part, "original").unwrap();
    t.call("set", json!({"key":"back","value":{"words":{"chat":"DraftMarker"}}})).await;
    assert!(!t.call("start", json!({})).await.to_string().contains("DraftMarker"));
    assert!(t.call("recover_drafts", json!({})).await.to_string().contains("DraftMarker"));
    t.app.export(&zip).await.unwrap();
    assert_eq!(std::fs::read_to_string(part).unwrap(), "original");
    let mut z = zip::ZipArchive::new(std::fs::File::open(zip).unwrap()).unwrap();
    let mut data = String::new();
    z.by_name("everything.json").unwrap().read_to_string(&mut data).unwrap();
    assert!(!data.contains("DraftMarker"));
}

#[tokio::test(flavor = "multi_thread")]
async fn enabling_automatic_updates_needs_a_yes() {
    let t = Trial::new(&["strata"]).await;
    t.call("set", json!({"key":"updates","value":false})).await;
    let chat = t.ask(None, QWEN, r#"Use: change_in_prometheus {"what":"setting","name":"automatic_updates","to":"on"}"#).await;
    let m = t.until(&chat, |m, _| asking(m).is_some()).await;
    let step = asking(&m).unwrap();
    assert_eq!(step["shown"]["ask"]["what"], "automatic_updates");
    t.call("reply", json!({"id":step["id"],"yes":false})).await;
    t.done(&chat).await;
    assert_eq!(t.call("start", json!({})).await["settings"]["updates"], false);
}

#[tokio::test(flavor = "multi_thread")]
async fn cloud_starts_after_local_history_and_keeps_its_own_followups() {
    let t = Trial::new(&["strata"]).await;
    t.connect_online().await;
    let f = t.call("add_file", json!({ "name": "local.md", "mime": "text/markdown", "size": 12, "text": "PrivateNotes" })).await;
    let v = t.call("ask", json!({ "text": "Write this: LocalOnly", "files": [f["id"]], "model": QWEN, "effort": "off" })).await;
    let id = v["chat"]["id"].as_str().unwrap();
    t.done(id).await;
    for words in ["CloudFirst", "CloudSecond"] {
        t.ask(Some(id), ONLINE, words).await;
        t.done(id).await;
    }
    let requests = t.world.state.questions("online");
    for q in &requests {
        let messages = q["messages"].to_string();
        assert!(!messages.contains("LocalOnly") && !messages.contains("PrivateNotes") && !messages.contains("local.md"));
    }
    let last = requests.last().unwrap()["messages"].to_string();
    assert!(last.contains("CloudFirst") && last.contains("CloudSecond"));
    assert!(t.chat(id).await["messages"].to_string().contains("LocalOnly"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_local_reply_cannot_reintroduce_a_deleted_fact_online() {
    let t = Trial::new(&["ollama"]).await;
    t.connect_online().await;
    t.call("set", json!({"key":"memoryCloud","value":false})).await;
    t.call("write_fact", json!({"kind":"you","text":"You live in Sampletown867."})).await;
    let id = t.ask(None, GEMMA, "Where do I live today?").await;
    let first = t.done(&id).await;
    assert!(first["body"].as_str().unwrap().contains("Sampletown867"));
    t.call("delete_facts", json!({})).await;
    let branch = t.call("branch", json!({"id":first["id"]})).await;
    for chat in [id.as_str(), branch["chat"]["id"].as_str().unwrap()] {
        t.ask(Some(chat), ONLINE, "Tell me about trees.").await;
        let reply = t.done(chat).await;
        t.call("again", json!({"messageId":reply["id"], "model":ONLINE, "effort":"off"})).await;
        t.done(chat).await;
    }
    let requests = t.world.state.questions("online");
    assert!(requests.len() >= 4);
    for request in &requests {
        let messages = request["messages"].to_string();
        assert!(!messages.contains("Sampletown867") && !messages.contains("Where do I live today?"));
    }
}

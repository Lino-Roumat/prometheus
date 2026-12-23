//! What is saved, found, copied and brought back.

mod common;
use common::*;
use serde_json::json;
use std::fs;
use std::io::Read;
use std::sync::Arc;

async fn wait_for_copy(t: &Trial) {
    for _ in 0..300 {
        if !t.call("copies", json!({})).await.as_array().unwrap().is_empty() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("no copy was made");
}

#[tokio::test]
async fn chats_can_be_found_named_pinned_and_deleted() {
    let t = Trial::new(&["ollama"]).await;
    let a = t.ask(None, GEMMA, "The café on the corner").await;
    let b = t.ask(None, GEMMA, "nothing alike: mountains").await;
    t.done(&a).await;
    t.done(&b).await;
    let find = |text: &'static str| t.call("search", json!({ "text": text }));
    assert_eq!(find("cafe cor").await[0]["chatId"], *a);
    assert_eq!(find("\"* OR").await, json!([]));
    t.call("change_chat", json!({ "id": a, "title": "Coffee", "pinned": true })).await;
    let found = find("coffee").await;
    assert_eq!((&found[0]["title"], &found[0]["excerpt"]), (&json!("Coffee"), &json!("")));
    t.call("delete_chat", json!({ "id": a })).await;
    assert_eq!(find("cafe").await, json!([]));
    assert_eq!(t.call("chats", json!({})).await.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_crash_keeps_the_words_already_written() {
    let t = Trial::new(&["ollama"]).await;
    let id = t.ask(None, GEMMA, "write slowly").await;
    t.until(&id, |m, _| m["body"].as_str().unwrap().contains("word20")).await;
    // a second start on the same folder is what the app sees after a crash
    let again = open(t.folder.path(), &t.world, &Arc::default());
    let m = again.call("chat", json!({ "id": id })).await.unwrap()["messages"][1].clone();
    assert_eq!(m["state"], "interrupted");
    assert!(m["body"].as_str().unwrap().starts_with("word1 word2 "));
}

#[tokio::test]
async fn damaged_data_comes_back_from_the_daily_copy() {
    let mut t = Trial::new(&["ollama"]).await;
    wait_for_copy(&t).await;
    let copies = t.folder.path().join("copies");
    let old = fs::read_dir(&copies).unwrap().next().unwrap().unwrap().path();
    // make today's copy again with a chat in it
    let id = t.ask(None, GEMMA, "keep me").await;
    t.done(&id).await;
    fs::remove_file(old).unwrap();
    t.app = open(t.folder.path(), &t.world, &t.events);
    wait_for_copy(&t).await;

    let folder = tempfile::tempdir().unwrap();
    fs::create_dir(folder.path().join("copies")).unwrap();
    for f in fs::read_dir(&copies).unwrap() {
        let f = f.unwrap();
        fs::copy(f.path(), folder.path().join("copies").join(f.file_name())).unwrap();
    }
    fs::write(folder.path().join("prometheus.db"), b"this is not a database at all, it was damaged somehow").unwrap();
    let app = open(folder.path(), &t.world, &Arc::default());
    let start = app.call("start", json!({})).await.unwrap();
    assert_eq!(start["notice"]["code"], "restored");
    assert_eq!(start["chats"][0]["id"], *id);
    let kept = fs::read_dir(folder.path()).unwrap().flatten().any(|f| f.file_name().to_string_lossy().contains("damaged"));
    assert!(kept, "the damaged file is put aside, not deleted");
}

#[tokio::test]
async fn everything_can_be_exported() {
    let t = Trial::new(&["ollama"]).await;
    let f = t.call("add_file", json!({ "name": "n.md", "mime": "text/markdown", "size": 2, "text": "hi" })).await;
    let v = t.call("ask", json!({ "text": "Tides: why?", "files": [f["id"]], "model": GEMMA, "effort": "off" })).await;
    t.done(v["chat"]["id"].as_str().unwrap()).await;
    t.call("change_chat", json!({ "id": v["chat"]["id"], "title": "Tides: why?" })).await;
    t.call("write_fact", json!({ "kind": "you", "text": "You live by the sea." })).await;
    let to = t.folder.path().join("all.zip");
    assert_eq!(t.app.export(&to).await.unwrap(), 1);
    let mut zip = zip::ZipArchive::new(fs::File::open(&to).unwrap()).unwrap();
    let mut names: Vec<String> = zip.file_names().map(String::from).collect();
    names.sort();
    assert_eq!(names, ["Chats/Tides why.md", "Files/n.md", "Memory.md", "everything.json"]);
    let mut page = String::new();
    zip.by_name("Chats/Tides why.md").unwrap().read_to_string(&mut page).unwrap();
    assert!(page.contains("# Tides: why?") && page.contains("## gemma3") && page.contains("You said:"));
    let mut memory = String::new();
    zip.by_name("Memory.md").unwrap().read_to_string(&mut memory).unwrap();
    assert_eq!(memory, "# What Prometheus remembers\n\n## About you\n\n- You live by the sea.\n");
}

#[tokio::test]
async fn settings_are_remembered_but_private_ones_stay_inside() {
    let t = Trial::new(&["ollama"]).await;
    t.call("set", json!({ "key": "theme", "value": "dark" })).await;
    let s = t.call("start", json!({})).await;
    assert_eq!(s["settings"], json!({ "theme": "dark" }));
    assert_eq!(t.code("set", json!({ "key": "seen:ollama", "value": [] })).await, "bad_request");
}

#[tokio::test]
async fn updating_requires_idle_chats_and_a_fresh_recoverable_copy() {
    let t = Trial::new(&["ollama"]).await;
    wait_for_copy(&t).await;
    let id = t.ask(None, GEMMA, "write slowly").await;
    assert_eq!(t.app.backup_for_update().await.unwrap_err().code, "update_busy");
    t.call("stop", json!({"id":id})).await;
    t.done(&id).await;
    t.app.backup_for_update().await.unwrap();
    let folder = tempfile::tempdir().unwrap();
    let copies = folder.path().join("copies");
    fs::create_dir(&copies).unwrap();
    for entry in fs::read_dir(t.app.copies_dir()).unwrap().flatten() {
        if entry.path().extension().is_some_and(|ext| ext == "db") {
            fs::copy(entry.path(), copies.join(entry.file_name())).unwrap();
        }
    }
    assert_eq!(fs::read_dir(&copies).unwrap().count(), 2);
    let restored = open(folder.path(), &t.world, &Arc::default());
    let start = restored.call("start", json!({})).await.unwrap();
    assert_eq!(start["notice"]["code"], "restored");
    assert_eq!(start["chats"][0]["id"], id);
    fs::rename(t.app.copies_dir(), t.folder.path().join("saved")).unwrap();
    fs::write(t.app.copies_dir(), "not a directory").unwrap();
    assert_eq!(t.app.backup_for_update().await.unwrap_err().code, "update_backup");
}

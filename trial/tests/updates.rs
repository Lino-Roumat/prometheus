//! A new version of Prometheus: getting it, and closing for it.

mod common;
use common::*;
use prometheus_core::problem::Problem;
use prometheus_core::update::Stage;
use serde_json::{json, Value};
use std::fs;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How things are with new versions, once nothing is under way.
async fn update_of(t: &Trial) -> Value {
    loop {
        let now = t.call("start", json!({})).await["update"].clone();
        if !["looking", "fetching"].contains(&now["state"].as_str().unwrap()) {
            return now;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn a_new_version_goes_in_only_when_nothing_is_written_and_after_a_copy() {
    let t = Trial::new(&["ollama", "update"]).await;
    while t.call("copies", json!({})).await == json!([]) {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let install = async || t.app.install_update(async { Ok(()) }).await.unwrap_err().code;
    assert_eq!(install().await, "update_none");
    t.app.updates().look(true).await;
    assert_eq!(update_of(&t).await, json!({ "state": "ready", "version": "99.0.0", "went": null }));

    let id = t.ask(None, GEMMA, "write slowly").await;
    assert_eq!(install().await, "update_busy");
    t.call("stop", json!({"id":id})).await;
    t.done(&id).await;
    let copies = || fs::read_dir(t.app.copies_dir()).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "db")).count();
    assert_eq!(copies(), 1);

    // every screen hears that the app closes, and has the time to note what is open
    t.events.lock().unwrap().clear();
    let acknowledge = async || {
        let request = loop {
            if let Stage::Leaving { request, .. } = t.app.updates().now().stage { break request; }
            tokio::time::sleep(Duration::from_millis(5)).await;
        };
        assert_eq!(install().await, "update_busy", "only once");
        t.call("set", json!({ "key": "back", "value": { "request": request, "chat": id, "words": {} } })).await;
        Instant::now()
    };
    let calm_at = std::cell::Cell::new(None);
    let calm = async {
        calm_at.set(Some(Instant::now()));
        assert_eq!(copies(), 1, "nothing is copied while something may still be saved");
        Ok(())
    };
    let (went, noted_at) = tokio::join!(t.app.install_update(calm), acknowledge());
    assert!(calm_at.get().unwrap().saturating_duration_since(noted_at) < Duration::from_secs(1), "it goes on as soon as it is noted");
    // the installer is only words, so it can't start, and everything is as before
    assert_eq!(went.unwrap_err().code, "update_launch");
    assert_eq!(update_of(&t).await["state"], "ready");
    assert_eq!(copies(), 2);
    // The last record is stale, so it must never allow another installer launch.
    assert_eq!(install().await, "update_drafts");
    let (busy, _) = tokio::join!(t.app.install_update(async { Err::<(), _>(Problem::new("update_busy")) }), acknowledge());
    assert_eq!(busy.unwrap_err().code, "update_busy");
    assert_eq!((copies(), update_of(&t).await["state"].clone()), (2, json!("ready")));

    let folder = tempfile::tempdir().unwrap();
    fs::create_dir(folder.path().join("copies")).unwrap();
    for entry in fs::read_dir(t.app.copies_dir()).unwrap().flatten() {
        if entry.path().extension().is_some_and(|ext| ext == "db") {
            fs::copy(entry.path(), folder.path().join("copies").join(entry.file_name())).unwrap();
        }
    }
    let restored = open(folder.path(), &t.world, &Arc::default());
    let start = restored.call("start", json!({})).await.unwrap();
    assert_eq!(start["notice"]["code"], "restored");
    assert_eq!(start["chats"][0]["id"], id);
    fs::rename(t.app.copies_dir(), t.folder.path().join("saved")).unwrap();
    fs::write(t.app.copies_dir(), "not a directory").unwrap();
    assert_eq!(tokio::join!(install(), acknowledge()).0, "update_backup");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_model_gets_it_when_asked_and_leaves_the_restart_to_the_person() {
    let get = async |apps: &[&str], inputs: Value| {
        let t = Trial::new(apps).await;
        let chat = t.ask(None, QWEN, &format!("Use: change_in_prometheus {inputs}")).await;
        let step = t.done(&chat).await["steps"][0].clone();
        let asked = t.world.state.questions("strata");
        (step, asked.last().unwrap()["messages"].to_string(), update_of(&t).await)
    };
    let update = json!({ "what": "update", "to": "newest" });
    let (step, said, now) = get(&["strata", "update"], update.clone()).await;
    assert_eq!((&step["state"], &step["shown"]["names"], &step["shown"]["back"]), (&json!("done"), &json!(["99.0.0"]), &Value::Null));
    assert!(said.contains("Version 99.0.0 is on this PC now, but it is not installed yet"));
    assert_eq!(now["state"], "ready");

    // and what a small model makes of it
    for inputs in [update, json!({ "what": "setting", "name": "version", "to": "latest" })] {
        let (step, said, now) = get(&["strata"], inputs).await;
        assert_eq!((&step["state"], &step["shown"]["what"], &step["shown"]["same"]), (&json!("done"), &json!("update"), &json!(true)));
        assert!(said.contains("is the newest version of Prometheus"));
        assert_eq!(now["state"], "current");
    }
    let (step, ..) = get(&["strata"], json!({ "what": "setting", "name": "updates", "to": "off" })).await;
    assert_eq!((&step["shown"]["names"], &step["shown"]["to"]), (&json!(["automatic_updates"]), &json!("off")));
}

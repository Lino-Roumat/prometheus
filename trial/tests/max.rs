//! Max: the model goes over a question again and again before it answers.

mod common;
use common::*;
use serde_json::{json, Value};
use std::fs;

async fn ask(t: &Trial, model: &str, text: &str) -> String {
    let v = t.call("ask", json!({ "text": text, "model": model, "effort": "max" })).await;
    v["chat"]["id"].as_str().unwrap().into()
}

/// What each pass of an answer was for.
fn passes(m: &Value) -> Vec<&str> {
    m["steps"].as_array().unwrap().iter().filter(|s| s["tool"] == "max").map(|s| s["shown"]["what"].as_str().unwrap()).collect()
}

fn count(m: &Value, what: &str) -> usize {
    passes(m).iter().filter(|p| **p == what).count()
}

#[tokio::test]
async fn it_tries_again_and_takes_the_best() {
    let t = Trial::new(&["strata"]).await;
    let id = ask(&t, QWEN, "Tries: one | two | three | the right one | five").await;
    let m = t.done(&id).await;
    assert_eq!((m["state"].as_str(), m["body"].as_str(), &m["problem"]), (Some("done"), Some("the right one"), &Value::Null), "{m}");
    assert_eq!((count(&m, "try"), count(&m, "compare"), count(&m, "improve"), count(&m, "check")), (8, 3, 1, 3));
    assert!(m["thinking"].as_str().unwrap().contains("I compared them."), "what it wrote on the way stands among its thoughts");
    assert!(m["steps"].as_array().unwrap().iter().all(|s| s["state"] == "done" && s["totalMs"].is_number()));

    let asked = t.world.state.questions("strata");
    assert!(asked.iter().filter(|b| b["reasoning_effort"].is_string()).all(|b| b["reasoning_effort"] == "high" || b["max_tokens"] == 400), "as hard as it can");
    // nobody hears about these steps later, neither this model nor another one
    t.call("ask", json!({ "chatId": id, "text": "And then?", "model": QWEN, "effort": "off" })).await;
    t.done(&id).await;
    let last = t.world.state.questions("strata").pop().unwrap()["messages"].to_string();
    assert!(last.contains("the right one") && !last.contains("tool_calls") && !last.contains("these tools were used"), "{last}");
}

#[tokio::test]
async fn it_repairs_what_it_finds_until_nothing_is_wrong() {
    let t = Trial::new(&["strata"]).await;
    let m = t.done(&ask(&t, QWEN, "Tries: with a flaw").await).await;
    assert_eq!(m["body"], "with a right");
    // all tries were the same, so nothing was compared before the repair, which had to win twice
    assert_eq!(passes(&m)[8..], ["check", "improve", "compare", "compare", "check", "check", "check"]);
}

#[tokio::test]
async fn a_repair_that_makes_it_worse_is_not_taken() {
    let t = Trial::new(&["strata"]).await;
    let m = t.done(&ask(&t, QWEN, "Badly. Tries: right but a flaw").await).await;
    assert_eq!(m["body"], "right but a flaw");
    assert!(passes(&m).len() <= 40, "it ends some time");
}

#[tokio::test]
async fn small_talk_gets_a_plain_answer() {
    let t = Trial::new(&["strata"]).await;
    let m = t.done(&ask(&t, QWEN, "hello").await).await;
    assert_eq!((m["body"].as_str(), m["steps"].as_array().unwrap().len()), (Some("You said: hello"), 0));
}

#[tokio::test]
async fn stopping_gives_the_best_so_far() {
    let t = Trial::new(&["strata"]).await;
    let id = ask(&t, QWEN, "slowly Tries: one | two").await;
    t.until(&id, |m, _| count(m, "try") > 1).await;
    t.call("stop", json!({ "id": id })).await;
    let m = t.done(&id).await;
    assert_eq!((m["state"].as_str(), m["body"].as_str()), (Some("stopped"), Some("one")));
    assert_eq!(m["steps"].as_array().unwrap().last().unwrap()["state"], "stopped");
}

#[tokio::test]
async fn it_may_look_things_up_first_and_the_other_tries_know_them() {
    let t = Trial::with(&["strata"], vec![std::sync::Arc::new(prometheus_trial::sim::LookUp::default())]).await;
    let m = t.done(&ask(&t, QWEN, r#"Use: look_up {"word":"tides"}"#).await).await;
    assert_eq!((m["state"].as_str(), count(&m, "try")), (Some("done"), 8), "{m}");
    let asked = t.world.state.questions("strata");
    let again: Vec<&Value> = asked.iter().filter(|b| b.to_string().contains("How to go at it this time")).collect();
    assert!(again.len() >= 7);
    assert!(again.iter().all(|b| b.to_string().contains("This was looked up for it") && b["tools"].as_array().unwrap().len() == 1), "{}", again[0]);
}

#[tokio::test]
async fn a_model_online_answers_once() {
    let t = Trial::new(&["strata"]).await;
    t.connect_online().await;
    let model = t.call("sources", json!({})).await.as_array().unwrap().iter().flat_map(|s| s["models"].as_array().unwrap().clone()).find(|m| m["place"] == "cloud").unwrap();
    let m = t.done(&ask(&t, model["key"].as_str().unwrap(), "How do tides work?").await).await;
    assert_eq!((m["state"].as_str(), m["steps"].as_array().unwrap().len()), (Some("done"), 0));
}

#[tokio::test]
async fn work_in_a_folder_is_looked_over_and_repaired() {
    let t = Trial::new(&["strata"]).await;
    let folder = tempfile::tempdir().unwrap();
    let project = t.call("save_project", json!({ "name": "Boat" })).await["id"].as_str().unwrap().to_string();
    t.app.set_folder(&project, folder.path()).unwrap();
    let words = format!(
        "Use: write_file {} Review: Use: read_file {} then edit_file {} Review: Use: read_file {}",
        json!({ "path": "a.txt", "text": "one flaw" }), json!({ "path": "a.txt" }), json!({ "path": "a.txt", "old_text": "flaw", "new_text": "sail" }), json!({ "path": "a.txt" })
    );
    let v = t.call("ask", json!({ "projectId": project, "text": words, "model": QWEN, "effort": "max" })).await;
    let m = t.done(v["chat"]["id"].as_str().unwrap()).await;
    assert_eq!(fs::read_to_string(folder.path().join("a.txt")).unwrap().trim(), "one sail", "{m}");
    // the first look changed something, and after it two in a row found nothing
    assert_eq!(passes(&m), ["try", "review", "review", "review"], "{m}");
    assert_eq!(m["body"], "Everything is made, and this is how to try it.");
    assert_eq!(m["state"], "done");
}

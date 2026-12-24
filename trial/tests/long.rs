//! Tasks that are longer than the model's memory. The pretend Strata holds 8192 tokens and refuses more.

mod common;
use common::*;
use serde_json::{json, Value};
use std::fs;
use std::sync::atomic::Ordering::SeqCst;

async fn boat(t: &Trial, folder: &tempfile::TempDir) -> String {
    let project = t.call("save_project", json!({ "name": "Boat" })).await["id"].as_str().unwrap().to_string();
    let at = folder.path().join("boat");
    fs::create_dir(&at).unwrap();
    t.app.set_folder(&project, &at).unwrap();
    project
}

async fn all(t: &Trial, project: &str, chat: Option<&str>, words: &str) -> (String, Value) {
    let v = t.call("ask", json!({ "chatId": chat, "projectId": project, "text": words, "model": QWEN, "effort": "off" })).await;
    let id = v["chat"]["id"].as_str().unwrap().to_string();
    let m = t.done(&id).await;
    (id, m)
}

fn uses(steps: &[(&str, Value)]) -> String {
    let all: Vec<String> = steps.iter().map(|(name, inputs)| format!("{name} {inputs}")).collect();
    format!("Use: {}", all.join(" then "))
}

#[tokio::test]
async fn a_task_much_longer_than_the_memory_comes_to_its_end() {
    let (t, folder) = (Trial::new(&["strata"]).await, tempfile::tempdir().unwrap());
    let project = boat(&t, &folder).await;
    let mut steps = vec![];
    for n in 0..25 {
        fs::write(folder.path().join(format!("boat/{n}.js")), format!("let a{n} = [{}];\n", "{ x: 1 }, ".repeat(300)).repeat(2)).unwrap();
        steps.push(("read_file", json!({ "path": format!("{n}.js") })));
        steps.push(("edit_file", json!({ "path": format!("{n}.js"), "old_text": format!("let a{n} "), "new_text": format!("var a{n} "), "every": true })));
    }
    let (id, m) = all(&t, &project, None, &uses(&steps)).await;
    assert_eq!(m["state"], "done", "{}", m["problem"]);
    let odd: Vec<&Value> = m["steps"].as_array().unwrap().iter().filter(|s| s["state"] != "done").collect();
    assert_eq!((m["steps"].as_array().unwrap().len(), odd), (50, vec![]));
    assert_eq!(m["changes"]["changes"].as_array().unwrap().len(), 25);
    assert!(t.world.state.too_long.load(SeqCst) <= 3, "it learns what fits");
    let last = t.world.state.questions("strata").pop().unwrap();
    let question = last["messages"].as_array().unwrap().iter().find(|m| m["role"] == "user").unwrap()["content"].as_str().unwrap();
    assert!(question.starts_with("Use: read_file") && question.contains("What you already did") && question.contains("edit_file 9.js: Changed 9.js"), "{question}");

    assert!(!last["tools"].to_string().contains("_prometheus"), "the work in the folder needs the room");

    // the next question still knows what it was about
    let (_, m) = all(&t, &project, Some(&id), "And now?").await;
    assert_eq!(m["state"], "done", "{}", m["problem"]);
    let next = t.world.state.questions("strata").pop().unwrap()["messages"].to_string();
    assert!(next.contains("Use: read_file") && next.contains("Changed 24.js"), "{next}");
}

#[tokio::test]
async fn a_call_that_was_cut_off_is_not_carried_out_and_the_work_goes_on() {
    let (t, folder) = (Trial::new(&["strata"]).await, tempfile::tempdir().unwrap());
    let project = boat(&t, &folder).await;
    let first = json!({ "path": "a.txt", "text": "one" });
    let more = json!({ "path": "a.txt", "text": "two\n", "add": true });
    let (_, m) = all(&t, &project, None, &format!("Use: cut write_file {first} then write_file {first} then write_file {more}")).await;
    assert_eq!(m["state"], "done", "{m}");
    assert_eq!(m["steps"].as_array().unwrap().len(), 2);
    assert_eq!(fs::read_to_string(folder.path().join("boat/a.txt")).unwrap(), "one\ntwo\n");
    let asked = t.world.state.questions("strata");
    let told = asked[1]["messages"].as_array().unwrap().last().unwrap();
    assert!(told["content"].as_str().unwrap().starts_with("Your call of write_file was cut off"), "{told}");
}

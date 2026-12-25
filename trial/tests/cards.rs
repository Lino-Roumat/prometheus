//! Questions the person answers with a click, and quizzes.

mod common;
use common::*;
use prometheus_core::events::Event;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const TRIP: &str = r#"Use: ask_person {"questions":[{"question":"Who comes along?","choices":[{"name":"Just me"},{"name":"Two of us"}]},{"question":"What about?","choices":["Food","Art","Sea"],"several":true},{"question":"How full?","choices":["Calm","Packed"],"suggest":"Calm"}]}"#;
const CHINA: &str = r#"Use: give_quiz {"title":"China","questions":[{"question":"Longest river?","choices":["Yangtze","Mekong","Pearl","Yellow River"],"right":"Yangtze","why":"It is 6,300 km long."},{"question":"Is it big?","choices":["Yes","No"],"right":"Yes","why":"Very."}]}"#;

async fn asking(t: &Trial, chat: &str) -> Value {
    t.until(chat, |m, _| m["steps"].as_array().unwrap().iter().any(|s| s["state"] == "asking")).await["steps"].as_array().unwrap().last().unwrap().clone()
}

async fn click(t: &Trial, step: &Value, at: usize, given: Value) -> Value {
    t.call("answer_card", json!({ "id": step["id"], "at": at, "given": given, "model": QWEN, "effort": "off" })).await
}

/// What the model read last, as "role: text".
fn given(t: &Trial) -> Vec<String> {
    let last = t.world.state.questions("strata").pop().unwrap();
    last["messages"].as_array().unwrap().iter().map(|m| format!("{}: {}", m["role"].as_str().unwrap(), m["content"].as_str().unwrap())).collect()
}

#[tokio::test]
async fn an_answer_waits_for_clicks_and_goes_on_in_a_new_one() {
    let t = Trial::new(&["strata"]).await;
    let id = t.ask(None, QWEN, TRIP).await;
    let step = asking(&t, &id).await;
    assert_eq!(step["shown"]["questions"][2]["suggest"], 0);
    assert_eq!(step["shown"]["answers"], json!([]));
    assert_eq!(t.call("start", json!({})).await["asking"][0]["step"], step["id"]);

    click(&t, &step, 0, json!({ "picked": [0] })).await;
    // a second click that was meant for the first question, and the way back
    click(&t, &step, 0, json!({ "picked": [1] })).await;
    click(&t, &step, 1, Value::Null).await;
    click(&t, &step, 0, json!({ "picked": [1] })).await;
    let many = json!({ "id": step["id"], "at": 1, "given": { "picked": [7] }, "model": QWEN, "effort": "off" });
    assert_eq!(t.code("answer_card", many).await, "bad_request");
    click(&t, &step, 1, json!({ "picked": [2, 0], "words": "old boats" })).await;
    // every screen hears of each click
    let heard = t.events.lock().unwrap().iter().filter(|e| matches!(e, Event::Step { step, .. } if step.shown["answers"].as_array().is_some_and(|a| !a.is_empty()))).count();
    assert!(heard >= 3, "{heard}");
    assert_eq!(asking(&t, &id).await["shown"]["answers"], json!([{ "picked": [1] }, { "picked": [0, 2], "words": "old boats" }]));
    click(&t, &step, 2, json!({})).await;

    let last = t.done(&id).await;
    let c = t.chat(&id).await;
    let all = c["messages"].as_array().unwrap();
    assert_eq!(all.len(), 4, "{c}");
    // the first answer ends with what the person said
    let m = &all[1];
    assert_eq!((&m["state"], &m["problem"], &m["body"], &m["steps"][0]["state"]), (&json!("done"), &Value::Null, &json!("Let me look. "), &json!("done")));
    assert_eq!(m["steps"][0]["shown"]["answers"].as_array().unwrap().len(), 3);
    // and the model goes on in the next one, which knows it
    assert_eq!((&all[2]["writtenBy"], &all[2]["body"]), (&json!("answers"), &json!("")));
    assert_eq!((&last["state"], &last["model"], last["steps"].as_array().unwrap().len()), (&json!("done"), &json!(QWEN), 0));
    assert!(last["body"].as_str().unwrap().starts_with("I found: "), "{last}");
    let read = given(&t);
    let lines = "Who comes along? Two of us\nWhat about? Food, Sea, old boats\nHow full? (they leave this to you)";
    assert!(read[read.len() - 3].starts_with(&format!("tool: The person answered:\n{lines}")), "{read:?}");
    assert_eq!(read.last().unwrap(), &format!("user: My answers:\n{lines}\n\nGo on with what I asked for, with these."));
    // the chat gets its name from the whole of it
    wait_for("a better name", async || t.chat(&id).await["chat"]["title"] == "Softer water waves").await;
    // what comes too late changes nothing
    click(&t, &step, 3, json!({ "picked": [0] })).await;
    assert_eq!(t.chat(&id).await["messages"][1], all[1]);

    // the answer can be written again without asking the same once more
    t.call("again", json!({ "messageId": last["id"], "model": QWEN, "effort": "off" })).await;
    assert_eq!(t.done(&id).await["body"], last["body"]);
    let c = t.chat(&id).await;
    assert_eq!((c["messages"].as_array().unwrap().len(), &c["messages"][1], &c["messages"][3]["versions"].as_array().unwrap().len()), (4, &all[1], &2));

    // in the export the answers stand under the words before them
    let to = t.folder.path().join("all.zip");
    t.app.export(&to).await.unwrap();
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&to).unwrap()).unwrap();
    let name = zip.file_names().find(|n| n.ends_with(".md") && n.starts_with("Chats/")).unwrap().to_string();
    let page = std::io::read_to_string(zip.by_name(&name).unwrap()).unwrap();
    assert!(page.contains("Let me look.\n\nWho comes along? Two of us\n"), "{page}");
}

#[tokio::test]
async fn waiting_for_the_person_is_no_work() {
    let t = Trial::new(&["strata"]).await;
    let since = Instant::now();
    let id = t.ask(None, QWEN, TRIP).await;
    let step = asking(&t, &id).await;
    let wait = Duration::from_millis(1500);
    tokio::time::sleep(wait).await;
    for at in 0..3 {
        click(&t, &step, at, json!({})).await;
    }
    t.done(&id).await;
    let worked = t.chat(&id).await["messages"][1]["totalMs"].as_u64().unwrap();
    assert!(Duration::from_millis(worked) + wait <= since.elapsed(), "{worked}");
}

#[tokio::test]
async fn questions_outlive_a_restart() {
    let mut t = Trial::new(&["strata"]).await;
    let id = t.ask(None, QWEN, TRIP).await;
    let step = asking(&t, &id).await;
    click(&t, &step, 0, json!({ "picked": [1] })).await;
    t.app.close().await;
    t.app = open(t.folder.path(), &t.world, &t.events);
    t.call("sources", json!({})).await;

    let m = t.done(&id).await;
    assert_eq!((&m["state"], &m["steps"][0]["state"]), (&json!("interrupted"), &json!("stopped")));
    assert_eq!(m["steps"][0]["shown"]["answers"], json!([{ "picked": [1] }]));
    assert_eq!(click(&t, &step, 1, json!({ "picked": [1] })).await, Value::Null);
    // without its model nothing is lost
    let gone = json!({ "id": step["id"], "at": 2, "given": { "picked": [0] }, "model": "strata::gone", "effort": "off" });
    t.try_call("answer_card", gone).await.unwrap_err();
    let went = click(&t, &step, 2, json!({ "picked": [0] })).await;
    assert_eq!(went["messages"].as_array().unwrap().len(), 4);
    let m = t.done(&id).await;
    assert_eq!(m["state"], "done", "{m}");
    let c = t.chat(&id).await;
    assert_eq!((&c["messages"][2]["writtenBy"], &c["messages"][2]["body"], &c["messages"][1]["steps"][0]["state"]), (&json!("answers"), &json!(""), &json!("done")));
    let read = given(&t);
    assert!(read.iter().any(|r| r.contains("tool: The person answered:\nWho comes along? Two of us\nWhat about? Art\nHow full? Calm")), "{read:?}");
    assert!(read.last().unwrap().starts_with("user: My answers:\nWho comes along? Two of us\nWhat about? Art"), "{read:?}");
    // they are done with now, so there is no way back any more
    assert_eq!(click(&t, &step, 3, Value::Null).await, Value::Null);
    assert_eq!(t.chat(&id).await["messages"][1], c["messages"][1]);
}

#[tokio::test]
async fn questions_that_were_stopped_can_not_be_answered_any_more() {
    let t = Trial::new(&["strata"]).await;
    let id = t.ask(None, QWEN, TRIP).await;
    let step = asking(&t, &id).await;
    click(&t, &step, 0, json!({ "picked": [1] })).await;
    t.call("stop", json!({ "id": id })).await;
    // whoever stops it wants no more questions
    assert_eq!(t.done(&id).await["state"], "stopped");
    assert_eq!(t.code("answer_card", json!({ "id": step["id"], "at": 1, "given": {}, "model": QWEN, "effort": "off" })).await, "not_asking");
    t.ask(Some(&id), QWEN, "never mind").await;
    t.done(&id).await;
    // what was answered is known all the same
    assert!(given(&t).iter().any(|r| r.contains("So far the person answered:\nWho comes along? Two of us")), "{:?}", given(&t));
    assert_eq!(t.code("answer_card", json!({ "id": step["id"], "at": 1, "given": {}, "model": QWEN, "effort": "off" })).await, "not_asking");
}

#[tokio::test]
async fn a_quiz_stays_and_the_model_hears_how_it_went() {
    let t = Trial::new(&["strata"]).await;
    let id = t.ask(None, QWEN, CHINA).await;
    let m = t.done(&id).await;
    let step = &m["steps"][0];
    let quiz = &step["shown"];
    assert_eq!((&m["state"], &step["state"], &quiz["title"]), (&json!("done"), &json!("done"), &json!("China")));
    let right = quiz["questions"][0]["right"].as_u64().unwrap() as usize;
    assert_eq!(quiz["questions"][0]["choices"][right], "Yangtze");
    // it is the answer, and nobody waits for more words
    assert_eq!((&m["body"], &m["problem"]), (&json!("Let me look. "), &Value::Null));
    assert_eq!(t.world.state.questions("strata").len(), 1);

    let wrong = (right + 1) % 4;
    click(&t, step, 0, json!({ "picked": [wrong] })).await;
    click(&t, step, 0, json!({ "picked": [right] })).await;
    t.ask(Some(&id), QWEN, "how is it going?").await;
    t.done(&id).await;
    let read = given(&t);
    assert_eq!(read[read.len() - 2], "assistant: Here you go.");
    assert!(read.iter().any(|r| r.starts_with("tool: So far the person answered 1 of the 2 questions of the quiz: 0 of 1 right. Not right:\n- Longest river? They chose")), "{read:?}");
    // also when the chat has gone on
    click(&t, step, 1, json!({ "picked": [0] })).await;
    let c = t.chat(&id).await;
    assert_eq!(c["messages"][1]["steps"][0]["shown"]["answers"], json!([wrong, 0]));

    // and it is in the export, with its answers
    let to = t.folder.path().join("all.zip");
    t.app.export(&to).await.unwrap();
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&to).unwrap()).unwrap();
    let name = zip.file_names().find(|n| n.ends_with(".md") && n.starts_with("Chats/")).unwrap().to_string();
    let page = std::io::read_to_string(zip.by_name(&name).unwrap()).unwrap();
    assert!(page.contains("Right: Yangtze. You chose:") && page.contains("It is 6,300 km long."), "{page}");
}

#[tokio::test]
async fn only_the_chat_of_the_person_asks_and_threads_hear_the_answers() {
    let t = Trial::new(&["strata"]).await;
    let p = t.call("save_project", json!({ "name": "Trip" })).await;
    let ask = r#"Use: ask_person {"questions":[{"question":"Where to?","choices":["Lisbon","Porto"]}]} then start_threads {"threads":[{"name":"Food","job":"Find food"}]}"#;
    let v = t.call("ask", json!({ "projectId": p["id"], "main": true, "text": ask, "model": QWEN, "effort": "off" })).await;
    let id = v["chat"]["id"].as_str().unwrap().to_string();
    let step = asking(&t, &id).await;
    click(&t, &step, 0, json!({ "picked": [0] })).await;
    let step = t.until(&id, |m, _| m["steps"].as_array().unwrap().iter().any(|s| s["tool"] == "start_threads" && s["state"] == "asking")).await["steps"][0].clone();
    t.call("reply", json!({ "id": step["id"], "yes": true })).await;
    // until its result is back
    t.until(&id, |m, running| !running && m["steps"].as_array().unwrap().is_empty()).await;
    let asked = t.world.state.questions("strata");
    let names = |b: &Value| b["tools"].as_array().unwrap().iter().map(|t| t["function"]["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let job = asked.iter().find(|b| b["messages"].to_string().contains("Find food") && b["messages"].to_string().contains("This chat is a thread")).unwrap();
    assert!(names(&asked[0]).contains(&"ask_person".into()));
    assert!(!names(job).contains(&"ask_person".into()) && names(job).contains(&"give_quiz".into()));
    assert!(job["messages"].to_string().contains("Where to? Lisbon"), "{job}");
}

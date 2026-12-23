//! Asking, answering, stopping, trying again.

mod common;
use common::*;
use prometheus_core::events::Event;
use serde_json::{json, Value};

#[tokio::test]
async fn an_answer_arrives_in_order_and_is_saved() {
    let t = Trial::new(&["ollama"]).await;
    let id = t.ask(None, GEMMA, "How do tides work?").await;
    let m = t.done(&id).await;
    assert_eq!((m["state"].as_str(), m["body"].as_str()), (Some("done"), Some("You said: How do tides work?")));
    assert_eq!(m["place"], "local");
    let mut seen = String::new();
    for e in t.events.lock().unwrap().iter() {
        if let Event::Words { body_at, body, .. } = e {
            assert_eq!(*body_at, seen.encode_utf16().count());
            seen.push_str(body);
        }
    }
    assert_eq!(seen, "You said: How do tides work?");
}

#[tokio::test]
async fn what_an_answer_took_is_kept() {
    let t = Trial::new(&["ollama", "strata"]).await;
    let id = t.ask(None, GEMMA, "How do tides work?").await;
    let m = t.done(&id).await;
    let usage = &m["usage"];
    // the app's own count of 60 tokens in one and a half seconds, however long everything else took
    assert_eq!((&usage["output"], &usage["speed"], &usage["outputGuessed"], &usage["inputGuessed"]), (&json!(60), &json!(40.0), &json!(false), &json!(true)), "{m}");
    assert_eq!(usage["context"].as_u64().unwrap(), usage["input"].as_u64().unwrap() + 60);
    let again = open(t.folder.path(), &t.world, &Default::default());
    assert_eq!(again.call("chat", json!({ "id": id })).await.unwrap()["messages"][1]["usage"], *usage, "also after a restart");

    // an app that says nothing about it is timed while it writes
    let id = t.ask(None, QWEN, "write slowly").await;
    let usage = t.done(&id).await["usage"].clone();
    assert!(usage["speed"].as_f64().is_some_and(|s| s > 1.0) && usage["output"].as_u64().unwrap() > 60, "{usage}");
}

#[tokio::test]
async fn the_chat_is_named_by_its_question_then_by_a_local_model() {
    let t = Trial::new(&["ollama"]).await;
    let id = t.ask(None, GEMMA, "Why do my waves look flat?").await;
    assert_eq!(t.chat(&id).await["chat"]["title"], "Why do my waves look flat?");
    for _ in 0..200 {
        if t.chat(&id).await["chat"]["title"] == "Softer water waves" {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("no better name");
}

#[tokio::test]
async fn stopping_keeps_what_was_written() {
    let t = Trial::new(&["ollama"]).await;
    let id = t.ask(None, GEMMA, "write slowly").await;
    t.until(&id, |m, _| m["body"].as_str().unwrap().contains("word3")).await;
    assert_eq!(t.code("ask", json!({ "chatId": id, "text": "x", "model": GEMMA, "effort": "off" })).await, "still_answering");
    t.call("stop", json!({ "id": id })).await;
    let m = t.done(&id).await;
    assert_eq!(m["state"], "stopped");
    assert_eq!(m["usage"], Value::Null, "what a broken off answer took is not known");
    assert!(m["body"].as_str().unwrap().starts_with("word1 word2 word3") && !m["body"].as_str().unwrap().contains("word60"));
    // the model app was told too, it is not still writing for nobody
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert_eq!(t.world.state.writing.lock().unwrap().0, 0);
}

#[tokio::test]
async fn trying_again_and_editing_keep_every_version() {
    let t = Trial::new(&["ollama"]).await;
    let id = t.ask(None, GEMMA, "first").await;
    let one = t.done(&id).await;
    t.call("again", json!({ "messageId": one["id"], "model": GEMMA, "effort": "off" })).await;
    let two = t.done(&id).await;
    assert_eq!(two["versions"].as_array().unwrap().len(), 2);

    let question = t.chat(&id).await["messages"][0]["id"].clone();
    t.call("again", json!({ "messageId": question, "text": "edited", "model": GEMMA, "effort": "off" })).await;
    let three = t.done(&id).await;
    assert_eq!(three["body"], "You said: edited");
    let c = t.chat(&id).await;
    assert_eq!(c["messages"][0]["versions"].as_array().unwrap().len(), 2);

    // going back shows the newest conversation under that version
    let back = t.call("show_version", json!({ "id": question })).await;
    assert_eq!(back["messages"][0]["body"], "first");
    assert_eq!(back["messages"][1]["id"], two["id"]);
    let asked = t.world.state.questions("ollama");
    assert_eq!(asked.last().unwrap()["messages"].as_array().unwrap().len(), 2, "instructions and the edited question only");
}

#[tokio::test]
async fn the_conversation_so_far_is_sent() {
    let t = Trial::new(&["ollama"]).await;
    let id = t.ask(None, GEMMA, "one").await;
    t.done(&id).await;
    t.ask(Some(&id), GEMMA, "two").await;
    t.done(&id).await;
    let last = t.world.state.questions("ollama").pop().unwrap();
    let said: Vec<&str> = last["messages"].as_array().unwrap().iter().skip(1).map(|m| m["content"].as_str().unwrap()).collect();
    assert_eq!(said, ["one", "You said: one", "two"]);
}

#[tokio::test]
async fn problems_are_kept_with_the_answer() {
    let t = Trial::new(&["ollama"]).await;
    for (question, code, state) in [("break it", "connection_lost", "failed"), ("too busy", "limit_reached", "failed"), ("nothing", "empty_answer", "failed"), ("toolong", "cut_short", "done")] {
        let id = t.ask(None, GEMMA, question).await;
        let m = t.done(&id).await;
        assert_eq!((m["problem"]["code"].as_str(), m["state"].as_str()), (Some(code), Some(state)), "{question}");
        if question == "break it" {
            assert_eq!(m["body"], "Half of an answer that ");
        }
    }
}

#[tokio::test]
async fn a_long_chat_drops_its_oldest_part_and_says_so() {
    let t = Trial::new(&["ollama"]).await;
    let small = "ollama::qwen3:8b";
    let id = t.ask(None, small, &"first ".repeat(1200)).await;
    t.done(&id).await;
    t.ask(Some(&id), small, "and now?").await;
    let m = t.done(&id).await;
    assert_eq!(m["leftOut"], 2);
    assert_eq!(m["state"], "done");
    let id = t.ask(None, small, &"never fits ".repeat(5000)).await;
    assert_eq!(t.done(&id).await["problem"]["code"], "too_long");
}

#[tokio::test]
async fn thinking_is_kept_apart_and_timed() {
    let t = Trial::new(&["strata"]).await;
    let v = t.call("ask", json!({ "text": "hello", "model": QWEN, "effort": "high" })).await;
    let m = t.done(v["chat"]["id"].as_str().unwrap()).await;
    assert_eq!(m["thinking"], "The person wants a clear answer. I will keep it short.");
    assert_eq!(m["body"], "You said: hello");
    assert!(m["thinkingMs"].as_i64().unwrap() > 0);
    assert_eq!(t.world.state.questions("strata")[0]["reasoning_effort"], "high");
}

#[tokio::test]
async fn files_and_pictures_reach_the_model() {
    let t = Trial::new(&["ollama"]).await;
    let code = t.call("add_file", json!({ "name": "a.rs", "mime": "text/plain", "size": 9, "text": "fn a() {}" })).await;
    let picture = t.call("add_file", json!({ "name": "p.png", "mime": "image/png", "size": 3, "data": "AAAA" })).await;
    let ask = |model: &str, files: Value| json!({ "text": "look", "files": files, "model": model, "effort": "off" });
    let v = t.call("ask", ask(GEMMA, json!([code["id"], picture["id"]]))).await;
    let id = v["chat"]["id"].as_str().unwrap();
    t.done(id).await;
    let sent = t.world.state.questions("ollama")[0]["messages"][1].clone();
    assert_eq!(sent["content"], "<file name=\"a.rs\">\nfn a() {}\n</file>\n\nlook");
    assert_eq!(sent["images"], json!(["AAAA"]));
    assert_eq!(t.call("picture", json!({ "id": picture["id"] })).await, "data:image/png;base64,AAAA");
    assert_eq!(t.call("file_words", json!({ "id": code["id"] })).await, "fn a() {}");

    // a model that cannot see refuses a new picture, and is told about an old one
    let other = t.call("add_file", json!({ "name": "q.png", "mime": "image/png", "size": 3, "data": "AAAA" })).await;
    assert_eq!(t.code("ask", ask("ollama::qwen3:8b", json!([other["id"]]))).await, "no_vision");
    t.ask(Some(id), "ollama::qwen3:8b", "and?").await;
    t.done(id).await;
    let sent = t.world.state.questions("ollama").pop().unwrap();
    assert!(sent["messages"][1]["content"].as_str().unwrap().contains("[A picture was here: p.png]"));
}

#[tokio::test]
async fn two_chats_answer_at_once_or_take_turns() {
    let t = Trial::new(&["ollama", "strata"]).await;
    let a = t.ask(None, GEMMA, "write slowly").await;
    let b = t.ask(None, QWEN, "write slowly").await;
    t.until(&b, |m, _| m["body"].as_str().unwrap().contains("word2")).await;
    assert_eq!(t.world.state.writing.lock().unwrap().0, 2, "different apps write together");

    let c = t.ask(None, GEMMA, "third").await;
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    let waiting = t.chat(&c).await;
    assert_eq!((waiting["running"]["phase"].as_str(), waiting["running"]["behind"].as_str()), (Some("waiting"), Some(a.as_str())));
    t.call("stop", json!({ "id": a })).await;
    assert_eq!(t.done(&c).await["body"], "You said: third");
    t.call("delete_chat", json!({ "id": b })).await;
    assert_eq!(t.code("chat", json!({ "id": b })).await, "not_found");
}

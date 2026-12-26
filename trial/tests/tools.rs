//! Models that use tools while they answer.

mod common;
use common::*;
use prometheus_core::events::Event;
use prometheus_trial::sim::LookUp;
use serde_json::{json, Value};
use std::sync::atomic::Ordering::SeqCst;
use std::sync::Arc;
use std::time::Duration;

const SMALL: &str = "ollama::qwen3:8b";

async fn trial(apps: &[&str]) -> (Trial, Arc<LookUp>) {
    let tool = Arc::new(LookUp::default());
    (Trial::with(apps, vec![tool.clone()]).await, tool)
}

/// What the model was given last, without the instructions, as "role: text".
fn given(t: &Trial, app: &str) -> Vec<String> {
    let last = t.world.state.questions(app).pop().unwrap();
    last["messages"].as_array().unwrap().iter().skip(1).map(|m| format!("{}: {}", m["role"].as_str().unwrap(), m["content"].as_str().unwrap())).collect()
}

fn states(m: &Value) -> Vec<(&str, &str)> {
    m["steps"].as_array().unwrap().iter().map(|s| (s["shown"]["title"].as_str().unwrap_or("?"), s["state"].as_str().unwrap())).collect()
}

#[tokio::test]
async fn a_model_looks_things_up_and_goes_on() {
    for (app, model) in [("strata", QWEN), ("ollama", SMALL)] {
        let (t, tool) = trial(&[app]).await;
        let id = t.ask(None, model, r#"Use: look_up {"word":"tides"} + look_up {"word":"moon"} then look_up {"word":"sun"}"#).await;
        let m = t.done(&id).await;
        assert_eq!(m["state"], "done", "{m}");
        assert_eq!(m["body"], "Let me look. \n\nLet me look. \n\nI found: all about tides all about moon all about sun ");
        assert_eq!(states(&m), [("tides", "done"), ("moon", "done"), ("sun", "done")]);
        assert_eq!(m["steps"][0]["shown"]["detail"], "Found tides");
        assert_eq!((&m["steps"][0]["bodyAt"], &m["steps"][2]["bodyAt"]), (&json!(13), &json!(28)));
        assert_eq!(tool.most.load(SeqCst), 2, "the first two ran at the same time");

        let asked = t.world.state.questions(app);
        assert_eq!(asked.len(), 3);
        assert_eq!(asked[0]["tools"][0]["function"]["name"], "look_up");
        assert!(asked[0]["messages"][0]["content"].as_str().unwrap().contains("Look up words you do not know."));
        let back = &asked[1]["messages"];
        let call = &back[2]["tool_calls"][0];
        assert_eq!(call["function"]["name"], "look_up");
        if app == "strata" {
            assert_eq!((&call["function"]["arguments"], &call["id"]), (&json!(r#"{"word":"tides"}"#), &back[3]["tool_call_id"]));
        } else {
            assert_eq!((&call["function"]["arguments"], &back[3]["tool_name"]), (&json!({ "word": "tides" }), &json!("look_up")));
        }

        // the screen was told of each change, and never of a place in words it did not have yet
        let mut have = 0;
        let mut told = vec![];
        for e in t.events.lock().unwrap().iter() {
            match e {
                Event::Words { body_at, body, .. } => have = body_at + body.encode_utf16().count(),
                Event::Step { step, .. } => {
                    assert!(step.body_at as usize <= have);
                    told.push(json!(step.state));
                }
                _ => {}
            }
        }
        assert_eq!(told[..4], ["waiting", "waiting", "running", "running"]);
    }
}

#[tokio::test]
async fn later_questions_know_what_was_found() {
    let (t, _) = trial(&["strata", "ollama"]).await;
    let id = t.ask(None, QWEN, r#"Use: look_up {"word":"short"}"#).await;
    t.done(&id).await;
    t.ask(Some(&id), QWEN, "and now?").await;
    t.done(&id).await;
    let said = [r#"user: Use: look_up {"word":"short"}"#, "assistant: Let me look.", "tool: short, in short", "assistant: I found: all about short", "user: and now?"];
    assert_eq!(given(&t, "strata"), said);
    // a model that can't use tools is told in words
    t.ask(Some(&id), GEMMA, "and you?").await;
    t.done(&id).await;
    let said = given(&t, "ollama");
    assert!(said.last().unwrap().ends_with("and you?") && t.world.state.questions("ollama")[0].get("tools").is_none());
    assert!(said.iter().any(|s| s.starts_with("user: [For the answer above") && s.contains("short, in short") && s.ends_with("and now?")), "{said:?}");
}

#[tokio::test]
async fn what_goes_wrong_is_told_to_the_model() {
    let (t, tool) = trial(&["strata"]).await;
    let id = t.ask(None, QWEN, r#"Use: look_up {"word":"missing"} then fly {} then look_up {"word"#).await;
    let m = t.done(&id).await;
    assert_eq!((m["state"].as_str(), states(&m)), (Some("done"), vec![("missing", "failed"), ("?", "failed"), ("?", "failed")]));
    let body = m["body"].as_str().unwrap();
    assert!(body.contains("No such word.") && body.contains("no tool called \"fly\"") && body.contains("not a complete JSON object"), "{body}");
    assert_eq!(tool.begun.load(SeqCst), 1);
}

#[tokio::test]
async fn a_model_that_goes_in_circles_is_stopped() {
    let (t, tool) = trial(&["strata"]).await;
    let id = t.ask(None, QWEN, &format!("Use: {}", [r#"look_up {"word":"tides"}"#; 20].join(" then "))).await;
    let m = t.done(&id).await;
    assert_eq!((m["state"].as_str(), m["steps"].as_array().unwrap().len()), (Some("done"), 5));
    assert_eq!(tool.begun.load(SeqCst), 2);
    let last = t.world.state.questions("strata").pop().unwrap();
    assert_eq!((last["tool_choice"].as_str(), last["tools"].is_array()), (Some("none"), true));
}

#[tokio::test]
async fn a_model_that_says_nothing_after_a_tool_is_reminded_once() {
    let (t, _) = trial(&["strata"]).await;
    let id = t.ask(None, QWEN, r#"silent Use: look_up {"word":"tides"}"#).await;
    let m = t.done(&id).await;
    assert_eq!(m["body"], "Let me look. \n\nI found: all about tides ");
}

#[tokio::test]
async fn a_model_that_refuses_tools_answers_without_them() {
    let (t, tool) = trial(&["lmstudio"]).await;
    let id = t.ask(None, "lmstudio::mistral-small", r#"Use: look_up {"word":"tides"}"#).await;
    let m = t.done(&id).await;
    assert_eq!((m["state"].as_str(), m["steps"].as_array().unwrap().len()), (Some("done"), 0));
    assert!(m["body"].as_str().unwrap().starts_with("You said"));
    t.ask(Some(&id), "lmstudio::mistral-small", "again").await;
    t.done(&id).await;
    assert_eq!((t.world.state.questions("refused").len(), tool.begun.load(SeqCst)), (1, 0), "a refusal is remembered");
}

#[tokio::test]
async fn a_long_result_is_cut_to_what_the_model_can_hold() {
    let (t, _) = trial(&["ollama"]).await;
    let id = t.ask(None, SMALL, r#"Use: look_up {"word":"long"}"#).await;
    assert_eq!(t.done(&id).await["state"], "done");
    let asked = t.world.state.questions("ollama").pop().unwrap();
    let found = asked["messages"][3]["content"].as_str().unwrap();
    assert!(found.contains("left out to save space") && found.len() > 3000 && found.len() < 14_000, "{}", found.len());
}

#[tokio::test]
async fn stopping_stops_the_tool_and_keeps_the_step() {
    let (t, tool) = trial(&["strata"]).await;
    let id = t.ask(None, QWEN, r#"Use: look_up {"word":"slow"}"#).await;
    t.until(&id, |m, _| states(m) == [("slow", "running")]).await;
    t.call("stop", json!({ "id": id })).await;
    let m = t.done(&id).await;
    assert_eq!((m["state"].as_str(), states(&m)), (Some("stopped"), vec![("slow", "stopped")]));
    assert_eq!((tool.begun.load(SeqCst), tool.ended.load(SeqCst)), (1, 0));
    t.ask(Some(&id), QWEN, "go on").await;
    t.done(&id).await;
    assert_eq!(given(&t, "strata")[2..4], ["tool: This was stopped before it finished.", "assistant: I stopped here."]);
}

#[tokio::test]
async fn a_slow_tool_lets_others_use_the_model() {
    let (t, _) = trial(&["strata"]).await;
    let slow = t.ask(None, QWEN, r#"Use: look_up {"word":"slow"}"#).await;
    t.until(&slow, |m, _| states(m) == [("slow", "running")]).await;
    let other = t.ask(None, QWEN, "quick one").await;
    tokio::time::sleep(Duration::from_millis(1000)).await;
    assert_eq!(t.chat(&other).await["running"]["phase"], "waiting", "a short tool keeps its place");
    assert_eq!(t.done(&other).await["body"], "You said: quick one");
    assert_eq!(states(&t.chat(&slow).await["messages"][1]), [("slow", "running")]);
    assert_eq!(t.done(&slow).await["state"], "done");
}

#[tokio::test]
async fn one_batch_reads_once_and_keeps_each_call_id() {
    for (app, model) in [("strata", QWEN), ("ollama", SMALL)] {
        let (t, tool) = trial(&[app]).await;
        let batch = [r#"look_up {"word":"tides"}"#; 8].join(" + ");
        let id = t.ask(None, model, &format!("Use: {batch}")).await;
        let m = t.done(&id).await;
        assert_eq!(tool.begun.load(SeqCst), 1);
        assert_eq!(states(&m), [("tides", "done"); 8]);
        assert_eq!(m["steps"][7]["shown"]["reused"], true);
        let all = t.world.state.questions(app);
        let messages = all.last().unwrap()["messages"].as_array().unwrap();
        let results: Vec<_> = messages.iter().filter(|v| v["role"] == "tool").collect();
        assert_eq!(results.len(), 8);
        assert_eq!(results.iter().filter(|r| r["content"] == "all about tides").count(), 1);
        if app == "strata" {
            let calls = messages.iter().find_map(|m| m["tool_calls"].as_array()).unwrap();
            assert_eq!(calls.len(), 8);
            for (call, result) in calls.iter().zip(results) {
                assert_eq!(call["id"], result["tool_call_id"]);
            }
        }
    }
}

#[tokio::test]
async fn large_batches_keep_their_order_without_starting_everything_at_once() {
    let (t, tool) = trial(&["strata"]).await;
    let batch = (0..12).map(|i| format!(r#"look_up {{"word":"item{i}"}}"#)).collect::<Vec<_>>().join(" + ");
    let id = t.ask(None, QWEN, &format!("Use: {batch}")).await;
    let m = t.done(&id).await;
    assert_eq!(tool.begun.load(SeqCst), 12);
    assert_eq!(tool.most.load(SeqCst), 4);
    for (n, (name, state)) in states(&m).iter().enumerate() {
        assert_eq!((*name, *state), (format!("item{n}").as_str(), "done"));
    }
}

#[tokio::test]
async fn a_duplicate_failed_lookup_stays_failed_and_can_be_retried() {
    let (t, tool) = trial(&["strata"]).await;
    let id = t.ask(None, QWEN, r#"Use: look_up {"word":"missing"} + look_up { "word" : "missing" }"#).await;
    assert_eq!(states(&t.done(&id).await), [("missing", "failed"); 2]);
    assert_eq!(tool.begun.load(SeqCst), 1);
    t.ask(Some(&id), QWEN, r#"Use: look_up {"word":"missing"}"#).await;
    t.done(&id).await;
    assert_eq!(tool.begun.load(SeqCst), 2);
}

#[tokio::test]
async fn alternating_read_loops_stop_before_the_round_limit() {
    let (t, tool) = trial(&["strata"]).await;
    let pair = r#"look_up {"word":"sea"} then look_up {"word":"sky"}"#;
    let id = t.ask(None, QWEN, &format!("Use: {}", [pair; 6].join(" then "))).await;
    t.done(&id).await;
    assert_eq!(tool.begun.load(SeqCst), 6);
}

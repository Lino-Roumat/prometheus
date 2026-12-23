use super::{http, lines, text, think::Splitter, tools::Calls, Ended, Piece, Request};
use crate::problem::{Problem, Result};
use serde_json::{json, Value};

pub async fn stream(r: &Request, on: &mut (dyn FnMut(Piece) + Send)) -> Result<Ended> {
    let turns: Vec<Value> = r
        .turns
        .iter()
        .map(|t| {
            let mut m = json!({ "role": t.role, "content": t.text });
            if !t.pictures.is_empty() {
                m["images"] = t.pictures.iter().map(|p| json!(p.base64)).collect();
            }
            if let Some(call) = &t.of {
                m["tool_name"] = json!(call.name);
            }
            if !t.calls.is_empty() {
                m["tool_calls"] = t.calls.iter().map(|c| json!({ "function": { "name": c.name, "arguments": c.tidy_inputs() } })).collect();
                if !t.thinking.is_empty() {
                    m["thinking"] = json!(t.thinking);
                }
            }
            m
        })
        .collect();
    let mut b = json!({ "model": r.model, "messages": turns, "stream": true });
    match r.effort.as_deref() {
        Some("off") => b["think"] = json!(false),
        Some("on") => b["think"] = json!(true),
        Some(level) => b["think"] = json!(level),
        None => {}
    }
    if let Some(n) = r.memory {
        b["options"]["num_ctx"] = json!(n);
    }
    if let Some(n) = r.max_tokens {
        b["options"]["num_predict"] = json!(n);
    }
    if let Some(t) = r.temperature {
        b["options"]["temperature"] = json!(t);
    }
    // it has no way to say "not now", so the tools are left out instead
    if !r.tools.is_empty() && !r.no_more_tools {
        b["tools"] = r.tools.iter().map(|t| json!({ "type": "function", "function": { "name": t.name, "description": t.about, "parameters": t.inputs } })).collect();
    }
    let reply = http::client(&r.url, None)?.post(format!("{}/api/chat", r.url)).json(&b).send().await.map_err(http::unreachable)?;
    if !reply.status().is_success() {
        return Err(http::refused(reply).await);
    }
    let mut split = Splitter::default();
    let mut calls = Calls::default();
    let mut cut = false;
    let mut read = None;
    let (mut written, mut writing_ms) = (None, None);
    let result = lines(reply, |line| {
        let Ok(v) = serde_json::from_str::<Value>(line) else { return Ok(false) };
        if let Some(e) = v.get("error").and_then(Value::as_str) {
            return Err(Problem::new("server_error").detail(e));
        }
        let thought = text(&v, "/message/thinking");
        if !thought.is_empty() {
            on(Piece::Thinking(thought.into()));
        }
        split.push(text(&v, "/message/content"), on);
        calls.add(&v["message"]);
        written = v["eval_count"].as_u64().or(written);
        writing_ms = v["eval_duration"].as_u64().map(|ns| ns / 1_000_000).or(writing_ms);
        read = v.get("prompt_eval_count").and_then(Value::as_u64);
        cut = text(&v, "/done_reason") == "length";
        Ok(v.get("done").and_then(Value::as_bool).unwrap_or(false))
    })
    .await;
    split.end(on);
    result?;
    Ok(Ended { cut_short: cut, during: calls.end(cut, on), read, written, unseen: 0, writing_ms })
}

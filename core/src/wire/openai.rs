use super::{http, lines, text, think::Splitter, tools::Calls, Clock, Dialect, Ended, Piece, Request, Turn};
use crate::problem::{Problem, Result};
use serde_json::{json, Value};
use std::time::Instant;

fn message(t: &Turn, dialect: Dialect) -> Value {
    if let Some(call) = &t.of {
        return json!({ "role": "tool", "tool_call_id": call.id, "content": t.text });
    }
    if !t.calls.is_empty() {
        let calls: Vec<Value> = t.calls.iter().map(|c| json!({ "id": c.id, "type": "function", "function": { "name": c.name, "arguments": c.tidy_inputs().to_string() } })).collect();
        let mut m = json!({ "role": "assistant", "content": t.text, "tool_calls": calls });
        // others refuse a field they don't know
        match dialect {
            Dialect::OpenRouter if !t.sealed.is_empty() => m["reasoning_details"] = json!(t.sealed),
            Dialect::OpenRouter if !t.thinking.is_empty() => m["reasoning"] = json!(t.thinking),
            Dialect::LlamaCpp if !t.thinking.is_empty() => m["reasoning_content"] = json!(t.thinking),
            _ => {}
        }
        return m;
    }
    if t.pictures.is_empty() {
        return json!({ "role": t.role, "content": t.text });
    }
    let mut parts = vec![json!({ "type": "text", "text": t.text })];
    parts.extend(t.pictures.iter().map(|p| json!({ "type": "image_url", "image_url": { "url": format!("data:{};base64,{}", p.mime, p.base64) } })));
    json!({ "role": t.role, "content": parts })
}

fn body(r: &Request) -> Value {
    let mut b = json!({ "model": r.model, "messages": r.turns.iter().map(|t| message(t, r.dialect)).collect::<Vec<_>>(), "stream": true });
    if let Some(n) = r.max_tokens {
        b["max_tokens"] = json!(n);
    }
    if let Some(t) = r.temperature {
        b["temperature"] = json!(t);
    }
    if !r.tools.is_empty() {
        b["tools"] = r.tools.iter().map(|t| json!({ "type": "function", "function": { "name": t.name, "description": t.about, "parameters": t.inputs } })).collect();
        if r.no_more_tools {
            b["tool_choice"] = json!("none");
        }
    }
    let Some(effort) = r.effort.as_deref() else { return b };
    let level = if effort == "off" { "none" } else { effort };
    match r.dialect {
        Dialect::OpenRouter if effort == "on" => b["reasoning"] = json!({ "enabled": true }),
        Dialect::OpenRouter => b["reasoning"] = json!({ "effort": level }),
        Dialect::LlamaCpp => {
            b["chat_template_kwargs"] = json!({ "enable_thinking": effort != "off" });
            if effort != "on" {
                b["reasoning_effort"] = json!(level);
            }
        }
        _ if effort == "on" => {}
        _ => b["reasoning_effort"] = json!(level),
    }
    b
}

/// Sends the question. If the server only objects to the reasoning effort, asks again without it.
async fn send(r: &Request) -> Result<reqwest::Response> {
    let client = http::client(&r.url, None)?;
    let mut b = body(r);
    loop {
        let mut q = client.post(format!("{}/chat/completions", r.url)).json(&b);
        if let Some(k) = &r.key {
            q = q.bearer_auth(k);
        }
        let reply = q.send().await.map_err(http::unreachable)?;
        if reply.status().is_success() {
            return Ok(reply);
        }
        let problem = http::refused(reply).await;
        let about_effort = problem.code == "refused"
            && problem.detail.as_deref().is_some_and(|d| {
                let d = d.to_lowercase();
                d.contains("reasoning") || d.contains("thinking") || d.contains("chat_template_kwargs")
            });
        let fields = b.as_object_mut().expect("body is an object");
        let had = ["reasoning", "reasoning_effort", "chat_template_kwargs"].iter().filter(|k| fields.remove(**k).is_some()).count();
        if !about_effort || had == 0 {
            return Err(problem);
        }
    }
}

fn thinking_in(delta: &Value) -> String {
    for key in ["reasoning_content", "reasoning"] {
        if let Some(t) = delta.get(key).and_then(Value::as_str).filter(|t| !t.is_empty()) {
            return t.to_string();
        }
    }
    let details = delta.get("reasoning_details").and_then(Value::as_array);
    details.into_iter().flatten().filter_map(|d| d.get("text").or_else(|| d.get("summary")).and_then(Value::as_str)).collect()
}

pub async fn stream(r: &Request, on: &mut (dyn FnMut(Piece) + Send)) -> Result<Ended> {
    let reply = send(r).await?;
    let mut split = Splitter::default();
    let mut calls = Calls::default();
    let mut sealed: Vec<Value> = vec![];
    let mut finished: Option<String> = None;
    let mut read = None;
    let (mut written, mut unseen, mut writing_ms) = (None, 0, None);
    let (mut clock, mut thought_aloud) = (Clock::default(), false);
    let result = lines(reply, |line| {
        let Some(data) = line.strip_prefix("data:").map(str::trim) else { return Ok(false) };
        if data == "[DONE]" {
            return Ok(true);
        }
        let Ok(v) = serde_json::from_str::<Value>(data) else { return Ok(false) };
        if v.get("error").is_some_and(|e| !e.is_null()) {
            return Err(Problem::new("server_error").detail(http::message_in(&v).unwrap_or_default()));
        }
        if let Some(delta) = v.pointer("/choices/0/delta") {
            let thought = thinking_in(delta);
            if !thought.is_empty() || !text(delta, "/content").is_empty() || delta["tool_calls"].is_array() {
                clock.heard(Instant::now());
            }
            thought_aloud |= !thought.is_empty();
            if !thought.is_empty() {
                on(Piece::Thinking(thought));
            }
            sealed.extend(delta.get("reasoning_details").and_then(Value::as_array).into_iter().flatten().cloned());
            split.push(text(delta, "/content"), on);
            calls.add(delta);
        }
        // llama.cpp counts what it still remembered apart
        let timed = v.pointer("/timings/prompt_n").and_then(Value::as_u64).map(|n| n + v.pointer("/timings/cache_n").and_then(Value::as_u64).unwrap_or(0));
        writing_ms = v.pointer("/timings/predicted_ms").and_then(Value::as_f64).map(|ms| ms as u64).or(writing_ms);
        unseen = v.pointer("/usage/completion_tokens_details/reasoning_tokens").and_then(Value::as_u64).unwrap_or(unseen);
        written = v.pointer("/usage/completion_tokens").or_else(|| v.pointer("/timings/predicted_n")).and_then(Value::as_u64).or(written);
        read = v.pointer("/usage/prompt_tokens").and_then(Value::as_u64).or(timed).or(read);
        let reason = text(&v, "/choices/0/finish_reason");
        if !reason.is_empty() {
            finished = Some(reason.to_string());
        }
        Ok(false)
    })
    .await;
    split.end(on);
    let cut_short = match (result, finished) {
        (_, Some(f)) if f == "error" => Err(Problem::new("server_error")),
        (_, Some(f)) if f == "content_filter" => Err(Problem::new("filtered")),
        // a reason for ending is as good as the end mark, which some servers never send
        (_, Some(f)) => Ok(f == "length"),
        (Ok(()), None) => Ok(false),
        (Err(p), None) => Err(p),
    }?;
    if !cut_short && !sealed.is_empty() {
        on(Piece::Sealed(sealed));
    }
    let unseen = if thought_aloud { 0 } else { unseen };
    Ok(Ended { cut_short, during: calls.end(cut_short, on), read, written, unseen, writing_ms: writing_ms.or(clock.ms()) })
}

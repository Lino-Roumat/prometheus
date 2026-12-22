use super::{http, lines, text, think::Splitter, CutShort, Piece, Request};
use crate::problem::{Problem, Result};
use serde_json::{json, Value};

pub async fn stream(r: &Request, on: &mut (dyn FnMut(Piece) + Send)) -> Result<CutShort> {
    let turns: Vec<Value> = r
        .turns
        .iter()
        .map(|t| {
            let mut m = json!({ "role": t.role, "content": t.text });
            if !t.pictures.is_empty() {
                m["images"] = t.pictures.iter().map(|p| json!(p.base64)).collect();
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
    let reply = http::client(&r.url, None)?.post(format!("{}/api/chat", r.url)).json(&b).send().await.map_err(http::unreachable)?;
    if !reply.status().is_success() {
        return Err(http::refused(reply).await);
    }
    let mut split = Splitter::default();
    let mut cut = false;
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
        cut = text(&v, "/done_reason") == "length";
        Ok(v.get("done").and_then(Value::as_bool).unwrap_or(false))
    })
    .await;
    split.end(on);
    result.map(|()| CutShort(cut))
}

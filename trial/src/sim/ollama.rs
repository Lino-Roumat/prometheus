use super::script::{self, Line};
use super::Shared;
use axum::extract::State;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};

const APP: &str = "ollama";

pub fn routes(s: Shared) -> Router {
    Router::new()
        .route("/api/version", get(|| async { Json(json!({ "version": "0.31.0" })) }))
        .route("/api/tags", get(|| async { Json(json!({ "models": [{ "name": "gemma3:latest" }, { "name": "qwen3:8b" }, { "name": "nomic-embed-text:latest" }] })) }))
        .route("/api/ps", get(ps))
        .route("/api/show", post(show))
        .route("/api/generate", post(generate))
        .route("/api/chat", post(chat))
        .with_state(s)
}

async fn ps(State(s): State<Shared>) -> Json<Value> {
    let l = s.loaded.lock().unwrap();
    Json(json!({ "models": l.iter().filter(|(a, _)| a == APP).map(|(_, m)| json!({ "name": m })).collect::<Vec<_>>() }))
}

async fn show(Json(b): Json<Value>) -> Json<Value> {
    Json(match b["model"].as_str().unwrap() {
        "gemma3:latest" => json!({ "capabilities": ["completion", "vision"], "model_info": { "gemma3.context_length": 131072 } }),
        "qwen3:8b" => json!({ "capabilities": ["completion", "thinking", "tools"], "model_info": { "qwen3.context_length": 4096 } }),
        _ => json!({ "capabilities": ["embedding"] }),
    })
}

async fn generate(State(s): State<Shared>, Json(b): Json<Value>) -> Json<Value> {
    if b["keep_alive"] == 0 {
        s.unload(APP);
    }
    Json(json!({ "done": true }))
}

async fn chat(State(s): State<Shared>, Json(b): Json<Value>) -> Response {
    s.load(APP, b["model"].as_str().unwrap());
    let thinks = !matches!(b["think"], Value::Null | Value::Bool(false));
    script::reply(&s, APP, b, thinks, |l| {
        let v = match l {
            Line::Think(t) => json!({ "message": { "content": "", "thinking": t }, "done": false }),
            Line::Text(t) => json!({ "message": { "content": t }, "done": false }),
            Line::Call(_, name, inputs) => json!({ "message": { "content": "", "tool_calls": [{ "function": { "name": name, "arguments": serde_json::from_str::<Value>(&inputs).unwrap_or(json!({})) } }] }, "done": false }),
            // it says how much it wrote and how long that took, in billionths of a second
            Line::End(why) => json!({ "message": { "content": "" }, "done": true, "done_reason": if why == "tool_calls" { "stop" } else { why }, "eval_count": 60, "eval_duration": 1_500_000_000 }),
            Line::Lost => unreachable!(),
        };
        format!("{v}\n")
    })
}

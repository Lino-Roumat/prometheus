use super::{script, Shared};
use axum::extract::State;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};

const APP: &str = "lmstudio";

pub fn routes(s: Shared) -> Router {
    Router::new()
        .route("/api/v1/models", get(models))
        .route("/api/v1/models/load", post(load))
        .route("/api/v1/models/unload", post(unload))
        .route("/v1/chat/completions", post(chat))
        .with_state(s)
}

async fn models(State(s): State<Shared>) -> Json<Value> {
    let one = |key: &str, name: &str, reasoning: Value| {
        let on = if s.is_loaded(APP, key) { json!([{ "id": key, "config": { "context_length": 16384, "parallel": 2 } }]) } else { json!([]) };
        json!({ "type": "llm", "key": key, "display_name": name, "max_context_length": 131072, "loaded_instances": on, "capabilities": { "vision": false, "reasoning": reasoning } })
    };
    Json(json!({ "models": [
        one("openai/gpt-oss-20b", "GPT-OSS 20B", json!({ "allowed_options": ["low", "medium", "high"] })),
        one("mistral-small", "Mistral Small", Value::Null),
        { "type": "embedding", "key": "embed" },
    ] }))
}

async fn load(State(s): State<Shared>, Json(b): Json<Value>) -> Json<Value> {
    s.load(APP, b["model"].as_str().unwrap());
    Json(json!({ "instance_id": b["model"] }))
}

async fn unload(State(s): State<Shared>) -> Json<Value> {
    s.unload(APP);
    Json(json!({}))
}

async fn chat(State(s): State<Shared>, Json(b): Json<Value>) -> Response {
    if !s.is_ready(APP, &b) {
        return script::no_model();
    }
    let thinks = script::thinks(&b);
    script::reply(&s, APP, b, thinks, script::openai)
}

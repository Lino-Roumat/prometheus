use super::{script, Shared};
use axum::extract::{Query, State};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};
use std::collections::HashMap;

const APP: &str = "llamacpp";

pub fn routes(s: Shared) -> Router {
    Router::new()
        .route("/v1/models", get(models))
        .route("/props", get(props))
        .route("/models/load", post(load))
        .route("/models/unload", post(unload))
        .route("/v1/chat/completions", post(chat))
        .with_state(s)
}

async fn models(State(s): State<Shared>) -> Json<Value> {
    let ids = ["ggml-org/Qwen3-4B-GGUF:Q4_K_M", "ggml-org/gemma-3-4b-it-GGUF:Q4_K_M"];
    let one = |id: &&str| json!({ "id": id, "owned_by": "llamacpp", "status": { "value": if s.is_loaded(APP, id) { "loaded" } else { "unloaded" } } });
    Json(json!({ "data": ids.iter().map(one).collect::<Vec<_>>() }))
}

async fn props(Query(q): Query<HashMap<String, String>>) -> Json<Value> {
    let thinks = q.get("model").is_some_and(|m| m.contains("Qwen3"));
    Json(json!({
        "total_slots": 4, "modalities": { "vision": !thinks }, "default_generation_settings": { "n_ctx": 4096 },
        "chat_template": if thinks { "{% if enable_thinking %}" } else { "" },
    }))
}

async fn load(State(s): State<Shared>, Json(b): Json<Value>) -> Json<Value> {
    s.load(APP, b["model"].as_str().unwrap());
    Json(json!({ "success": true }))
}

async fn unload(State(s): State<Shared>) -> Json<Value> {
    s.unload(APP);
    Json(json!({ "success": true }))
}

async fn chat(State(s): State<Shared>, Json(b): Json<Value>) -> Response {
    if !s.is_ready(APP, &b) {
        return script::no_model();
    }
    let thinks = b["chat_template_kwargs"]["enable_thinking"] == true;
    script::reply(&s, APP, b, thinks, script::openai)
}

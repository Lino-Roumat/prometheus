use super::{script, Shared};
use axum::extract::{Path, State};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};
use std::sync::atomic::Ordering::SeqCst;
use std::time::Duration;

const APP: &str = "strata";

pub fn routes(s: Shared) -> Router {
    Router::new()
        .route("/api/health", get(|| async { Json(json!({ "ok": true, "uptimeSec": 12 })) }))
        .route("/api/native", get(native))
        .route("/api/native/operations", post(load))
        .route("/api/native/instances/{id}/unload", post(unload))
        .route("/v1/models", get(|| async { Json(json!({ "data": [] })) }))
        .route("/v1/chat/completions", post(chat))
        .with_state(s)
}

async fn native(State(s): State<Shared>) -> Json<Value> {
    let ids = ["qwen4-35b", "gemma4-12b", "broken-7b"];
    let running: Vec<Value> = ids
        .iter()
        .filter(|id| s.is_loaded(APP, id))
        .map(|id| json!({ "id": "i1", "model": id, "status": "ready", "context": 8192, "apiModelId": id, "vision": *id == "gemma4-12b" }))
        .collect();
    let failed = s.is_loaded("failed", "broken-7b");
    Json(json!({
        "installed": { "models": ids.iter().map(|id| json!({ "model": id, "ready": true, "context": 8192 })).collect::<Vec<_>>() },
        "catalog": { "families": [
            { "title": "Qwen 4", "sizes": [{ "id": "qwen4-35b", "model": "35B" }] },
            { "title": "Gemma 4", "sizes": [{ "id": "gemma4-12b", "model": "12B", "images": true }] },
        ] },
        "instances": running,
        "jobs": if failed { json!([{ "id": "j1", "state": "failed", "error": "Not enough memory for this model" }]) } else { json!([]) },
    }))
}

async fn load(State(s): State<Shared>, Json(b): Json<Value>) -> Json<Value> {
    let id = b["args"]["model"].as_str().unwrap().to_string();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        s.load(if id == "broken-7b" { "failed" } else { APP }, &id);
    });
    Json(json!({ "id": "j1", "state": "running" }))
}

async fn unload(State(s): State<Shared>, Path(_): Path<String>) -> Json<Value> {
    s.unload(APP);
    Json(json!({}))
}

async fn chat(State(s): State<Shared>, Json(b): Json<Value>) -> Response {
    if !s.is_ready(APP, &b) {
        return script::no_model();
    }
    if let Some(no) = script::too_long(&b, 8192) {
        s.too_long.fetch_add(1, SeqCst);
        return no;
    }
    let thinks = script::thinks(&b);
    script::reply(&s, APP, b, thinks, script::openai)
}

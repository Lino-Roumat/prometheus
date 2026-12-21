use super::{script, Shared, KEY};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};

const APP: &str = "online";

pub fn routes(s: Shared) -> Router {
    Router::new().route("/v1/key", get(key)).route("/v1/models", get(models)).route("/v1/chat/completions", post(chat)).with_state(s)
}

async fn key(h: HeaderMap) -> Response {
    if script::has_key(&h, KEY) { Json(json!({ "data": {} })).into_response() } else { script::refuse_key() }
}

async fn models() -> Json<Value> {
    let chat = |id: &str, name: &str, price: &str, inputs: Value, reasoning: Value| {
        json!({ "id": id, "name": name, "context_length": 131072, "pricing": { "prompt": price, "completion": price },
            "architecture": { "input_modalities": inputs, "output_modalities": ["text"] }, "reasoning": reasoning })
    };
    Json(json!({ "data": [
        chat("google/gemma-4-31b:free", "Google: Gemma 4 31B (free)", "0", json!(["text", "image"]), json!({ "mandatory": false, "supported_efforts": ["high", "low"] })),
        chat("z-ai/glm-5", "Z.AI: GLM 5", "0.0000006", json!(["text"]), Value::Null),
        chat("old/steady", "Old: Steady", "0", json!(["text"]), json!({ "supported_efforts": null })),
        { "id": "paint/one", "name": "Paint: One", "architecture": { "output_modalities": ["image"] } },
    ] }))
}

async fn chat(State(s): State<Shared>, h: HeaderMap, Json(b): Json<Value>) -> Response {
    if !script::has_key(&h, KEY) {
        return script::refuse_key();
    }
    if b["model"] == "old/steady" && b.get("reasoning").is_some() {
        // some models are listed with an effort they then refuse
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": { "message": "Unsupported parameter: reasoning" } }))).into_response();
    }
    let thinks = script::thinks(&b);
    script::reply(&s, APP, b, thinks, script::openai)
}

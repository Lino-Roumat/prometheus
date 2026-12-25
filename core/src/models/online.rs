//! Online services, connected with the person's own key.

use super::{efforts, known_efforts, Model, Place, Route};
use crate::problem::{Problem, Result};
use crate::store::Service;
use crate::wire::{http, Dialect};
use serde::Serialize;
use serde_json::Value;
use std::time::Duration;

#[derive(Serialize)]
pub struct Preset {
    pub kind: &'static str,
    pub name: &'static str,
    pub url: &'static str,
    /// The page where the person makes a key.
    pub keys: &'static str,
}

pub const PRESETS: &[Preset] = &[
    Preset { kind: "openrouter", name: "OpenRouter", url: "https://openrouter.ai/api/v1", keys: "https://openrouter.ai/settings/keys" },
    Preset { kind: "openai", name: "OpenAI", url: "https://api.openai.com/v1", keys: "https://platform.openai.com/api-keys" },
    Preset { kind: "grok", name: "Grok", url: "https://api.x.ai/v1", keys: "https://console.x.ai" },
];

/// A server added by hand can be on this PC. The known services never are.
pub fn place(s: &Service) -> Place {
    if PRESETS.iter().any(|p| p.kind == s.kind) { Place::Cloud } else { http::place_of(&s.url) }
}

/// Everything the service offers that can hold a conversation.
pub async fn offered(s: &Service, key: Option<&str>) -> Result<Vec<Model>> {
    if s.kind == "openrouter" {
        // its model list is public, so only this tells whether the key works
        http::get(&format!("{}/key", s.url), key, Duration::from_secs(20)).await?;
    }
    let v = http::get(&format!("{}/models", s.url), key, Duration::from_secs(30)).await?;
    let rows = v["data"].as_array().ok_or_else(|| Problem::new("not_a_model_server"))?;
    let mut out: Vec<Model> = rows.iter().filter_map(|m| describe(s, m)).collect();
    out.sort_by_key(|m| m.name.to_lowercase());
    Ok(out)
}

fn describe(s: &Service, m: &Value) -> Option<Model> {
    let id = m["id"].as_str()?;
    let low = id.to_lowercase();
    // services list these beside the chat models, without saying what they are
    const OTHER: &[&str] = &["embed", "whisper", "tts", "dall-e", "moderation", "transcribe", "realtime", "image", "imagine", "sora", "davinci", "babbage", "audio", "rerank", "video"];
    let has = |path: &str, what: &str| m.pointer(path).and_then(Value::as_array).map(|a| a.iter().any(|x| x == what));
    match has("/architecture/output_modalities", "text") {
        Some(false) => return None,
        None if s.kind != "openrouter" && OTHER.iter().any(|w| low.contains(w)) => return None,
        _ => {}
    }
    let zero = |p: &str| m.pointer(p).and_then(Value::as_str).and_then(|x| x.parse::<f64>().ok()) == Some(0.0);
    Some(Model {
        key: format!("{}::{id}", s.id),
        id: id.into(),
        name: m["name"].as_str().map(clean_name).unwrap_or_else(|| id.to_string()),
        source: s.id.clone(),
        source_name: s.name.clone(),
        place: place(s),
        vision: has("/architecture/input_modalities", "image").unwrap_or_else(|| ["gpt-4o", "gpt-4.1", "gpt-5", "gpt-6", "grok-4", "grok-5", "vision"].iter().any(|w| low.contains(w))),
        tools: has("/supported_parameters", "tools").unwrap_or(true),
        efforts: reasoning(s, m, &low),
        top: None,
        memory: ["context_length", "context_window", "max_model_len"].iter().find_map(|k| m[*k].as_u64()),
        loaded: false,
        free: zero("/pricing/prompt") && zero("/pricing/completion"),
    })
}

/// "Google: Gemma 4 (free)" becomes "Gemma 4": who made it and the price are shown elsewhere.
fn clean_name(name: &str) -> String {
    let name = name.split_once(": ").map_or(name, |(_, n)| n);
    name.trim_end_matches("(free)").trim().to_string()
}

fn reasoning(s: &Service, m: &Value, low: &str) -> Vec<String> {
    if s.kind == "openrouter" {
        let Some(r) = m.get("reasoning").filter(|r| r.is_object()) else {
            let can = m["supported_parameters"].as_array().is_some_and(|a| a.iter().any(|x| x == "reasoning"));
            return if can { efforts(&["off", "low", "medium", "high"]) } else { vec![] };
        };
        let mut offered: Vec<&str> = match r.get("supported_efforts") {
            Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).collect(),
            Some(Value::Null) => vec!["low", "medium", "high"],
            _ => vec!["on"],
        };
        if r["mandatory"] == true {
            offered.retain(|e| *e != "none");
        } else {
            offered.push("off");
        }
        return known_efforts(offered);
    }
    let thinks = ["gpt-5", "gpt-6", "o3", "o4", "grok-4", "grok-5"].iter().any(|w| low.starts_with(w));
    if thinks { efforts(&["low", "medium", "high"]) } else { vec![] }
}

pub fn route(s: &Service, model: &Model) -> Route {
    let dialect = if s.kind == "openrouter" { Dialect::OpenRouter } else { Dialect::OpenAi };
    Route { dialect, url: s.url.clone(), model: model.id.clone(), memory: model.memory, ask_memory: None }
}

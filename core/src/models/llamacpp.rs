//! llama.cpp's own server. Started with one model it serves that one; started without any it lists the
//! models it has and switches between them.

use super::{efforts, known_efforts, launch, short_name, top_effort, App, Look, Model, Route, GLANCE, LOADING};
use crate::problem::{Problem, Result};
use crate::wire::{http, Dialect};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

pub struct LlamaCpp {
    pub url: String,
}

impl LlamaCpp {
    async fn props(&self, model: Option<&str>, key: Option<&str>) -> Result<Value> {
        let mut url = reqwest::Url::parse(&format!("{}/props", self.url)).map_err(|_| Problem::new("bad_address"))?;
        if let Some(m) = model {
            // looking must not load a model
            url.query_pairs_mut().append_pair("model", m).append_pair("autoload", "false");
        }
        http::get(url.as_str(), key, GLANCE).await
    }

    async fn list(&self, key: Option<&str>) -> Result<Vec<Value>> {
        let v = http::get(&format!("{}/v1/models", self.url), key, GLANCE).await?;
        // Strata's Terminal uses the same port, and is handled by its own file
        if http::get(&format!("{}/api/health", self.url), None, GLANCE).await.is_ok_and(|h| h["service"] == "strata" || h["uptimeSec"].is_number()) {
            return Err(Problem::new("unreachable"));
        }
        let rows = v["data"].as_array().cloned().unwrap_or_default();
        let ours = |m: &Value| m["owned_by"] == "llamacpp" || m["status"].is_object();
        Ok(rows.into_iter().filter(ours).collect())
    }
}

fn loaded(m: &Value) -> bool {
    m.pointer("/status/value").is_none_or(|s| s == "loaded" || s == "sleeping")
}

#[async_trait]
impl App for LlamaCpp {
    fn id(&self) -> &'static str {
        "llamacpp"
    }
    fn name(&self) -> &'static str {
        "llama.cpp"
    }

    async fn look(&self, key: Option<&str>) -> Look {
        let rows = match self.list(key).await {
            Ok(r) if !r.is_empty() => r,
            Err(p) if p.code == "key_refused" => return Look { running: true, installed: true, problem: Some(p), ..Look::default() },
            // another program on the same port is none of our business
            _ => return Look { installed: launch::on_path("llama-server").is_some(), ..Look::default() },
        };
        let mut look = Look { running: true, installed: true, problem: None, models: vec![], at_once: 1 };
        for m in &rows {
            let Some(id) = m["id"].as_str() else { continue };
            if m.pointer("/status/value").is_some_and(|s| s == "incomplete" || s == "downloading") {
                continue;
            }
            let on = loaded(m);
            let router = m["status"].is_object();
            let props = if on { self.props(router.then_some(id), key).await.unwrap_or(Value::Null) } else { Value::Null };
            let mut out = Model::local(self, id, &short_name(id));
            out.loaded = on;
            out.vision = props.pointer("/modalities/vision") == Some(&Value::Bool(true))
                || m.pointer("/architecture/input_modalities").and_then(Value::as_array).is_some_and(|a| a.iter().any(|x| x == "image"));
            let levels = props.pointer("/chat_template_caps/reasoning_effort_levels").and_then(Value::as_array);
            let levels: Vec<&str> = levels.into_iter().flatten().filter_map(Value::as_str).collect();
            out.top = top_effort(levels.iter().copied());
            out.efforts = known_efforts(levels.into_iter().chain(["off"]));
            if out.efforts.is_empty() && props["chat_template"].as_str().is_some_and(|t| t.contains("enable_thinking")) {
                out.efforts = efforts(&["off", "on"]);
            }
            out.memory = props.pointer("/default_generation_settings/n_ctx").or(m.get("context_length")).or(m.pointer("/meta/n_ctx")).and_then(Value::as_u64);
            if on {
                look.at_once = props["total_slots"].as_u64().unwrap_or(1).max(1) as usize;
            }
            look.models.push(out);
        }
        look
    }

    fn start(&self) -> Result<()> {
        let program = launch::on_path("llama-server").ok_or_else(|| Problem::new("start_by_hand"))?;
        // without a model it offers every model it has downloaded; one at a time keeps memory free
        launch::open(&program, &["--host", "127.0.0.1", "--port", "8080", "--models-max", "1"])
    }

    async fn prepare(&self, model: &Model, key: Option<&str>) -> Result<Route> {
        let find = |rows: Vec<Value>| rows.into_iter().find(|m| m["id"] == *model.id);
        let row = find(self.list(key).await.map_err(|p| if p.code == "unreachable" { Problem::new("not_running") } else { p })?);
        let row = row.ok_or_else(|| Problem::new("switch_by_hand"))?;
        if !loaded(&row) {
            let failed = |p: Problem| Problem { code: "load_failed".into(), ..p };
            if row.pointer("/status/value").is_none_or(|s| s != "loading") {
                http::post(&format!("{}/models/load", self.url), key, &json!({ "model": model.id }), Duration::from_secs(60)).await.map_err(failed)?;
            }
            let started = Instant::now();
            loop {
                tokio::time::sleep(Duration::from_millis(500)).await;
                let now = find(self.list(key).await?).ok_or_else(|| Problem::new("model_missing"))?;
                if loaded(&now) {
                    break;
                }
                if now.pointer("/status/failed") == Some(&Value::Bool(true)) {
                    return Err(Problem::new("load_failed"));
                }
                if started.elapsed() > LOADING {
                    return Err(Problem::new("timed_out"));
                }
            }
        }
        let props = self.props(row["status"].is_object().then_some(model.id.as_str()), key).await.unwrap_or(Value::Null);
        let memory = props.pointer("/default_generation_settings/n_ctx").and_then(Value::as_u64).or(model.memory);
        Ok(Route { dialect: Dialect::LlamaCpp, url: format!("{}/v1", self.url), model: model.id.clone(), memory, ask_memory: None })
    }

    async fn free(&self, key: Option<&str>) -> Result<()> {
        for m in self.list(key).await? {
            if !m["status"].is_object() {
                // started with a single model: only closing its window gives the memory back
                return Err(Problem::new("stop_by_hand"));
            }
            if loaded(&m) {
                http::post(&format!("{}/models/unload", self.url), key, &json!({ "model": m["id"] }), Duration::from_secs(60)).await?;
            }
        }
        Ok(())
    }
}

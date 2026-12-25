//! Ollama. It loads a model by itself when a question arrives.

use super::{efforts, known_efforts, launch, short_name, top_effort, App, Look, Model, Route, GLANCE, LOCAL_MEMORY};
use crate::problem::{Problem, Result};
use crate::wire::{http, Dialect};
use async_trait::async_trait;
use futures_util::{stream, StreamExt};
use serde_json::{json, Value};
use std::path::PathBuf;

pub struct Ollama {
    pub url: String,
}

impl Ollama {
    fn program(&self) -> Option<PathBuf> {
        launch::find(&[r"%LOCALAPPDATA%\Programs\Ollama\ollama app.exe"]).or_else(|| launch::on_path("ollama"))
    }

    async fn describe(&self, id: String, loaded: bool) -> Option<Model> {
        let about = http::post(&format!("{}/api/show", self.url), None, &json!({ "model": id }), GLANCE * 2).await.unwrap_or(Value::Null);
        let can: Vec<&str> = about["capabilities"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        if !can.is_empty() && !can.contains(&"completion") {
            return None;
        }
        let mut m = Model::local(self, &id, &short_name(&id));
        m.vision = can.contains(&"vision");
        // old versions don't say what a model can do
        m.tools = can.is_empty() || can.contains(&"tools");
        m.loaded = loaded;
        if can.contains(&"thinking") {
            let levels: Vec<&str> = about.pointer("/thinking/values").and_then(Value::as_array).into_iter().flatten().map(|v| match v {
                Value::Bool(true) => "on",
                Value::Bool(false) => "off",
                v => v.as_str().unwrap_or(""),
            }).collect();
            m.top = top_effort(levels.iter().copied());
            m.efforts = match known_efforts(levels) {
                e if !e.is_empty() => e,
                _ if id.contains("gpt-oss") => efforts(&["low", "medium", "high"]),
                _ => efforts(&["off", "on"]),
            };
        }
        let most = about["model_info"].as_object().into_iter().flatten().find(|(k, _)| k.ends_with(".context_length")).and_then(|(_, v)| v.as_u64());
        m.memory = Some(most.unwrap_or(LOCAL_MEMORY).min(LOCAL_MEMORY));
        // models that only pass through to ollama.com are not on this PC
        (about["remote_host"].as_str().is_none() && !id.ends_with("-cloud") && !id.ends_with(":cloud")).then_some(m)
    }

    async fn loaded(&self) -> Result<Vec<String>> {
        let v = http::get(&format!("{}/api/ps", self.url), None, GLANCE).await?;
        Ok(names(&v))
    }
}

fn names(v: &Value) -> Vec<String> {
    v["models"].as_array().into_iter().flatten().filter_map(|m| m["name"].as_str().map(String::from)).collect()
}

#[async_trait]
impl App for Ollama {
    fn id(&self) -> &'static str {
        "ollama"
    }
    fn name(&self) -> &'static str {
        "Ollama"
    }

    async fn look(&self, _key: Option<&str>) -> Look {
        let tags = match http::get(&format!("{}/api/tags", self.url), None, GLANCE).await {
            Ok(v) if v["models"].is_array() => v,
            Ok(_) => return Look::trouble(Problem::new("not_a_model_server"), self.program().is_some()),
            Err(p) if p.code == "unreachable" => return Look { installed: self.program().is_some(), ..Look::default() },
            Err(p) => return Look::trouble(p, self.program().is_some()),
        };
        let loaded = self.loaded().await.unwrap_or_default();
        let mut models: Vec<Model> = stream::iter(names(&tags).into_iter().map(|id| {
            let on = loaded.contains(&id);
            self.describe(id, on)
        }))
        .buffer_unordered(6)
        .filter_map(|m| async { m })
        .collect()
        .await;
        models.sort_by(|a, b| a.name.cmp(&b.name));
        Look { running: true, installed: true, problem: None, models, at_once: 1 }
    }

    fn start(&self) -> Result<()> {
        let program = self.program().ok_or_else(|| Problem::new("not_installed"))?;
        let plain = program.file_stem().is_some_and(|n| n == "ollama");
        launch::open(&program, if plain { &["serve"] } else { &[] })
    }

    async fn prepare(&self, model: &Model, _key: Option<&str>) -> Result<Route> {
        http::get(&format!("{}/api/version", self.url), None, GLANCE).await.map_err(|_| Problem::new("not_running"))?;
        Ok(Route { dialect: Dialect::Ollama, url: self.url.clone(), model: model.id.clone(), memory: model.memory, ask_memory: model.memory })
    }

    async fn free(&self, _key: Option<&str>) -> Result<()> {
        for id in self.loaded().await? {
            http::post(&format!("{}/api/generate", self.url), None, &json!({ "model": id, "keep_alive": 0 }), GLANCE * 8).await?;
        }
        Ok(())
    }
}

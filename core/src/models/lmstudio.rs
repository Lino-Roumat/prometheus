//! LM Studio. Its server is off until started, in LM Studio's Developer tab or with its `lms` command.

use super::{known_efforts, launch, short_name, top_effort, App, Look, Model, Route, GLANCE, LOADING, LOCAL_MEMORY};
use crate::problem::{Problem, Result};
use crate::wire::{http, Dialect};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Duration;

pub struct LmStudio {
    pub url: String,
}

impl LmStudio {
    fn program(&self) -> Option<PathBuf> {
        launch::find(&[r"%USERPROFILE%\.lmstudio\bin\lms.exe", r"%USERPROFILE%\.cache\lm-studio\bin\lms.exe"]).or_else(|| launch::on_path("lms"))
    }

    async fn list(&self, key: Option<&str>) -> Result<Vec<Value>> {
        let v = http::get(&format!("{}/api/v1/models", self.url), key, GLANCE).await?;
        let models = v["models"].as_array().cloned().ok_or_else(|| Problem::new("not_a_model_server"))?;
        Ok(models.into_iter().filter(|m| m["type"] == "llm").collect())
    }

    fn describe(&self, m: &Value) -> Option<Model> {
        let id = m["key"].as_str()?;
        let mut out = Model::local(self, id, m["display_name"].as_str().unwrap_or(&short_name(id)));
        let most = m["max_context_length"].as_u64().unwrap_or(LOCAL_MEMORY);
        out.vision = m.pointer("/capabilities/vision") == Some(&Value::Bool(true));
        out.tools = m.pointer("/capabilities/trained_for_tool_use") != Some(&Value::Bool(false));
        let levels: Vec<&str> = m.pointer("/capabilities/reasoning/allowed_options").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
        out.top = top_effort(levels.iter().copied());
        out.efforts = known_efforts(levels);
        out.memory = m.pointer("/loaded_instances/0/config/context_length").and_then(Value::as_u64).or(Some(most.min(LOCAL_MEMORY)));
        out.loaded = m.pointer("/loaded_instances/0").is_some();
        Some(out)
    }

    async fn unload(&self, models: &[Value], key: Option<&str>) -> Result<()> {
        for i in models.iter().flat_map(|m| m["loaded_instances"].as_array().into_iter().flatten()) {
            http::post(&format!("{}/api/v1/models/unload", self.url), key, &json!({ "instance_id": i["id"] }), Duration::from_secs(60)).await?;
        }
        Ok(())
    }
}

#[async_trait]
impl App for LmStudio {
    fn id(&self) -> &'static str {
        "lmstudio"
    }
    fn name(&self) -> &'static str {
        "LM Studio"
    }

    async fn look(&self, key: Option<&str>) -> Look {
        match self.list(key).await {
            Ok(models) => {
                let at_once = models.iter().filter_map(|m| m.pointer("/loaded_instances/0/config/parallel")?.as_u64()).min().unwrap_or(1);
                Look { running: true, installed: true, problem: None, models: models.iter().filter_map(|m| self.describe(m)).collect(), at_once: at_once.max(1) as usize }
            }
            Err(p) if p.code == "unreachable" => Look { installed: self.program().is_some(), ..Look::default() },
            Err(p) => Look::trouble(p, self.program().is_some()),
        }
    }

    fn start(&self) -> Result<()> {
        launch::open(&self.program().ok_or_else(|| Problem::new("not_installed"))?, &["server", "start"])
    }

    async fn prepare(&self, model: &Model, key: Option<&str>) -> Result<Route> {
        let models = self.list(key).await.map_err(|p| if p.code == "unreachable" { Problem::new("not_running") } else { p })?;
        let m = models.iter().find(|m| m["key"] == *model.id).ok_or_else(|| Problem::new("model_missing"))?;
        let mut name = m.pointer("/loaded_instances/0/id").and_then(Value::as_str).map(String::from);
        if name.is_none() {
            // two large models rarely fit together, so switching gives back the first one's memory
            self.unload(&models, key).await?;
            let body = json!({ "model": model.id, "context_length": model.memory });
            let v = http::post(&format!("{}/api/v1/models/load", self.url), key, &body, LOADING).await.map_err(|p| Problem { code: "load_failed".into(), ..p })?;
            name = v["instance_id"].as_str().map(String::from);
        }
        Ok(Route { dialect: Dialect::OpenAi, url: format!("{}/v1", self.url), model: name.unwrap_or_else(|| model.id.clone()), memory: model.memory, ask_memory: None })
    }

    async fn free(&self, key: Option<&str>) -> Result<()> {
        self.unload(&self.list(key).await?, key).await
    }
}

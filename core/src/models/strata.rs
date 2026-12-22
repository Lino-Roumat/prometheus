//! Strata (github.com/Niko1221/Strata). Two things can answer:
//! - its desktop app, which knows every installed model and can switch between them;
//! - its Terminal, which serves the one model it was started with.
//!
//! The desktop app's `/api/native` addresses are the ones its own window uses. They are not a promised
//! interface, so everything read from them is optional and a change there must end in a clear message.

use super::{efforts, launch, short_name, App, Look, Model, Route, GLANCE, LOADING};
use crate::problem::{Problem, Result};
use crate::wire::{http, Dialect};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub struct Strata {
    pub addresses: Vec<String>,
}

enum Server {
    Desktop(String),
    Terminal(String),
}

impl Strata {
    async fn server(&self) -> Option<Server> {
        for url in &self.addresses {
            let Ok(v) = http::get(&format!("{url}/api/health"), None, GLANCE).await else { continue };
            if v["service"] == "strata" {
                return Some(Server::Terminal(url.clone()));
            }
            if v["ok"] == true && v["uptimeSec"].is_number() {
                return Some(Server::Desktop(url.clone()));
            }
        }
        None
    }

    fn program(&self) -> Option<PathBuf> {
        launch::installed_as("Strata", "strata-desktop.exe")
            .or_else(|| launch::find(&[r"%LOCALAPPDATA%\Strata\strata-desktop.exe", r"%LOCALAPPDATA%\Programs\Strata\strata-desktop.exe"]))
    }

    fn desktop_models(&self, state: &Value) -> Vec<Model> {
        let sizes: Vec<(&Value, &Value)> = list(state, "/catalog/families").iter().flat_map(|f| list(f, "/sizes").iter().map(move |s| (f, s))).collect();
        list(state, "/installed/models")
            .iter()
            .filter(|m| m["ready"] != false)
            .filter_map(|m| {
                let id = m["model"].as_str()?;
                let known = sizes.iter().find(|(_, s)| s["id"] == *id);
                let official = known.and_then(|(f, s)| Some(format!("{} {}", f["title"].as_str()?.trim_end_matches(" (Gyro)"), s["model"].as_str()?)));
                let own = m["display_name"].as_str().map(String::from);
                let running = list(state, "/instances").iter().find(|i| i["model"] == *id && i["status"] == "ready");
                let mut out = Model::local(self, id, &own.or(official).unwrap_or_else(|| short_name(m["model_name"].as_str().unwrap_or(id))));
                out.vision = running.map_or(known.is_some_and(|(_, s)| s["images"] == true), |i| i["vision"] == true);
                out.efforts = efforts(&["off", "low", "medium", "high"]);
                out.memory = running.and_then(|i| i["context"].as_u64()).or(m["context"].as_u64()).filter(|n| *n > 0);
                out.loaded = running.is_some();
                Some(out)
            })
            .collect()
    }

    async fn terminal_models(&self, url: &str, key: Option<&str>) -> Result<Vec<Model>> {
        let v = http::get(&format!("{url}/v1/models"), key, GLANCE).await?;
        Ok(list(&v, "/data")
            .iter()
            .filter_map(|m| {
                let mut out = Model::local(self, m["id"].as_str()?, &short_name(m["id"].as_str()?));
                out.vision = list(m, "/architecture/input_modalities").iter().any(|x| x == "image");
                out.efforts = efforts(&["off", "low", "medium", "high"]);
                out.memory = ["/context_length", "/meta/n_ctx", "/max_model_len"].iter().find_map(|p| m.pointer(p)?.as_u64());
                out.loaded = m.pointer("/status/value").is_none_or(|s| s != "unloaded");
                Some(out)
            })
            .collect())
    }

    async fn load(&self, url: &str, id: &str) -> Result<Value> {
        let job = http::post(&format!("{url}/api/native/operations"), None, &json!({ "kind": "load", "args": { "model": id } }), GLANCE * 4)
            .await
            .map_err(|p| if p.code == "unreachable" { p } else { Problem { code: "load_failed".into(), ..p } })?;
        let started = Instant::now();
        while started.elapsed() < LOADING {
            tokio::time::sleep(Duration::from_millis(700)).await;
            let state = http::get(&format!("{url}/api/native"), None, GLANCE * 4).await?;
            let instance = list(&state, "/instances").iter().find(|i| i["model"] == *id);
            if let Some(i) = instance.filter(|i| i["status"] == "ready") {
                return Ok(i.clone());
            }
            let ended = list(&state, "/jobs").iter().find(|j| j["id"] == job["id"] && j["state"] != "running" && j["state"] != "done");
            let failed = instance.filter(|i| i["status"] == "error").or(ended);
            if let Some(f) = failed {
                let said = f["error"].as_str().or(f["summary"].as_str()).unwrap_or_default();
                return Err(Problem::new("load_failed").detail(said));
            }
        }
        Err(Problem::new("timed_out"))
    }
}

fn list<'a>(v: &'a Value, path: &str) -> &'a [Value] {
    v.pointer(path).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

#[async_trait]
impl App for Strata {
    fn id(&self) -> &'static str {
        "strata"
    }
    fn name(&self) -> &'static str {
        "Strata"
    }

    async fn look(&self, key: Option<&str>) -> Look {
        let models = match self.server().await {
            None => return Look { installed: self.program().is_some(), ..Look::default() },
            Some(Server::Terminal(url)) => self.terminal_models(&url, key).await,
            Some(Server::Desktop(url)) => match http::get(&format!("{url}/api/native"), None, GLANCE * 4).await {
                // it says so when a key was set in Strata, and then wants it for every answer
                Ok(state) => http::get(&format!("{url}/v1/models"), key, GLANCE).await.map(|_| self.desktop_models(&state)),
                Err(p) => Err(p),
            },
        };
        let (models, problem) = match models {
            Ok(m) => (m, None),
            Err(p) => (vec![], Some(p)),
        };
        // Strata's own advice for a 12 GB card is one request at a time
        Look { running: true, installed: true, problem, models, at_once: 1 }
    }

    fn start(&self) -> Result<()> {
        launch::open(&self.program().ok_or_else(|| Problem::new("not_installed"))?, &[])
    }

    async fn prepare(&self, model: &Model, key: Option<&str>) -> Result<Route> {
        let route = |url: &str, id: &str, memory: Option<u64>| Route { dialect: Dialect::OpenAi, url: format!("{url}/v1"), model: id.into(), memory, ask_memory: None };
        match self.server().await.ok_or_else(|| Problem::new("not_running"))? {
            Server::Terminal(url) => {
                let models = self.terminal_models(&url, key).await?;
                let m = models.iter().find(|m| m.id == model.id).ok_or_else(|| Problem::new("switch_by_hand"))?;
                Ok(route(&url, &m.id, m.memory))
            }
            Server::Desktop(url) => {
                let state = http::get(&format!("{url}/api/native"), None, GLANCE * 4).await?;
                let ready = list(&state, "/instances").iter().find(|i| i["model"] == *model.id && i["status"] == "ready").cloned();
                let i = match ready {
                    Some(i) => i,
                    None => self.load(&url, &model.id).await?,
                };
                Ok(route(&url, i["apiModelId"].as_str().unwrap_or(&model.id), i["context"].as_u64().filter(|n| *n > 0).or(model.memory)))
            }
        }
    }

    async fn free(&self, key: Option<&str>) -> Result<()> {
        match self.server().await.ok_or_else(|| Problem::new("not_running"))? {
            Server::Terminal(url) => {
                http::post(&format!("{url}/v1/unload"), key, &json!({}), Duration::from_secs(60)).await?;
            }
            Server::Desktop(url) => {
                let state = http::get(&format!("{url}/api/native"), None, GLANCE * 4).await?;
                for i in list(&state, "/instances") {
                    if let Some(id) = i["id"].as_str() {
                        http::post(&format!("{url}/api/native/instances/{id}/unload"), None, &json!({}), Duration::from_secs(60)).await?;
                    }
                }
            }
        }
        Ok(())
    }
}

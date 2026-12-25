//! Every app and service that can run a model, behind one shape. The chat only knows `Hub`;
//! supporting another app means adding one file here.

mod hub;
mod launch;
mod llamacpp;
mod lmstudio;
mod ollama;
mod online;
mod strata;

pub use hub::{Hub, Source, Status};
pub use online::{Preset, PRESETS};

use crate::github::Site;
use crate::problem::{Problem, Result};
use crate::wire::Dialect;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Local is this PC. Everything else is cloud.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    Local,
    Cloud,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Model {
    /// Unique across every app: "strata::qwen4-35b".
    pub key: String,
    /// What the app itself calls it.
    pub id: String,
    pub name: String,
    /// The app or service that runs it.
    pub source: String,
    pub source_name: String,
    pub place: Place,
    /// It can look at pictures.
    pub vision: bool,
    /// It can use tools. Yes when the app does not say: a refusal is noticed when it answers.
    #[serde(default = "yes")]
    pub tools: bool,
    /// The reasoning efforts it offers, lowest first. Empty when there is nothing to choose.
    pub efforts: Vec<String>,
    /// A level above those, for Max. None when the highest of them is all it has.
    #[serde(skip)]
    pub top: Option<String>,
    /// How much text it can hold at once, in tokens. None when the app does not say.
    pub memory: Option<u64>,
    pub loaded: bool,
    #[serde(default)]
    pub free: bool,
}

/// What was found when looking at an app.
#[derive(Default)]
pub struct Look {
    pub running: bool,
    pub installed: bool,
    pub problem: Option<Problem>,
    pub models: Vec<Model>,
    /// How many answers it can write at the same time.
    pub at_once: usize,
}

impl Look {
    /// The app answered with a problem. If the answer cannot come from this app, another program uses its
    /// address, and then only an installed app is worth showing.
    fn trouble(p: Problem, installed: bool) -> Look {
        let stranger = p.code == "not_a_model_server" || p.code == "model_missing";
        if stranger && !installed {
            return Look::default();
        }
        Look { running: true, installed: true, problem: Some(p), ..Look::default() }
    }
}

/// Where to send a question, once the model is ready.
#[derive(Debug, Clone)]
pub struct Route {
    pub dialect: Dialect,
    pub url: String,
    pub model: String,
    pub memory: Option<u64>,
    /// Told to the app with each question, for apps that would otherwise use a small default.
    pub ask_memory: Option<u64>,
}

/// An app on this PC that runs models.
#[async_trait]
pub trait App: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    async fn look(&self, key: Option<&str>) -> Look;
    /// Opens the app. It returns once asked; `look` tells when it is ready.
    fn start(&self) -> Result<()>;
    /// Makes this model ready, switching from another one if needed.
    async fn prepare(&self, model: &Model, key: Option<&str>) -> Result<Route>;
    /// Gives back the memory its models use. The app stays open.
    async fn free(&self, key: Option<&str>) -> Result<()>;
}

/// Where each app and service answers. Tests point these at simulated ones.
#[derive(Clone, Debug)]
pub struct Addresses {
    pub strata: Vec<String>,
    pub ollama: String,
    pub lmstudio: String,
    pub llamacpp: String,
    /// The search service.
    pub web: String,
    pub github: Site,
}

impl Default for Addresses {
    fn default() -> Self {
        Addresses {
            strata: vec!["http://127.0.0.1:47831".into(), "http://127.0.0.1:8080".into()],
            ollama: "http://127.0.0.1:11434".into(),
            lmstudio: "http://127.0.0.1:1234".into(),
            llamacpp: "http://127.0.0.1:8080".into(),
            web: "https://api.you.com/mcp/free".into(),
            github: Site::default(),
        }
    }
}

/// A local app either answers at once or is not there.
const GLANCE: Duration = Duration::from_millis(2500);
/// Loading a very large model from a slow disk.
const LOADING: Duration = Duration::from_secs(900);
/// Local models can hold far more than fits on a graphics card, and the apps' own defaults are often
/// very small. This is a middle way that holds about 40 pages.
const LOCAL_MEMORY: u64 = 16_384;

fn yes() -> bool {
    true
}

fn efforts(levels: &[&str]) -> Vec<String> {
    levels.iter().map(|s| s.to_string()).collect()
}

/// Keeps the efforts Prometheus offers, in order.
fn known_efforts<'a>(offered: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let offered: Vec<&str> = offered.into_iter().map(|e| if e == "none" { "off" } else { e }).collect();
    let mut kept = efforts(&["off", "on", "low", "medium", "high"]);
    kept.retain(|e| offered.contains(&e.as_str()));
    if kept.iter().any(|e| e == "low" || e == "medium" || e == "high") {
        kept.retain(|e| e != "on");
    }
    if kept.len() > 1 { kept } else { vec![] }
}

/// The highest level an app offers beyond "high", which only Max uses.
fn top_effort<'a>(offered: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let offered: Vec<&str> = offered.into_iter().collect();
    ["max", "xhigh"].into_iter().find(|e| offered.contains(e)).map(String::from)
}

impl Model {
    fn local(app: &dyn App, id: &str, name: &str) -> Model {
        Model {
            key: format!("{}::{id}", app.id()),
            id: id.into(),
            name: name.into(),
            source: app.id().into(),
            source_name: app.name().into(),
            place: Place::Local,
            vision: false,
            tools: true,
            efforts: vec![],
            top: None,
            memory: None,
            loaded: false,
            free: true,
        }
    }

    /// The closest effort this model really offers.
    pub fn effort(&self, wanted: &str) -> Option<String> {
        if self.efforts.is_empty() {
            return None;
        }
        let has = |e: &str| self.efforts.iter().any(|x| x == e);
        let pick = match wanted {
            w if has(w) => w,
            "max" => self.top.as_ref().or(self.efforts.last()).map_or("on", String::as_str),
            "off" => self.efforts[0].as_str(),
            _ if has("on") => "on",
            _ if has("medium") => "medium",
            _ => self.efforts.last().map(String::as_str).unwrap_or("off"),
        };
        Some(pick.into())
    }
}

/// "unsloth/Qwen3-8B-GGUF:Q4_K_M" becomes "Qwen3-8B".
fn short_name(id: &str) -> String {
    let file = id.rsplit(['/', '\\']).next().unwrap_or(id);
    let file = file.strip_suffix(".gguf").unwrap_or(file);
    let file = match file.split_once(':') {
        Some((name, "latest")) => name,
        Some((name, tag)) if tag.to_uppercase().contains("Q") && name.to_uppercase().contains("GGUF") => name,
        _ => file,
    };
    file.trim_end_matches("-GGUF").trim_end_matches("-gguf").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_readable() {
        assert_eq!(short_name("unsloth/Qwen3-8B-GGUF:Q4_K_M"), "Qwen3-8B");
        assert_eq!(short_name(r"C:\models\gemma-3-4b.gguf"), "gemma-3-4b");
        assert_eq!(short_name("gemma3:latest"), "gemma3");
        assert_eq!(short_name("gemma3:27b"), "gemma3:27b");
    }

    #[test]
    fn efforts_match_what_the_model_offers() {
        assert_eq!(known_efforts(["max", "high", "low", "none"]), ["off", "low", "high"]);
        assert_eq!(known_efforts(["on", "off"]), ["off", "on"]);
        assert!(known_efforts(["on"]).is_empty());
        let mut m: Model = serde_json::from_value(serde_json::json!({
            "key": "a::b", "id": "b", "name": "b", "source": "a", "sourceName": "A", "place": "local",
            "vision": false, "efforts": ["off", "on"], "memory": null, "loaded": false }))
        .unwrap();
        assert_eq!(m.effort("high").as_deref(), Some("on"));
        assert_eq!(m.effort("off").as_deref(), Some("off"));
        assert_eq!(m.effort("max").as_deref(), Some("on"));
        m.efforts = efforts(&["low", "high"]);
        assert_eq!(m.effort("max").as_deref(), Some("high"));
        m.top = top_effort(["low", "xhigh"]);
        assert_eq!(m.effort("max").as_deref(), Some("xhigh"));
        assert_eq!(m.effort("off").as_deref(), Some("low"));
        m.efforts.clear();
        assert_eq!(m.effort("high"), None);
    }
}

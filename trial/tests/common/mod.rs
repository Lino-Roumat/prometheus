#![allow(dead_code)]

pub mod boat;
pub mod game;

use prometheus_core::events::{Event, Tell};
use prometheus_core::secrets::InMemory;
use prometheus_core::tools::Tools;
use prometheus_core::update::Updates;
use prometheus_core::{problem::Problem, App, Config};
use prometheus_trial::sim::{Unfenced, World, KEY};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tempfile::TempDir;

pub struct Trial {
    pub app: App,
    pub world: World,
    pub events: Arc<Mutex<Vec<Event>>>,
    pub folder: TempDir,
}

pub fn open(folder: &Path, world: &World, events: &Arc<Mutex<Vec<Event>>>) -> App {
    open_with(folder, world, events, vec![])
}

pub fn open_with(folder: &Path, world: &World, events: &Arc<Mutex<Vec<Event>>>, tools: Tools) -> App {
    let events = events.clone();
    let tell: Tell = Arc::new(move |e| events.lock().unwrap().push(e));
    let updates = Arc::new(Updates::new(folder.join("updates"), world.shop.clone(), tell.clone()));
    App::open(Config { updates, folder: folder.into(), secrets: Arc::new(InMemory::default()), addresses: world.addresses.clone(), tell, tools, runner: Some(Arc::new(Unfenced { on: true.into() })) }).unwrap()
}

/// How long something may take before a test gives up. On a computer that has just started, Windows once took
/// 12 seconds to open its first program.
pub const PATIENCE: Duration = Duration::from_secs(60);

/// Waits until it is so. A pause of a fixed length would be too short on a slow computer.
pub async fn wait_for(what: &str, ok: impl AsyncFn() -> bool) {
    let since = Instant::now();
    while !ok().await {
        assert!(since.elapsed() < PATIENCE, "waited too long for {what}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

impl Trial {
    /// Starts with these apps open, already looked at.
    pub async fn new(apps: &[&str]) -> Trial {
        Trial::with(apps, vec![]).await
    }

    pub async fn with(apps: &[&str], tools: Tools) -> Trial {
        let world = World::new(apps).await;
        let (folder, events) = (tempfile::tempdir().unwrap(), Arc::default());
        let t = Trial { app: open_with(folder.path(), &world, &events, tools), world, events, folder };
        t.call("sources", json!({})).await;
        t
    }

    pub async fn try_call(&self, name: &str, args: Value) -> Result<Value, Problem> {
        self.app.call(name, args).await
    }

    pub async fn call(&self, name: &str, args: Value) -> Value {
        self.try_call(name, args).await.unwrap_or_else(|p| panic!("{name}: {p:?}"))
    }

    pub async fn code(&self, name: &str, args: Value) -> String {
        self.try_call(name, args).await.expect_err(name).code
    }

    /// Asks in a chat, or in a new one. Returns the chat's id at once.
    pub async fn ask(&self, chat: Option<&str>, model: &str, text: &str) -> String {
        let v = self.call("ask", json!({ "chatId": chat, "text": text, "model": model, "effort": "off" })).await;
        v["chat"]["id"].as_str().unwrap().into()
    }

    pub async fn chat(&self, id: &str) -> Value {
        self.call("chat", json!({ "id": id })).await
    }

    /// Waits for a chat's answer to end and returns it.
    pub async fn done(&self, id: &str) -> Value {
        self.until(id, |m, running| !running && m["state"] != "waiting").await
    }

    pub async fn until(&self, id: &str, ok: impl Fn(&Value, bool) -> bool) -> Value {
        let since = Instant::now();
        while since.elapsed() < PATIENCE {
            let c = self.chat(id).await;
            let m = c["messages"].as_array().unwrap().last().unwrap().clone();
            if ok(&m, !c["running"].is_null()) {
                return m;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("waited too long: {}", self.chat(id).await);
    }

    /// Connects the pretend OpenRouter and puts its models in the list.
    pub async fn connect_online(&self) {
        let url = format!("{}/v1", self.world.online);
        let v = self.call("connect", json!({ "kind": "openrouter", "name": "OpenRouter", "url": url, "key": KEY })).await;
        for m in v["models"].as_array().unwrap() {
            self.call("choose_model", json!({ "id": "openrouter", "model": m, "on": true })).await;
        }
    }
}

pub const GEMMA: &str = "ollama::gemma3:latest";
pub const QWEN: &str = "strata::qwen4-35b";

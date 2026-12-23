//! A project whose folder is a copy of the pretend repository lino/boat, and a model that works in it.

use super::{Trial, QWEN};
use prometheus_trial::sim::{GitHub, Said};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

pub struct Boat {
    pub t: Trial,
    pub hub: Arc<GitHub>,
    pub project: String,
    /// Where the person keeps their projects.
    pub parent: tempfile::TempDir,
    pub at: PathBuf,
}

pub async fn connected() -> (Trial, Arc<GitHub>) {
    let t = Trial::new(&["strata", "github"]).await;
    let hub = t.world.github.clone().unwrap();
    t.call("connect_github", json!({})).await;
    hub.now.lock().unwrap().said = Said::Yes;
    t.call("wait_github", json!({})).await;
    (t, hub)
}

impl Boat {
    pub async fn new() -> Boat {
        let (t, hub) = connected().await;
        let parent = tempfile::tempdir().unwrap();
        let project = t.call("save_project", json!({ "name": "Boat" })).await["id"].as_str().unwrap().to_string();
        t.app.download_repo(&project, "lino/boat", parent.path()).await.unwrap();
        let at = parent.path().join("boat");
        Boat { t, hub, project, parent, at }
    }

    /// Lets the pretend model use these tools one after the other. Returns the chat.
    pub async fn begin(&self, steps: &[(&str, Value)]) -> String {
        let uses: Vec<String> = steps.iter().map(|(name, inputs)| format!("{name} {inputs}")).collect();
        let v = self.t.call("ask", json!({ "projectId": self.project, "text": format!("Use: {}", uses.join(" then ")), "model": QWEN, "effort": "off" })).await;
        v["chat"]["id"].as_str().unwrap().into()
    }

    pub async fn all(&self, steps: &[(&str, Value)]) -> Value {
        let id = self.begin(steps).await;
        self.t.done(&id).await
    }

    /// Answers every question with yes and gives back the message and what was asked.
    pub async fn agree(&self, steps: &[(&str, Value)]) -> (Value, Vec<Value>) {
        let (id, mut asked) = (self.begin(steps).await, vec![]);
        loop {
            let m = self.t.until(&id, |m, running| asking(m).is_some() || !running).await;
            let Some(step) = asking(&m) else { return (m, asked) };
            asked.push(step["shown"].clone());
            self.t.call("reply", json!({ "id": step["id"], "yes": true })).await;
            self.t.until(&id, |m, _| asking(m).is_none_or(|s| s["id"] != step["id"])).await;
        }
    }

    pub fn read(&self, path: &str) -> String {
        fs::read_to_string(self.at.join(path)).unwrap_or_default().replace("\r\n", "\n")
    }

    pub fn write(&self, path: &str, text: &str) {
        fs::write(self.at.join(path), text).unwrap();
    }

    /// Git as the person has it on their computer, with their own settings. On Windows these often say that
    /// lines end in another way, and Prometheus follows them.
    pub fn git(&self, args: &[&str]) -> String {
        let mut c = std::process::Command::new("git");
        c.current_dir(&self.at).args(["-c", "commit.gpgsign=false"]).args(args);
        for who in ["AUTHOR", "COMMITTER"] {
            c.env(format!("GIT_{who}_NAME"), "Lino").env(format!("GIT_{who}_EMAIL"), "lino@example.com");
        }
        let out = c.output().expect("git is needed for these tests");
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    pub async fn project(&self) -> Value {
        self.t.call("projects", json!({})).await[0].clone()
    }

    pub async fn state(&self) -> Value {
        self.t.call("repo_state", json!({ "id": self.project })).await
    }

    pub fn written(&self) -> usize {
        self.hub.now.lock().unwrap().written.len()
    }
}

pub fn asking(m: &Value) -> Option<&Value> {
    m["steps"].as_array().unwrap().iter().find(|s| s["state"] == "asking")
}

pub fn states(m: &Value) -> Vec<&str> {
    m["steps"].as_array().unwrap().iter().map(|s| s["state"].as_str().unwrap()).collect()
}

pub fn send(title: &str) -> (&'static str, Value) {
    ("open_pull_request", json!({ "title": title, "about": "What it does." }))
}

pub fn latest(to: &str) -> (&'static str, Value) {
    ("get_latest", json!({ "to": to }))
}

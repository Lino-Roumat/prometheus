//! A project with a game in it, whose work is shared out to threads.

use super::{Trial, PATIENCE, QWEN};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

pub struct Game {
    pub t: Trial,
    pub project: String,
}

pub fn asking(m: &Value) -> Option<&Value> {
    m["steps"].as_array()?.iter().find(|s| s["state"] == "asking")
}

/// The words that let the pretend model share out these jobs.
pub fn give(jobs: &[(&str, &str)]) -> String {
    let threads: Vec<Value> = jobs.iter().map(|(name, job)| json!({ "name": name, "job": job })).collect();
    format!("Use: start_threads {}", json!({ "threads": threads }))
}

impl Game {
    pub async fn new() -> Game {
        let t = Trial::new(&["strata"]).await;
        let project = t.call("save_project", json!({ "name": "Video game" })).await["id"].as_str().unwrap().to_string();
        Game { t, project }
    }

    /// Asks in the main chat. Returns its id.
    pub async fn main(&self, words: &str) -> String {
        self.with(QWEN, true, words).await
    }

    pub async fn with(&self, model: &str, main: bool, words: &str) -> String {
        let v = self.t.call("ask", json!({ "projectId": self.project, "main": main, "text": words, "model": model, "effort": "off" })).await;
        v["chat"]["id"].as_str().unwrap().into()
    }

    /// Shares out jobs and answers the question about them.
    pub async fn share(&self, jobs: &[(&str, &str)], reply: Value) -> String {
        let main = self.main(&give(jobs)).await;
        self.answer(&main, reply).await;
        main
    }

    pub async fn answer(&self, main: &str, mut reply: Value) {
        let m = self.t.until(main, |m, _| asking(m).is_some()).await;
        reply["id"] = asking(&m).unwrap()["id"].clone();
        self.t.call("reply", reply).await;
    }

    pub async fn chats(&self) -> Vec<Value> {
        self.t.call("chats", json!({})).await.as_array().unwrap().clone()
    }

    /// Waits for the thread when it was only just allowed to start.
    pub async fn thread(&self, name: &str) -> Value {
        let since = Instant::now();
        while since.elapsed() < PATIENCE {
            if let Some(c) = self.chats().await.into_iter().find(|c| c["title"] == name) {
                return c;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("no thread {name}")
    }

    pub async fn id(&self, name: &str) -> String {
        self.thread(name).await["id"].as_str().unwrap().into()
    }

    /// Waits until the main chat has answered this many questions, and gives back all its messages.
    pub async fn answered(&self, main: &str, times: usize) -> Vec<Value> {
        let since = Instant::now();
        while since.elapsed() < PATIENCE {
            let c = self.t.chat(main).await;
            let all = c["messages"].as_array().unwrap();
            if all.len() == times * 2 && c["running"].is_null() {
                return all.clone();
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("waited too long: {}", self.t.chat(main).await);
    }
}

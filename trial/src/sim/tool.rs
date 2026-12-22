//! A pretend tool. What it finds depends on the word: "slow" takes a while, "missing" fails, "long" finds
//! a very long text, and "short" is kept in a shorter form for later questions.

use async_trait::async_trait;
use prometheus_core::tools::{At, Outcome, Tool, ToolSpec};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

#[derive(Default)]
pub struct LookUp {
    running: AtomicUsize,
    /// The most that ever ran at the same time.
    pub most: AtomicUsize,
    /// How many were begun and how many came to their end.
    pub begun: AtomicUsize,
    pub ended: AtomicUsize,
}

struct Running<'a>(&'a LookUp);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.running.fetch_sub(1, Ordering::SeqCst);
    }
}

#[async_trait]
impl Tool for LookUp {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "look_up",
            about: "Looks up a word.".into(),
            inputs: json!({ "type": "object", "properties": { "word": { "type": "string" } }, "required": ["word"] }),
        }
    }
    fn hint(&self) -> String {
        "Look up words you do not know.".into()
    }
    fn alongside(&self) -> bool {
        true
    }
    fn starting(&self, inputs: &Value) -> Value {
        json!({ "title": inputs["word"] })
    }
    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        self.begun.fetch_add(1, Ordering::SeqCst);
        self.most.fetch_max(self.running.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
        let _running = Running(self);
        let word = inputs["word"].as_str().unwrap_or("");
        at.show(json!({ "title": word, "detail": "Halfway" }));
        tokio::time::sleep(Duration::from_millis(match word {
            "slow" => 6000,
            _ => 100,
        }))
        .await;
        self.ended.fetch_add(1, Ordering::SeqCst);
        let shown = json!({ "title": word, "detail": format!("Found {word}") });
        match word {
            "missing" => Outcome::failed("No such word.", json!({ "title": word, "detail": "Not found" })),
            "long" => Outcome::done("long ".repeat(20_000), shown),
            "short" => Outcome::done("all about short", shown).later("short, in short"),
            _ => Outcome::done(format!("all about {word}"), shown),
        }
    }
}

//! The settings a model can change, by the names it uses for them.

use super::names::bare;
use crate::problem::Result;
use crate::store::Store;
use serde_json::{json, Value};

pub struct Setting {
    pub name: &'static str,
    /// What it is saved as.
    pub key: &'static str,
    /// What it can be. Empty for on and off.
    pub options: &'static [&'static str],
    pub usual: &'static str,
    /// Where Settings has it.
    pub part: &'static str,
}

const fn choice(name: &'static str, key: &'static str, options: &'static [&'static str], usual: &'static str, part: &'static str) -> Setting {
    Setting { name, key, options, usual, part }
}
const fn switch(name: &'static str, key: &'static str, usual: &'static str, part: &'static str) -> Setting {
    Setting { name, key, options: &[], usual, part }
}

pub const MODEL: &str = "model_for_new_conversations";
/// Turning this on lets what Prometheus remembers leave the PC.
pub const CLOUD: &str = "memory_for_cloud_models";

pub const ALL: [Setting; 9] = [
    choice("theme", "theme", &["light", "dark", "windows"], "windows", "look"),
    choice("text_size", "size", &["small", "medium", "large"], "medium", "look"),
    switch("animation", "animate", "on", "look"),
    switch("show_work", "expandWork", "on", "look"),
    choice("effort_for_new_conversations", "effort", &["off", "low", "medium", "high", "max"], "medium", "models"),
    switch("web_search_in_new_conversations", "web", "on", "web"),
    switch("memory", "memory", "on", "memory"),
    switch(CLOUD, "memoryCloud", "off", "memory"),
    switch("automatic_updates", "updates", "on", "about"),
];

/// What has no switch that a model may turn, and the part of Settings that has it.
pub const THEIRS: [(&str, &str); 4] = [("programs", "programs"), ("phone", "phones"), ("export", "data"), ("copies", "data")];

pub fn find(name: &str) -> Option<&'static Setting> {
    let wanted = bare(name);
    let exact = ALL.iter().find(|s| bare(s.name) == wanted || s.key.to_lowercase() == wanted);
    // "font size" and "dark mode" are how people say it
    exact.or_else(|| {
        let by = |name: &str| ALL.iter().find(|s| s.name == name);
        match () {
            _ if wanted.contains("cloud") => by(CLOUD),
            _ if wanted.contains("theme") || wanted.contains("mode") || wanted.contains("colour") || wanted.contains("color") => by("theme"),
            _ if wanted.contains("size") => by("text_size"),
            _ if wanted.contains("anim") => by("animation"),
            _ if wanted.contains("effort") => by("effort_for_new_conversations"),
            _ if wanted.contains("web") => by("web_search_in_new_conversations"),
            _ if wanted.contains("update") => by("automatic_updates"),
            _ if wanted.contains("memory") => by("memory"),
            _ => None,
        }
    })
}

/// The one setting that can be this, when a small model gives the value alone: only the theme can be dark.
pub fn only(to: &Value) -> Option<&'static Setting> {
    let mut fitting = ALL.iter().filter(|s| !s.options.is_empty() && s.read(to).is_ok());
    fitting.next().filter(|_| fitting.next().is_none())
}

/// "On", true and 1 are the same to a person.
pub fn on(to: &Value) -> Option<bool> {
    match to {
        Value::Bool(b) => Some(*b),
        Value::Number(n) => Some(n.as_f64() != Some(0.0)),
        Value::String(s) => match s.trim().to_lowercase().as_str() {
            "on" | "true" | "yes" | "1" | "enabled" | "enable" => Some(true),
            "off" | "false" | "no" | "0" | "disabled" | "disable" | "none" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

impl Setting {
    /// What to save for what the model wrote, and how it is called. `Err` is what it can be.
    pub fn read(&self, to: &Value) -> std::result::Result<(Value, String), String> {
        if self.options.is_empty() {
            return on(to).map(|b| (json!(b), if b { "on" } else { "off" }.into())).ok_or_else(|| "on or off".into());
        }
        let said = match to {
            Value::String(s) => s.trim().to_lowercase(),
            other => other.to_string(),
        };
        let found = self.options.iter().find(|o| **o == said || (**o == "windows" && ["system", "auto", "same as windows"].contains(&said.as_str())));
        found.map(|o| (json!(o), o.to_string())).ok_or_else(|| self.options.join(", "))
    }

    pub fn now(&self, store: &Store) -> Result<String> {
        Ok(match store.setting(self.key)? {
            Some(Value::Bool(b)) => if b { "on" } else { "off" }.into(),
            Some(Value::String(s)) => s,
            _ => self.usual.into(),
        })
    }

    pub fn choices(&self) -> String {
        if self.options.is_empty() { "on, off".into() } else { self.options.join(", ") }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_found_by_what_people_call_them() {
        for (said, name) in [("theme", "theme"), ("dark mode", "theme"), ("Text size", "text_size"), ("web search", "web_search_in_new_conversations"), ("memoryCloud", CLOUD), ("memory", "memory")] {
            assert_eq!(find(said).map(|s| s.name), Some(name), "{said}");
        }
        assert!(find("volume").is_none());
        for (to, name) in [(json!("Dark"), Some("theme")), (json!("large"), Some("text_size")), (json!("medium"), None), (json!("pink"), None), (json!(true), None)] {
            assert_eq!(only(&to).map(|s| s.name), name, "{to}");
        }
        assert_eq!(find("theme").unwrap().read(&json!("Dark")).unwrap().1, "dark");
        assert_eq!(find("memory").unwrap().read(&json!("false")).unwrap(), (json!(false), "off".into()));
        assert_eq!(find("theme").unwrap().read(&json!("pink")).unwrap_err(), "light, dark, windows");
    }
}

//! You.com, through the address it keeps open for everyone: no account and no key, so nothing here can ever
//! cost money. It speaks MCP, of which only "use this tool" is needed.

use super::{Hit, Service};
use crate::problem::{Problem, Result};
use crate::wire::http;
use async_trait::async_trait;
use serde_json::{json, Value};
use std::time::Duration;

const SPOKEN: &str = "2026-07-28";
/// Reading a page can mean fetching it first.
const PATIENCE: Duration = Duration::from_secs(40);

pub struct You {
    pub url: String,
}

#[async_trait]
impl Service for You {
    fn name(&self) -> &'static str {
        "You.com"
    }

    fn daily(&self) -> u32 {
        100
    }

    async fn search(&self, words: &str, recent: Option<&str>, count: usize) -> Result<Vec<Hit>> {
        let mut args = json!({ "query": words, "count": count });
        if let Some(r) = recent {
            args["freshness"] = json!(r);
        }
        Ok(hits(&self.ask("you-search", args).await?))
    }

    async fn read(&self, url: &str) -> Result<Hit> {
        let v = self.ask("you-extract", json!({ "url": url })).await?;
        page(&v).ok_or_else(|| Problem::new("page_unreadable"))
    }
}

impl You {
    async fn ask(&self, tool: &str, args: Value) -> Result<Value> {
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": args, "_meta": {
            "io.modelcontextprotocol/protocolVersion": SPOKEN,
            "io.modelcontextprotocol/clientInfo": { "name": "mcp-client", "version": "1.0" },
            "io.modelcontextprotocol/clientCapabilities": {},
        } } });
        let q = http::client(&self.url, Some(PATIENCE))?
            .post(&self.url)
            .header("accept", "application/json, text/event-stream")
            .header("mcp-protocol-version", SPOKEN)
            .header("mcp-method", "tools/call")
            .header("mcp-name", tool)
            // a request that does not say what sent it is turned away
            .header("user-agent", "mcp-client/1.0")
            .json(&body);
        let reply = q.send().await.map_err(http::unreachable)?;
        let status = reply.status().as_u16();
        let wait = reply.headers().get("retry-after").and_then(|v| v.to_str().ok()?.trim().parse::<u64>().ok());
        let text = reply.text().await.map_err(http::unreachable)?;
        match status {
            200..=299 => {}
            // 402 asks for payment, which Prometheus never does
            402 => return Err(Problem::new("web_used_up")),
            // too many at once is over in a moment; anything longer is the allowance of the day
            429 if wait.is_some_and(|s| s <= 60) => return Err(Problem::new("web_too_fast")),
            429 => return Err(Problem::new("web_used_up")),
            _ => return Err(Problem::new("web_trouble").detail(format!("{status} {}", said(&text)))),
        }
        let v = message(&text).ok_or_else(|| Problem::new("web_trouble"))?;
        let r = &v["result"];
        if let Some(e) = v.get("error").filter(|e| !e.is_null()) {
            return Err(refusal(e["message"].as_str().unwrap_or("")));
        }
        if r["isError"] == true {
            return Err(refusal(r["content"][0]["text"].as_str().unwrap_or("")));
        }
        if r["structuredContent"].is_object() {
            return Ok(r["structuredContent"].clone());
        }
        let text = r["content"][0]["text"].as_str().unwrap_or("");
        Ok(serde_json::from_str(text).unwrap_or_else(|_| json!({ "markdown": text })))
    }
}

/// A server's own words, unless it sent a whole web page.
fn said(text: &str) -> String {
    if text.trim_start().starts_with('<') {
        return String::new();
    }
    let v: Option<Value> = serde_json::from_str(text).ok();
    v.and_then(|v| http::message_in(&v).or_else(|| v["detail"].as_str().map(String::from))).unwrap_or_else(|| text.into())
}

/// The reply comes as one JSON text, or as a stream whose last `data:` line holds it.
fn message(text: &str) -> Option<Value> {
    if let Ok(v) = serde_json::from_str(text) {
        return Some(v);
    }
    let parts = text.lines().filter_map(|l| serde_json::from_str::<Value>(l.strip_prefix("data:")?.trim()).ok());
    parts.filter(|v| v.get("result").is_some() || v.get("error").is_some()).last()
}

fn refusal(text: &str) -> Problem {
    let low = text.to_lowercase();
    let over = ["daily", "per day", "quota", "limit reached", "limit exceeded", "free tier", "payment", "insufficient credits"];
    Problem::new(if over.iter().any(|w| low.contains(w)) { "web_used_up" } else { "web_trouble" }).detail(text)
}

fn words(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").trim().to_string()
}

/// The words of a result: the passages that fit the question, or else its description.
fn passages(v: &Value) -> Vec<String> {
    for list in [&v["contents"]["highlights"], &v["snippets"]] {
        let found: Vec<String> = list.as_array().into_iter().flatten().filter_map(|p| p.as_str().or_else(|| p["text"].as_str())).map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
        if !found.is_empty() {
            return found;
        }
    }
    Some(words(v, "description")).filter(|d| !d.is_empty()).into_iter().collect()
}

fn hits(v: &Value) -> Vec<Hit> {
    let list = |key: &str| v["results"][key].as_array().cloned().unwrap_or_default();
    let one = |v: &Value| Hit { title: words(v, "title"), url: words(v, "url"), date: day(&words(v, "page_age")), passages: passages(v) };
    list("web").iter().chain(list("news").iter()).map(one).collect()
}

/// "2026-03-14T00:00:00" becomes "2026-03-14".
fn day(age: &str) -> Option<String> {
    let d = age.get(..10)?;
    (d.len() == 10 && d.bytes().enumerate().all(|(n, b)| if n == 4 || n == 7 { b == b'-' } else { b.is_ascii_digit() })).then(|| d.into())
}

/// A page can come bare, in a list, or among results; its text is always called markdown.
fn page(v: &Value) -> Option<Hit> {
    let places = [v, &v[0], &v["results"], &v["results"][0], &v["results"]["web"][0], &v["pages"][0], &v["contents"][0]];
    places.into_iter().find_map(|p| {
        let text = [words(p, "markdown"), words(&p["contents"], "markdown"), words(p, "content")].into_iter().find(|t| !t.is_empty())?;
        Some(Hit { title: words(p, "title"), url: words(p, "url"), date: day(&words(p, "page_age")), passages: vec![text] })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_are_read() {
        let v = json!({ "results": {
            "web": [{ "url": "https://a.org/x", "title": " A ", "page_age": "2026-03-14T00:00:00", "contents": { "highlights": ["one", "two"] }, "snippets": ["no"] },
                    { "url": "https://b.org", "title": "B", "description": "about b" }],
            "news": [{ "url": "https://c.org", "title": "C", "snippets": ["news"] }] } });
        let h = hits(&v);
        assert_eq!(h[0], Hit { title: "A".into(), url: "https://a.org/x".into(), date: Some("2026-03-14".into()), passages: vec!["one".into(), "two".into()] });
        assert_eq!((h[1].passages[0].as_str(), h[1].date.as_ref()), ("about b", None));
        assert_eq!(h[2].passages, ["news"]);
        assert!(hits(&json!({})).is_empty());
    }

    #[test]
    fn both_ways_of_replying_are_understood() {
        let m = r#"{"jsonrpc":"2.0","id":1,"result":{"a":1}}"#;
        assert_eq!(message(m).unwrap()["result"]["a"], 1);
        assert_eq!(message(&format!("event: message\ndata: {{\"method\":\"note\"}}\n\nevent: message\ndata: {m}\n\n")).unwrap()["result"]["a"], 1);
        assert!(message("<html>").is_none());
    }

    #[test]
    fn a_used_up_day_is_told_from_other_trouble() {
        assert_eq!(refusal("Daily limit reached for the free profile").code, "web_used_up");
        assert_eq!(refusal("count must be less than or equal to 100").code, "web_trouble");
    }

    #[test]
    fn pages_are_found_wherever_they_are() {
        for v in [json!({ "markdown": "text" }), json!([{ "markdown": "text" }]), json!({ "results": [{ "contents": { "markdown": "text" } }] })] {
            assert_eq!(page(&v).unwrap().passages, ["text"]);
        }
        assert!(page(&json!({ "results": [] })).is_none());
    }
}

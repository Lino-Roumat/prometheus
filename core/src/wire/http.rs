//! Web requests, with the rules that keep private text where it belongs.

use crate::models::Place;
use crate::problem::{Problem, Result};
use reqwest::{Client, Response, StatusCode, Url};
use serde_json::Value;
use std::time::Duration;

/// "Local" means this PC and nothing else. Another machine on the home network counts as cloud.
pub fn place_of(url: &str) -> Place {
    let local = Url::parse(url).ok().is_some_and(|u| match u.host() {
        Some(url::Host::Domain(d)) => d == "localhost",
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    });
    if local { Place::Local } else { Place::Cloud }
}

/// An address on the open web: not this PC, not another machine at home, not a bare number.
pub fn public(url: &str) -> bool {
    Url::parse(url).ok().is_some_and(|u| match u.host() {
        Some(url::Host::Domain(d)) => {
            let d = d.trim_end_matches('.').to_lowercase();
            d.contains('.') && ![".localhost", ".local", ".lan", ".home", ".internal", ".home.arpa"].iter().any(|end| d.ends_with(end))
        }
        _ => false,
    })
}

/// Checks an address typed by a person and gives it back in one standard form.
pub fn tidy_address(text: &str) -> Result<String> {
    let bad = || Problem::new("bad_address");
    let u = Url::parse(text.trim()).map_err(|_| bad())?;
    let plain = u.username().is_empty() && u.password().is_none() && u.query().is_none() && u.fragment().is_none();
    if !matches!(u.scheme(), "http" | "https") || !u.has_host() || !plain {
        return Err(bad());
    }
    let tidy = u.as_str().trim_end_matches('/').to_string();
    if u.scheme() == "http" && place_of(&tidy) == Place::Cloud {
        // the key and the chat would cross the network readable by anyone on the way
        return Err(Problem::new("unsafe_address"));
    }
    Ok(tidy)
}

/// `limit` is for short questions such as "are you there". Answers have none, because a local model may
/// think for a long time before its first word; the person can always press stop.
pub fn client(url: &str, limit: Option<Duration>) -> Result<Client> {
    let same_place = reqwest::redirect::Policy::custom(|next| {
        // a chat is never passed on to a different address than the one the person connected
        let same = next.previous().first().is_some_and(|first| first.origin() == next.url().origin());
        if same && next.previous().len() < 5 { next.follow() } else { next.stop() }
    });
    let mut b = Client::builder().redirect(same_place);
    b = match place_of(url) {
        // Windows spends two seconds on a closed door on this PC; an open one answers in a moment
        Place::Local => b.no_proxy().connect_timeout(Duration::from_millis(500)),
        Place::Cloud => b.connect_timeout(Duration::from_secs(15)),
    };
    if let Some(limit) = limit {
        b = b.timeout(limit);
    }
    b.build().map_err(|e| Problem::new("network").detail(e.to_string()))
}

/// A request that got no answer at all. The address is left out: it can hold private parts.
pub fn unreachable(e: reqwest::Error) -> Problem {
    let e = e.without_url();
    let mut text = e.to_string();
    let mut cause = std::error::Error::source(&e);
    while let Some(c) = cause {
        text = c.to_string();
        cause = c.source();
    }
    Problem::new("unreachable").detail(text)
}

/// Turns a refusal into a problem, keeping the server's own explanation.
pub async fn refused(r: Response) -> Problem {
    let status = r.status();
    let text = r.text().await.unwrap_or_default();
    explain(status, &text)
}

pub fn explain(status: StatusCode, text: &str) -> Problem {
    let said = serde_json::from_str::<Value>(text).ok().and_then(|v| message_in(&v)).unwrap_or_else(|| {
        if text.trim_start().starts_with('<') { String::new() } else { text.to_string() }
    });
    let low = said.to_lowercase();
    let too_long = ["context length", "context window", "context size", "too many tokens", "maximum context", "exceeds the available context"];
    let code = match status.as_u16() {
        400 | 413 | 422 if too_long.iter().any(|w| low.contains(w)) => "too_long",
        401 | 403 => "key_refused",
        402 => "no_credit",
        404 => "model_missing",
        408 | 504 => "timed_out",
        429 => "limit_reached",
        500.. => "server_error",
        _ => "refused",
    };
    Problem::new(code).detail(said)
}

/// The human sentence inside an error reply. Servers disagree on where they put it.
pub fn message_in(v: &Value) -> Option<String> {
    let e = v.get("error").or_else(|| v.get(0).and_then(|x| x.get("error"))).unwrap_or(v);
    let direct = e.as_str().or_else(|| e.get("message").and_then(Value::as_str)).or_else(|| v.get("message").and_then(Value::as_str));
    // OpenRouter hides the useful part one level down
    let deeper = e.pointer("/metadata/raw").and_then(Value::as_str);
    match (direct, deeper) {
        (Some("Provider returned error"), Some(x)) => Some(x.to_string()),
        (d, _) => d.map(String::from),
    }
}

/// A short question with a JSON answer.
pub async fn get(url: &str, key: Option<&str>, limit: Duration) -> Result<Value> {
    let mut r = client(url, Some(limit))?.get(url);
    if let Some(k) = key {
        r = r.bearer_auth(k);
    }
    read(r.send().await).await.map_err(|p| p.hide(key))
}

pub async fn post(url: &str, key: Option<&str>, body: &Value, limit: Duration) -> Result<Value> {
    let mut r = client(url, Some(limit))?.post(url).json(body);
    if let Some(k) = key {
        r = r.bearer_auth(k);
    }
    read(r.send().await).await.map_err(|p| p.hide(key))
}

async fn read(r: reqwest::Result<Response>) -> Result<Value> {
    let r = r.map_err(unreachable)?;
    if !r.status().is_success() {
        return Err(refused(r).await);
    }
    let text = r.text().await.map_err(unreachable)?;
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&text).map_err(|_| Problem::new("not_a_model_server"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_pc_is_local() {
        for u in ["http://localhost:1/v1", "http://127.0.0.1:11434", "http://[::1]:80"] {
            assert_eq!(place_of(u), Place::Local, "{u}");
        }
        for u in ["https://openrouter.ai/api/v1", "http://192.168.1.5:8080", "http://localhost.evil.com", "http://127.0.0.1.evil.com", "nonsense"] {
            assert_eq!(place_of(u), Place::Cloud, "{u}");
        }
    }

    #[test]
    fn home_is_not_the_web() {
        assert!(public("https://example.com/a") && public("http://sub.example.org"));
        for u in ["http://localhost", "http://a.localhost", "http://127.0.0.1", "http://[::1]", "http://8.8.8.8", "http://router", "http://nas.local/x", "nonsense"] {
            assert!(!public(u), "{u}");
        }
    }

    #[test]
    fn addresses_are_checked() {
        assert_eq!(tidy_address(" https://api.x.ai/v1/ ").unwrap(), "https://api.x.ai/v1");
        for bad in ["api.x.ai", "ftp://x.ai", "https://me:pw@x.ai", "https://x.ai/?key=1", ""] {
            assert_eq!(tidy_address(bad).unwrap_err().code, "bad_address", "{bad}");
        }
        assert_eq!(tidy_address("http://x.ai/v1").unwrap_err().code, "unsafe_address");
    }

    #[test]
    fn refusals_are_understood() {
        let s = |n| StatusCode::from_u16(n).unwrap();
        assert_eq!(explain(s(400), r#"{"error":{"message":"This model's maximum context length is 4096"}}"#).code, "too_long");
        assert_eq!(explain(s(401), "").code, "key_refused");
        assert_eq!(explain(s(502), "<html>Bad gateway</html>"), Problem::new("server_error"));
        let nested = r#"{"error":{"message":"Provider returned error","metadata":{"raw":"slow down"}}}"#;
        assert_eq!(explain(s(429), nested).detail.as_deref(), Some("slow down"));
        assert_eq!(explain(s(400), r#"{"error":"plain"}"#).detail.as_deref(), Some("plain"));
    }
}

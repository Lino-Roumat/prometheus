//! Tries to come in without permission, in every way we know.

use async_trait::async_trait;
use prometheus_core::events::Event;
use prometheus_core::problem::{Problem, Result};
use prometheus_core::secrets::InMemory;
use prometheus_phone::link::{Link, Reach};
use prometheus_phone::{Home, Phones};
use reqwest::{Client, RequestBuilder, Response, StatusCode};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A PC whose core only repeats what it was asked.
struct Pc(PathBuf);

#[async_trait]
impl Home for Pc {
    async fn call(&self, name: &str, args: Value) -> Result<Value> {
        if name == "fails" { Err(Problem::new("not_found")) } else { Ok(json!({ "asked": name, "with": args })) }
    }
    async fn export(&self, to: &Path) -> Result<usize> {
        std::fs::write(to, "everything")?;
        Ok(1)
    }
    fn file_of(&self, _: &str, path: &str) -> Result<PathBuf> {
        Ok(self.0.join(path))
    }
    async fn programs(&self) -> Result<bool> {
        Ok(true)
    }
    fn screen(&self, path: &str) -> Option<Vec<u8>> {
        match path {
            "index.html" => Some(b"<!doctype html>\n<html lang=\"en\">\n<meta charset=\"utf-8\" />\n</html>".to_vec()),
            "assets/a.js" => Some(b"1".to_vec()),
            _ => None,
        }
    }
}

/// A road that is always there, or never.
struct Road(bool);

#[async_trait]
impl Link for Road {
    async fn up(&self, port: u16, _: &(dyn Fn(Reach) + Send + Sync)) -> Reach {
        if self.0 { Reach::Ready { address: format!("http://localhost:{port}") } } else { Reach::Missing }
    }
    async fn down(&self) {}
}

struct Trial {
    phones: Arc<Phones>,
    keys: Arc<InMemory>,
    told: Arc<Mutex<Vec<Event>>>,
    address: String,
    web: Client,
    _files: tempfile::TempDir,
}

async fn begin(keys: Arc<InMemory>) -> Trial {
    let told = Arc::new(Mutex::new(vec![]));
    let (hears, files) = (told.clone(), tempfile::tempdir().unwrap());
    std::fs::write(files.path().join("Ça va.html"), "<script>1</script>").unwrap();
    let phones = Phones::new(keys.clone(), Arc::new(Road(true)), Arc::new(move |e| hears.lock().unwrap().push(e)));
    phones.open(Arc::new(Pc(files.path().into()))).unwrap();
    phones.ask(json!({ "ask": "set", "on": true })).await.unwrap();
    let address = loop {
        let state = phones.ask(json!({ "ask": "state" })).await.unwrap();
        if let Some(a) = state["reach"]["address"].as_str() {
            break a.to_string();
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    Trial { phones, keys, told, address, web: Client::builder().no_proxy().build().unwrap(), _files: files }
}

impl Trial {
    fn post(&self, path: &str, body: Value) -> RequestBuilder {
        self.web.post(format!("{}{path}", self.address)).header("origin", &self.address).json(&body)
    }
    fn get(&self, path: &str) -> RequestBuilder {
        self.web.get(format!("{}{path}", self.address))
    }
    /// The news of a phone, after the line that opens them.
    async fn news(&self, cookie: &str) -> reqwest::Response {
        let mut open = self.get("/api/events").header("cookie", cookie).send().await.unwrap();
        assert_eq!(open.chunk().await.unwrap().unwrap().as_ref(), b": open\n\n");
        open
    }
    async fn code(&self) -> String {
        let made = self.phones.ask(json!({ "ask": "add" })).await.unwrap();
        let url = made["url"].as_str().unwrap();
        assert!(made["path"].as_str().unwrap().starts_with("M0 0h1v1h-1z"));
        url.strip_prefix(&format!("{}/#pair=", self.address)).unwrap().to_string()
    }
    async fn try_code(&self, code: &str) -> Response {
        self.post("/api/pair", json!({ "code": code, "name": "Pixel 8" })).send().await.unwrap()
    }
    /// Adds a phone and returns the cookie it got.
    async fn pair(&self) -> String {
        let answer = self.try_code(&self.code().await).await;
        assert_eq!(answer.status(), 200);
        let set = answer.headers()["set-cookie"].to_str().unwrap().to_string();
        for rule in ["__Host-prometheus=", "; Secure", "; HttpOnly", "; SameSite=Strict", "; Path=/", "; Max-Age=34560000"] {
            assert!(set.contains(rule), "{set}");
        }
        set.split(';').next().unwrap().to_string()
    }
    async fn state(&self) -> Value {
        self.phones.ask(json!({ "ask": "state" })).await.unwrap()
    }
}

async fn status(r: RequestBuilder) -> StatusCode {
    r.send().await.unwrap().status()
}
async fn code(r: RequestBuilder) -> String {
    r.send().await.unwrap().json::<Value>().await.unwrap()["code"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn a_phone_that_was_added_comes_in() {
    let t = begin(Arc::default()).await;
    let cookie = t.pair().await;
    let answer: Value = t.post("/api/call/chats", json!({ "a": 1 })).header("cookie", format!("other=1; {cookie}")).send().await.unwrap().json().await.unwrap();
    assert_eq!(answer, json!({ "asked": "chats", "with": { "a": 1 } }));
    assert_eq!(code(t.post("/api/call/fails", json!({})).header("cookie", &cookie)).await, "not_found");
    assert_eq!(t.post("/api/programs", json!({})).header("cookie", &cookie).send().await.unwrap().text().await.unwrap(), "true");
    let state = t.state().await;
    assert_eq!(state["phones"][0]["name"], "Pixel 8");
    assert_eq!(state["adding"], false);
    assert!(t.told.lock().unwrap().iter().any(|e| matches!(e, Event::Phones)));
}

#[tokio::test]
async fn nobody_else_gets_past_the_screens() {
    let t = begin(Arc::default()).await;
    let cookie = t.pair().await;
    // the screens hold nothing of the person
    assert_eq!(status(t.get("/")).await, 200);
    assert_eq!(status(t.get("/assets/a.js")).await, 200);
    assert_eq!(status(t.get("/nothing")).await, 404);
    assert_eq!(status(t.get("/assets/../index.html")).await, 200, "the address is tidied before it is sent");
    assert_eq!(status(t.get("/assets/%2e%2e%2findex.html")).await, 404);
    let wrong = ["", "__Host-prometheus=", "__Host-prometheus=abc", "prometheus=1"].map(String::from);
    for bad in wrong.iter().chain([&cookie[..cookie.len() - 1].to_string(), &cookie.replace("__Host-", "")]) {
        for path in ["/api/call/chats", "/api/hello", "/api/leave", "/api/programs", "/api/preview"] {
            assert_eq!(status(t.post(path, json!({ "page": "" })).header("cookie", bad)).await, 401, "{path} with {bad}");
        }
        for path in ["/api/events", "/api/export", "/api/file?id=1&path=a", "/preview/1"] {
            assert_eq!(status(t.get(path).header("cookie", bad)).await, 401, "{path} with {bad}");
        }
    }
}

#[tokio::test]
async fn other_websites_and_the_public_internet_are_refused() {
    let t = begin(Arc::default()).await;
    let cookie = t.pair().await;
    let ask = || t.post("/api/call/chats", json!({})).header("cookie", &cookie);
    assert_eq!(status(ask()).await, 200);
    for (name, value) in [("tailscale-funnel-request", "?1"), ("host", "evil.example"), ("sec-fetch-site", "cross-site"), ("sec-fetch-site", "same-site"), ("sec-fetch-site", "none")] {
        assert_eq!(code(ask().header(name, value)).await, "phone_refused", "{name}: {value}");
    }
    let web = &t.web;
    let no_origin = web.post(format!("{}/api/call/chats", t.address)).header("cookie", &cookie).json(&json!({}));
    assert_eq!(status(no_origin).await, 403);
    for origin in ["https://evil.example", "null", ""] {
        let r = web.post(format!("{}/api/call/chats", t.address)).header("origin", origin).header("cookie", &cookie).json(&json!({}));
        assert_eq!(status(r).await, 403, "{origin}");
    }
    // another site must not even see that this one is here
    assert_eq!(status(t.get("/").header("host", "evil.example")).await, 403);
    assert_eq!(status(t.get("/api/export").header("cookie", &cookie).header("sec-fetch-site", "cross-site")).await, 403);
}

#[tokio::test]
async fn a_code_works_once_and_for_a_short_time() {
    let t = begin(Arc::default()).await;
    assert_eq!(t.try_code("").await.status(), 400);
    let first = t.code().await;
    let second = t.code().await;
    assert_eq!(t.try_code(&first).await.status(), 400, "a new code ends the one before");
    assert_eq!(t.try_code(&second).await.status(), 200);
    assert_eq!(t.try_code(&second).await.status(), 400);
    let third = t.code().await;
    for _ in 0..5 {
        assert_eq!(t.try_code("guess").await.status(), 400);
    }
    assert_eq!(t.try_code(&third).await.status(), 400, "too many guesses");
    let fourth = t.code().await;
    t.phones.ask(json!({ "ask": "cancel" })).await.unwrap();
    assert_eq!(t.try_code(&fourth).await.status(), 400);
    assert_eq!(t.state().await["phones"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn scanning_twice_does_not_add_the_phone_twice() {
    let t = begin(Arc::default()).await;
    let cookie = t.pair().await;
    let again = t.post("/api/pair", json!({ "code": t.code().await, "name": "Pixel 8" })).header("cookie", &cookie).send().await.unwrap();
    assert_eq!(again.status(), 200);
    assert!(again.headers().get("set-cookie").is_none());
    assert_eq!(t.state().await["phones"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_removed_phone_is_cut_off_at_once() {
    let t = begin(Arc::default()).await;
    let (cookie, other) = (t.pair().await, t.pair().await);
    let mut open = t.news(&cookie).await;
    let mut stays = t.news(&other).await;
    t.phones.heard(Event::Models);
    assert!(String::from_utf8_lossy(&open.chunk().await.unwrap().unwrap()).contains(r#"{"type":"models"}"#));
    let state = t.state().await;
    assert_eq!(state["phones"][0]["here"], true);
    t.phones.ask(json!({ "ask": "remove", "id": state["phones"][0]["id"] })).await.unwrap();
    assert!(open.chunk().await.unwrap().is_none(), "its news stop");
    assert_eq!(status(t.post("/api/call/chats", json!({})).header("cookie", &cookie)).await, 401);
    assert_eq!(status(t.post("/api/call/chats", json!({})).header("cookie", &other)).await, 200);
    // turning it all off cuts the rest
    t.phones.ask(json!({ "ask": "set", "on": false })).await.unwrap();
    while stays.chunk().await.unwrap().is_some() {}
    assert!(t.post("/api/call/chats", json!({})).header("cookie", &other).send().await.is_err());
    assert_eq!(t.state().await["reach"]["state"], "off");
    assert_eq!(t.phones.ask(json!({ "ask": "add" })).await.unwrap_err().code, "phone_unreachable");
}

#[tokio::test]
async fn a_phone_can_leave_by_itself() {
    let t = begin(Arc::default()).await;
    let cookie = t.pair().await;
    let answer = t.post("/api/leave", json!({})).header("cookie", &cookie).send().await.unwrap();
    assert!(answer.headers()["set-cookie"].to_str().unwrap().contains("Max-Age=0"));
    assert_eq!(status(t.post("/api/hello", json!({})).header("cookie", &cookie)).await, 401);
    assert_eq!(t.state().await["phones"], json!([]));
}

#[tokio::test]
async fn phones_are_still_known_after_a_restart() {
    let t = begin(Arc::default()).await;
    let cookie = t.pair().await;
    t.phones.close().await;
    let again = begin(t.keys.clone()).await;
    assert_ne!(again.address, t.address);
    assert_eq!(status(again.post("/api/hello", json!({})).header("cookie", &cookie)).await, 200);
}

#[tokio::test]
async fn files_are_only_ever_saved_never_opened() {
    let t = begin(Arc::default()).await;
    let cookie = t.pair().await;
    let answer = t.get("/api/file").query(&[("id", "1"), ("path", "Ça va.html")]).header("cookie", &cookie).send().await.unwrap();
    let head = answer.headers().clone();
    assert_eq!(head["content-type"], "application/octet-stream");
    assert_eq!(head["content-disposition"], "attachment; filename*=UTF-8''%C3%87a%20va.html");
    assert_eq!(head["content-security-policy"], "sandbox; default-src 'none'");
    assert_eq!(head["x-content-type-options"], "nosniff");
    assert_eq!(answer.text().await.unwrap(), "<script>1</script>");
    let all = t.get("/api/export").header("cookie", &cookie).send().await.unwrap();
    assert_eq!(all.text().await.unwrap(), "everything");
}

#[tokio::test]
async fn a_model_s_page_stays_sealed() {
    let t = begin(Arc::default()).await;
    let cookie = t.pair().await;
    let at: String = t.post("/api/preview", json!({ "page": "<p>hello</p>" })).header("cookie", &cookie).send().await.unwrap().json().await.unwrap();
    let page = t.get(&at).header("cookie", &cookie).send().await.unwrap();
    assert!(page.headers()["content-security-policy"].to_str().unwrap().starts_with("sandbox allow-scripts allow-forms; default-src 'none'"));
    let text = page.text().await.unwrap();
    assert!(text.find("delete window.RTCPeerConnection").unwrap() < text.find("<p>hello</p>").unwrap());
    let app = t.get("/").send().await.unwrap();
    assert!(app.headers()["content-security-policy"].to_str().unwrap().ends_with("frame-ancestors 'none'"));
}

#[tokio::test]
async fn screens_hear_what_changed_on_another_one() {
    let t = begin(Arc::default()).await;
    let (cookie, other) = (t.pair().await, t.pair().await);
    let mut news = t.news(&other).await;
    let mut own = t.news(&cookie).await;
    let elsewhere = || t.told.lock().unwrap().iter().filter(|e| matches!(e, Event::Elsewhere)).count();
    t.post("/api/call/chats", json!({})).header("cookie", &cookie).send().await.unwrap();
    assert_eq!(elsewhere(), 0, "only looking changes nothing");
    t.post("/api/call/change_chat", json!({})).header("cookie", &cookie).send().await.unwrap();
    assert_eq!(elsewhere(), 1);
    assert!(String::from_utf8_lossy(&news.chunk().await.unwrap().unwrap()).contains(r#"{"type":"elsewhere"}"#));
    // the phone that did it knows already, but hears what the PC does
    t.phones.heard(Event::Models);
    assert!(String::from_utf8_lossy(&own.chunk().await.unwrap().unwrap()).contains("models"));
    t.phones.called("set");
    assert!(String::from_utf8_lossy(&own.chunk().await.unwrap().unwrap()).contains("elsewhere"));
    assert_eq!(elsewhere(), 1, "the PC knows what it did itself");
}

#[tokio::test]
async fn says_why_a_phone_cannot_come() {
    let phones = Phones::new(Arc::new(InMemory::default()), Arc::new(Road(false)), Arc::new(|_| {}));
    phones.open(Arc::new(Pc(PathBuf::new()))).unwrap();
    assert_eq!(phones.ask(json!({ "ask": "state" })).await.unwrap()["on"], false, "off until the person turns it on");
    phones.ask(json!({ "ask": "set", "on": true })).await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(phones.ask(json!({ "ask": "state" })).await.unwrap()["reach"], json!({ "state": "missing" }));
    assert_eq!(phones.ask(json!({ "ask": "add" })).await.unwrap_err().code, "phone_unreachable");
    phones.close().await;
}

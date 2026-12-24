//! Tries to come in without permission, in every way we know.

use async_trait::async_trait;
use prometheus_core::events::Event;
use prometheus_core::problem::{Problem, Result};
use prometheus_core::secrets::{InMemory, Secrets};
use prometheus_line::{new_secret, Guest, State, Ticket, Ways};
use prometheus_phone::link::OldRoad;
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

/// A road of the kind that phones had before there was an app.
struct Road;

#[async_trait]
impl OldRoad for Road {
    async fn up(&self, port: u16) -> Option<String> {
        Some(format!("http://localhost:{port}"))
    }
    async fn down(&self) {}
}

struct Trial {
    phones: Arc<Phones>,
    keys: Arc<InMemory>,
    told: Arc<Mutex<Vec<Event>>>,
    _files: tempfile::TempDir,
}

async fn begin(keys: Arc<InMemory>) -> Trial {
    let told = Arc::new(Mutex::new(vec![]));
    let (hears, files) = (told.clone(), tempfile::tempdir().unwrap());
    std::fs::write(files.path().join("Ça va.html"), "<script>1</script>").unwrap();
    let phones = Phones::new(keys.clone(), Ways::Nearby, Arc::new(Road), Arc::new(move |e| hears.lock().unwrap().push(e)));
    phones.open(Arc::new(Pc(files.path().into()))).unwrap();
    phones.ask(json!({ "ask": "set", "on": true })).await.unwrap();
    let t = Trial { phones, keys, told, _files: files };
    while t.state().await["reach"]["state"] != "ready" {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    t
}

impl Trial {
    async fn state(&self) -> Value {
        self.phones.ask(json!({ "ask": "state" })).await.unwrap()
    }
    async fn ticket(&self) -> Ticket {
        let made = self.phones.ask(json!({ "ask": "add" })).await.unwrap();
        assert!(made["path"].as_str().unwrap().starts_with("M0 0h1v1h-1z"));
        let url = made["url"].as_str().unwrap();
        assert!(url.starts_with("https://github.com/Lino-Roumat/prometheus/releases/latest/download/Prometheus.apk#"));
        url.parse().unwrap()
    }
    /// A phone with the app, which was not added yet. It can call while a code is open.
    async fn phone(&self, secret: [u8; 32]) -> Phone {
        let app = Guest::open(&Ways::Nearby, &secret, 0).await.unwrap();
        app.go_to(Some(self.ticket().await.place)).await;
        Phone { address: format!("http://127.0.0.1:{}", app.port()), app: Some(app), cookie: String::new(), secret, web: Client::builder().no_proxy().build().unwrap() }
    }
    async fn added(&self) -> Phone {
        let mut phone = self.phone(new_secret()).await;
        phone.pair(&self.ticket().await.code).await;
        phone
    }
}

struct Phone {
    address: String,
    app: Option<Guest>,
    secret: [u8; 32],
    cookie: String,
    web: Client,
}

impl Phone {
    fn post(&self, path: &str, body: Value) -> RequestBuilder {
        self.with_key(self.web.post(format!("{}{path}", self.address)).header("origin", &self.address).json(&body))
    }
    fn get(&self, path: &str) -> RequestBuilder {
        self.with_key(self.web.get(format!("{}{path}", self.address)))
    }
    fn with_key(&self, r: RequestBuilder) -> RequestBuilder {
        if self.cookie.is_empty() { r } else { r.header("cookie", format!("other=1; {}", self.cookie)) }
    }
    /// The same phone with another key, or none.
    fn holding(&self, cookie: &str) -> Phone {
        Phone { address: self.address.clone(), app: None, secret: self.secret, cookie: cookie.into(), web: self.web.clone() }
    }
    /// Its news, after the line that opens them.
    async fn news(&self) -> Response {
        let mut open = self.get("/api/events").send().await.unwrap();
        assert_eq!(open.chunk().await.unwrap().unwrap().as_ref(), b": open\n\n");
        open
    }
    async fn try_code(&self, code: &str) -> Response {
        self.post("/api/pair", json!({ "code": code, "name": "Pixel 8" })).send().await.unwrap()
    }
    /// Shows the code and keeps the key it gets.
    async fn pair(&mut self, code: &str) {
        let answer = self.try_code(code).await;
        assert_eq!(answer.status(), 200);
        let set = answer.headers()["set-cookie"].to_str().unwrap().to_string();
        // what Android shows pages with would throw a secure one away, because the address is on the phone itself
        assert!(set.starts_with("prometheus=") && !set.contains("Secure"), "{set}");
        for rule in ["; HttpOnly", "; SameSite=Strict", "; Path=/", "; Max-Age=34560000"] {
            assert!(set.contains(rule), "{set}");
        }
        self.cookie = set.split(';').next().unwrap().to_string();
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
    let phone = t.added().await;
    let answer: Value = phone.post("/api/call/chats", json!({ "a": 1 })).send().await.unwrap().json().await.unwrap();
    assert_eq!(answer, json!({ "asked": "chats", "with": { "a": 1 } }));
    assert_eq!(code(phone.post("/api/call/fails", json!({}))).await, "not_found");
    assert_eq!(phone.post("/api/programs", json!({})).send().await.unwrap().text().await.unwrap(), "true");
    let state = t.state().await;
    assert_eq!(state["phones"][0]["name"], "Pixel 8");
    assert_eq!(state["adding"], false);
    assert!(t.told.lock().unwrap().iter().any(|e| matches!(e, Event::Phones)));
}

#[tokio::test]
async fn a_stranger_gets_nothing_at_all() {
    let t = begin(Arc::default()).await;
    let stranger = t.phone(new_secret()).await;
    // while the person is adding a phone, anyone could be the new one: they see the empty screens
    assert_eq!(status(stranger.get("/")).await, 200);
    assert_eq!(status(stranger.post("/api/hello", json!({}))).await, 401);
    let phone = t.added().await;
    // now the code was used
    assert_eq!(code(stranger.get("/")).await, "phone_unknown");
    assert_eq!(stranger.app.as_ref().unwrap().state(), State::Unknown);
    assert_eq!(status(phone.get("/")).await, 200);
}

#[tokio::test]
async fn nobody_else_gets_past_the_screens() {
    let t = begin(Arc::default()).await;
    let phone = t.added().await;
    let _open = t.ticket().await;
    let other = t.phone(new_secret()).await;
    // the screens hold nothing of the person
    assert_eq!(status(other.get("/")).await, 200);
    assert_eq!(status(other.get("/assets/a.js")).await, 200);
    assert_eq!(status(other.get("/nothing")).await, 404);
    assert_eq!(status(other.get("/assets/../index.html")).await, 200, "the address is tidied before it is sent");
    assert_eq!(status(other.get("/assets/%2e%2e%2findex.html")).await, 404);
    let key = &phone.cookie;
    let wrong = ["", "prometheus=", "prometheus=abc", "other=1", &key[..key.len() - 1], &format!("__Host-{key}")].map(|k| phone.holding(k));
    // the key of one phone is worth nothing on another
    for bad in wrong.iter().chain([&other.holding(key)]) {
        for path in ["/api/call/chats", "/api/hello", "/api/leave", "/api/programs", "/api/preview"] {
            assert_eq!(status(bad.post(path, json!({ "page": "" }))).await, 401, "{path} with {}", bad.cookie);
        }
        for path in ["/api/events", "/api/export", "/api/file?id=1&path=a", "/preview/1"] {
            assert_eq!(status(bad.get(path)).await, 401, "{path} with {}", bad.cookie);
        }
    }
}

#[tokio::test]
async fn other_websites_on_the_phone_are_refused() {
    let t = begin(Arc::default()).await;
    let phone = t.added().await;
    let ask = || phone.post("/api/call/chats", json!({}));
    assert_eq!(status(ask()).await, 200);
    for (name, value) in [("host", "evil.example"), ("host", "evil.example:80"), ("host", "127.0.0.1:evil"), ("sec-fetch-site", "cross-site"), ("sec-fetch-site", "same-site"), ("sec-fetch-site", "none")] {
        assert_eq!(code(ask().header(name, value)).await, "phone_refused", "{name}: {value}");
    }
    let bare = || phone.with_key(phone.web.post(format!("{}/api/call/chats", phone.address)).json(&json!({})));
    assert_eq!(status(bare()).await, 403);
    for origin in ["https://evil.example", "null", "", "http://127.0.0.1:1"] {
        assert_eq!(status(bare().header("origin", origin)).await, 403, "{origin}");
    }
    // another site must not even see that this one is here
    assert_eq!(status(phone.get("/").header("host", "evil.example")).await, 403);
    assert_eq!(status(phone.get("/api/export").header("sec-fetch-site", "cross-site")).await, 403);
}

#[tokio::test]
async fn a_code_works_once_and_for_a_short_time() {
    let t = begin(Arc::default()).await;
    let phone = t.phone(new_secret()).await;
    assert_eq!(phone.try_code("").await.status(), 400);
    let first = t.ticket().await.code;
    let second = t.ticket().await.code;
    assert_eq!(phone.try_code(&first).await.status(), 400, "a new code ends the one before");
    assert_eq!(phone.try_code(&second).await.status(), 200);
    assert_eq!(phone.try_code(&second).await.status(), 400);
    let third = t.ticket().await.code;
    for _ in 0..5 {
        assert_eq!(phone.try_code("guess").await.status(), 400);
    }
    assert_eq!(phone.try_code(&third).await.status(), 400, "too many guesses");
    let fourth = t.ticket().await.code;
    t.phones.ask(json!({ "ask": "cancel" })).await.unwrap();
    assert_eq!(phone.try_code(&fourth).await.status(), 400);
    assert_eq!(t.state().await["phones"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn scanning_twice_does_not_add_the_phone_twice() {
    let t = begin(Arc::default()).await;
    let mut phone = t.added().await;
    let again = phone.try_code(&t.ticket().await.code).await;
    assert_eq!(again.status(), 200);
    assert!(again.headers().get("set-cookie").is_none());
    // also when it lost its key, which then ends
    let old = phone.holding(&phone.cookie);
    phone.cookie.clear();
    phone.pair(&t.ticket().await.code).await;
    assert_eq!(t.state().await["phones"].as_array().unwrap().len(), 1);
    assert_eq!(status(phone.post("/api/hello", json!({}))).await, 200);
    assert_eq!(status(old.post("/api/hello", json!({}))).await, 401);
}

#[tokio::test]
async fn a_removed_phone_is_cut_off_at_once() {
    let t = begin(Arc::default()).await;
    let (phone, other) = (t.added().await, t.added().await);
    let mut open = phone.news().await;
    let mut stays = other.news().await;
    t.phones.heard(Event::Models);
    assert!(String::from_utf8_lossy(&open.chunk().await.unwrap().unwrap()).contains(r#"{"type":"models"}"#));
    let state = t.state().await;
    assert_eq!(state["phones"][0]["here"], true);
    t.phones.ask(json!({ "ask": "remove", "id": state["phones"][0]["id"] })).await.unwrap();
    while let Ok(Some(_)) = open.chunk().await {}
    assert_eq!(code(phone.post("/api/call/chats", json!({}))).await, "phone_unknown");
    assert_eq!(status(other.post("/api/call/chats", json!({}))).await, 200);
    // turning it all off cuts the rest, which are still known when it is on again
    t.phones.ask(json!({ "ask": "set", "on": false })).await.unwrap();
    while let Ok(Some(_)) = stays.chunk().await {}
    assert_eq!(t.state().await["reach"]["state"], "off");
    assert_eq!(t.phones.ask(json!({ "ask": "add" })).await.unwrap_err().code, "phone_unreachable");
    let gone = tokio::time::timeout(Duration::from_millis(500), other.post("/api/call/chats", json!({})).send()).await;
    assert!(gone.is_err(), "nobody answers");
    assert_eq!(other.app.as_ref().unwrap().state(), State::Away);
}

#[tokio::test]
async fn a_phone_can_leave_by_itself() {
    let t = begin(Arc::default()).await;
    let phone = t.added().await;
    let answer = phone.post("/api/leave", json!({})).send().await.unwrap();
    assert!(answer.headers()["set-cookie"].to_str().unwrap().contains("Max-Age=0"));
    assert_eq!(status(phone.post("/api/hello", json!({}))).await, 401);
    assert_eq!(t.state().await["phones"], json!([]));
}

#[tokio::test]
async fn phones_are_still_known_after_a_restart() {
    let t = begin(Arc::default()).await;
    let phone = t.added().await;
    let place = t.ticket().await.place;
    t.phones.close().await;
    let again = begin(t.keys.clone()).await;
    let new = again.ticket().await.place;
    assert_eq!(place.name(), new.name());
    phone.app.as_ref().unwrap().go_to(Some(new)).await;
    assert_eq!(status(phone.post("/api/hello", json!({}))).await, 200);
}

/// Phones that were added in 1.6.0, before there was an app.
#[tokio::test]
async fn a_phone_without_the_app_still_comes_in_on_its_old_road() {
    let keys: Arc<InMemory> = Arc::default();
    // the fingerprint of "key"
    keys.set("phones", r#"{"on":true,"awake":true,"running":true,"phones":[{"id":"abcdefgh","name":"Pixel 8","since":1,"mark":"LHDhK3oGRvkiefQnx7OOczTY5Tic_xZ6HcMOc_gmtoM"}]}"#).unwrap();
    let t = begin(keys).await;
    let address = loop {
        if let Some(a) = t.phones.old_address() {
            break a;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    let mut phone = Phone { address, app: None, secret: new_secret(), cookie: "__Host-prometheus=key".into(), web: Client::builder().no_proxy().build().unwrap() };
    assert_eq!(status(phone.post("/api/hello", json!({}))).await, 200);
    for (name, value) in [("tailscale-funnel-request", "?1"), ("host", "evil.example"), ("host", "127.0.0.1:80"), ("sec-fetch-site", "cross-site")] {
        assert_eq!(code(phone.post("/api/hello", json!({})).header(name, value)).await, "phone_refused", "{name}: {value}");
    }
    // no phone can be added this way any more, and its key opens nothing on the new one
    let ticket = t.ticket().await;
    assert_eq!(code(phone.holding("").post("/api/pair", json!({ "code": ticket.code, "name": "x" }))).await, "phone_code");
    assert_eq!(status(t.phone(new_secret()).await.holding("prometheus=key").post("/api/hello", json!({}))).await, 401);
    // and the road goes away with the last phone that needs it
    t.phones.ask(json!({ "ask": "remove", "id": "abcdefgh" })).await.unwrap();
    while t.phones.old_address().is_some() {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    phone.cookie.clear();
    assert!(phone.get("/").send().await.is_err());
}

#[tokio::test]
async fn files_are_only_ever_saved_never_opened() {
    let t = begin(Arc::default()).await;
    let phone = t.added().await;
    let answer = phone.get("/api/file").query(&[("id", "1"), ("path", "Ça va.html")]).send().await.unwrap();
    let head = answer.headers().clone();
    assert_eq!(head["content-type"], "application/octet-stream");
    assert_eq!(head["content-disposition"], "attachment; filename*=UTF-8''%C3%87a%20va.html");
    assert_eq!(head["content-security-policy"], "sandbox; default-src 'none'");
    assert_eq!(head["x-content-type-options"], "nosniff");
    assert_eq!(answer.text().await.unwrap(), "<script>1</script>");
    let all = phone.get("/api/export").send().await.unwrap();
    assert_eq!(all.text().await.unwrap(), "everything");
}

#[tokio::test]
async fn a_model_s_page_stays_sealed() {
    let t = begin(Arc::default()).await;
    let phone = t.added().await;
    let at: String = phone.post("/api/preview", json!({ "page": "<p>hello</p>" })).send().await.unwrap().json().await.unwrap();
    let page = phone.get(&at).send().await.unwrap();
    assert!(page.headers()["content-security-policy"].to_str().unwrap().starts_with("sandbox allow-scripts allow-forms; default-src 'none'"));
    let text = page.text().await.unwrap();
    assert!(text.find("delete window.RTCPeerConnection").unwrap() < text.find("<p>hello</p>").unwrap());
    let app = phone.get("/").send().await.unwrap();
    assert!(app.headers()["content-security-policy"].to_str().unwrap().ends_with("frame-ancestors 'none'"));
}

#[tokio::test]
async fn screens_hear_what_changed_on_another_one() {
    let t = begin(Arc::default()).await;
    let (phone, other) = (t.added().await, t.added().await);
    let mut news = other.news().await;
    let mut own = phone.news().await;
    let elsewhere = || t.told.lock().unwrap().iter().filter(|e| matches!(e, Event::Elsewhere)).count();
    phone.post("/api/call/chats", json!({})).send().await.unwrap();
    assert_eq!(elsewhere(), 0, "only looking changes nothing");
    phone.post("/api/call/change_chat", json!({})).send().await.unwrap();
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
async fn is_off_until_the_person_turns_it_on() {
    let phones = Phones::new(Arc::new(InMemory::default()), Ways::Nearby, Arc::new(Road), Arc::new(|_| {}));
    phones.open(Arc::new(Pc(PathBuf::new()))).unwrap();
    let state = phones.ask(json!({ "ask": "state" })).await.unwrap();
    assert_eq!((&state["on"], &state["reach"]["state"]), (&json!(false), &json!("off")));
    assert_eq!(phones.ask(json!({ "ask": "add" })).await.unwrap_err().code, "phone_unreachable");
}

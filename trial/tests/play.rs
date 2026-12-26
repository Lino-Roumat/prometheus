//! What the agent made, opened by the person with Play.

mod common;
use common::*;
use prometheus_core::agent::apps::Shows;
use prometheus_core::events::Event;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

struct Work {
    t: Trial,
    project: String,
    _folder: tempfile::TempDir,
    at: PathBuf,
}

/// A server on a port nobody uses. Without the fence it has to notice itself that it was ended.
fn server() -> (u16, String) {
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    (port, format!("const p = process.ppid; setInterval(() => {{ try {{ process.kill(p, 0) }} catch {{ process.exit() }} }}, 50); require('http').createServer((q, r) => r.end('tides')).listen({port}, '127.0.0.1')"))
}

fn up(port: u16) -> bool {
    std::net::TcpStream::connect(("127.0.0.1", port)).is_ok()
}

impl Work {
    async fn new(files: &[(&str, &str)]) -> Work {
        let t = Trial::new(&["strata"]).await;
        let folder = tempfile::tempdir().unwrap();
        let at = folder.path().join("boat");
        for (path, text) in files {
            fs::create_dir_all(at.join(path).parent().unwrap()).unwrap();
            fs::write(at.join(path), text).unwrap();
        }
        let project = t.call("save_project", json!({ "name": "Boat" })).await["id"].as_str().unwrap().to_string();
        t.app.set_folder(&project, &at).unwrap();
        Work { t, project, _folder: folder, at }
    }

    /// Lets the pretend model offer this. Returns the step.
    async fn offer(&self, app: Value) -> Value {
        let words = format!("Use: show_app {app}");
        let v = self.t.call("ask", json!({ "projectId": self.project, "text": words, "model": QWEN, "effort": "off" })).await;
        self.t.done(v["chat"]["id"].as_str().unwrap()).await["steps"][0].clone()
    }

    async fn play(&self, step: &Value) -> Result<Option<Shows>, String> {
        self.t.app.play(step["id"].as_str().unwrap()).await.map(|o| o.map(|o| o.shows)).map_err(|p| p.code)
    }

    /// What became of an app, for a screen that begins now.
    async fn now(&self, step: &Value) -> Value {
        self.t.call("start", json!({})).await["apps"][step["id"].as_str().unwrap()].clone()
    }

    /// What the screen was told about an app, in order.
    fn told(&self, step: &Value) -> Vec<String> {
        let all = self.t.events.lock().unwrap();
        all.iter().filter_map(|e| match e { Event::App { step: s, now, .. } if step["id"] == **s => Some(format!("{now:?}")), _ => None }).collect()
    }
}

#[tokio::test]
async fn a_page_opens_and_closes() {
    let w = Work::new(&[("web/index.html", "<h1>Boat</h1>"), ("notes.txt", "")]).await;
    let step = w.offer(json!({ "name": "Boat race", "page": "web/index.html" })).await;
    assert_eq!((&step["state"], &step["shown"]["page"], &step["shown"]["internet"]), (&json!("done"), &json!("web/index.html"), &json!(false)));
    assert!(w.told(&step).is_empty(), "nothing opens before the person says so");
    let root = w.at.canonicalize().unwrap();
    assert_eq!(w.play(&step).await.unwrap(), Some(Shows::Files { root, page: "web/index.html".into() }));
    assert_eq!(w.now(&step).await, json!({ "now": "open", "trouble": null }));
    w.t.call("close_app", json!({ "id": step["id"] })).await;
    assert_eq!((w.now(&step).await, w.told(&step)), (Value::Null, vec!["Open".to_string(), "Closed".into()]));

    let all = w.t.call("apps", json!({ "id": w.project })).await;
    assert_eq!((all.as_array().unwrap().len(), &all[0]["step"]["id"]), (1, &step["id"]));
    fs::remove_file(w.at.join("web/index.html")).unwrap();
    assert_eq!(w.play(&step).await.unwrap_err(), "app_gone");
    // another tool's step opens nothing
    assert_eq!(w.t.app.play("nothing").await.unwrap_err().code, "app_gone");
}

#[tokio::test]
async fn what_is_open_closes_with_its_project() {
    let w = Work::new(&[("index.html", "<h1>Boat</h1>")]).await;
    let step = w.offer(json!({ "name": "Boat race", "page": "index.html" })).await;
    // another project with the same folder keeps the folder in use
    let other = w.t.call("save_project", json!({ "name": "Same boat" })).await["id"].clone();
    w.t.app.set_folder(other.as_str().unwrap(), &w.at).unwrap();
    w.play(&step).await.unwrap();
    w.t.call("delete_project", json!({ "id": w.project })).await;
    assert_eq!(w.told(&step).last().unwrap(), "Closed");
    assert!(w.at.join("index.html").exists());
}

#[tokio::test]
async fn only_what_belongs_to_the_project_can_be_offered() {
    let w = Work::new(&[("index.html", "<script src='https://cdn.example.com/a.js'></script>"), ("game.js", "")]).await;
    fs::write(w.at.join("../away.html"), "").unwrap();
    for no in [
        json!({ "name": "x", "page": "../away.html" }),
        json!({ "name": "x", "page": "missing.html" }),
        json!({ "name": "x", "page": "game.js" }),
        json!({ "name": "x", "page": "https://example.com" }),
        json!({ "name": "x", "page": "http://example.com:80", "command": "node game.js" }),
        json!({ "name": "x", "page": "index.html", "command": "node game.js" }),
        json!({ "name": "x", "command": "node game.js", "folder": ".." }),
        json!({ "name": "x", "command": "rm -rf src; node game.js" }),
        json!({ "name": "x" }),
    ] {
        assert_eq!(w.offer(no.clone()).await["state"], "failed", "{no}");
    }
    let online = w.offer(json!({ "name": "Sea", "page": "index.html" })).await;
    assert_eq!(online["shown"]["internet"], true, "it loads something from there, so the person is told");
}

#[tokio::test]
async fn a_server_runs_until_it_is_closed() {
    let (port, code) = server();
    let w = Work::new(&[("server.js", &code)]).await;
    let step = w.offer(json!({ "name": "Tides", "command": "node server.js", "page": format!("http://localhost:{port}/now") })).await;
    assert!(!up(port), "offering it starts nothing");
    let shows = Shows::Server { port, way: "/now".into() };
    assert_eq!(w.play(&step).await.unwrap(), Some(shows.clone()));
    assert!(up(port));
    assert_eq!(w.play(&step).await.unwrap(), Some(shows.clone()), "pressed again, its window comes to the front");
    // the same app offered again takes its place
    let again = w.offer(json!({ "name": "Tides", "command": "node server.js", "page": format!("http://127.0.0.1:{port}/now") })).await;
    assert!(up(port), "it goes on after another answer");
    assert_eq!(w.play(&again).await.unwrap(), Some(shows));
    assert_eq!((w.told(&step), w.told(&again)), (vec!["Starting".to_string(), "Open".into(), "Closed".into()], vec!["Starting".to_string(), "Open".into()]));
    let other = w.offer(json!({ "name": "Other tides", "command": "node server.js", "page": format!("http://localhost:{port}") })).await;
    assert_eq!(w.play(&other).await.unwrap_err(), "port_taken");
    assert_eq!(w.now(&other).await, Value::Null);
    assert_eq!(w.t.call("apps", json!({ "id": w.project })).await.as_array().unwrap().len(), 2, "each app once, as it was offered last");
    w.t.app.close().await;
    // closing Prometheus closes it
    wait_for("its end", async || !up(port)).await;
}

#[tokio::test]
async fn an_app_that_breaks_says_why() {
    let w = Work::new(&[("game.js", "throw new Error('no wind')"), ("long.js", "console.log('sailing'); setTimeout(() => {}, 60000)")]).await;
    let step = w.offer(json!({ "name": "Race", "command": "node game.js" })).await;
    w.play(&step).await.unwrap();
    wait_for("its end", async || w.now(&step).await["now"] == "closed").await;
    let now = w.now(&step).await;
    assert!(now["trouble"].as_str().unwrap().contains("no wind"), "{now}");
    w.t.call("close_app", json!({ "id": step["id"] })).await;
    assert_eq!(w.now(&step).await, Value::Null, "and it is forgotten once it was dealt with");

    // one with a window of its own is simply closed
    let fine = w.offer(json!({ "name": "Sail", "command": "node long.js" })).await;
    assert_eq!(w.play(&fine).await.unwrap(), Some(Shows::Own));
    assert_eq!(w.now(&fine).await["now"], "open");
    w.t.call("close_app", json!({ "id": fine["id"] })).await;
    // the end the person wanted is no trouble, also a moment later
    wait_for("its end", async || w.now(&fine).await == Value::Null).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(w.now(&fine).await, Value::Null);
}

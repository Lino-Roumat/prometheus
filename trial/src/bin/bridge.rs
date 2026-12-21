//! Serves the built interface with the real core behind it and pretend model apps behind that.
//! Usage: bridge <folder with the interface> <apps to open, separated by commas>. Prints its address.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::sse::{Event as Sse, KeepAlive, Sse as Stream};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::StreamExt;
use prometheus_core::events::Event;
use prometheus_core::{problem::Problem, secrets::InMemory, App, Config};
use prometheus_trial::sim::World;
use serde_json::{json, Value};
use std::convert::Infallible;
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;
use tokio_stream::wrappers::BroadcastStream;

struct Bridge {
    app: App,
    world: World,
    events: broadcast::Sender<Event>,
    /// What the screen asked the computer to do, for the tests to look at.
    shell: Mutex<Vec<Value>>,
}

#[tokio::main]
async fn main() {
    let mut args = std::env::args().skip(1);
    let dist = args.next().expect("the interface's folder");
    let apps = args.next().unwrap_or_default();
    let world = World::new(&apps.split(',').collect::<Vec<_>>()).await;
    let (events, _) = broadcast::channel(4096);
    let folder = tempfile::tempdir().unwrap();
    let send = events.clone();
    let config = Config {
        folder: folder.path().into(),
        secrets: Arc::new(InMemory::default()),
        addresses: world.addresses.clone(),
        tell: Arc::new(move |e| drop(send.send(e))),
    };
    let bridge = Arc::new(Bridge { app: App::open(config).unwrap(), world, events, shell: Mutex::default() });
    let routes = Router::new()
        .route("/api/call/{name}", post(call))
        .route("/api/shell/{name}", post(shell).get(shell_log))
        .route("/api/events", get(listen))
        .route("/{*path}", get(file))
        .route("/", get(|s| file(s, Path("index.html".into()))))
        .with_state((bridge, Arc::new(dist)));
    let on = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    println!("http://{}", on.local_addr().unwrap());
    axum::serve(on, routes).await.unwrap();
}

type Shared = State<(Arc<Bridge>, Arc<String>)>;

fn reply(r: Result<Value, Problem>) -> Response {
    match r {
        Ok(v) => Json(v).into_response(),
        Err(p) => (StatusCode::BAD_REQUEST, Json(p)).into_response(),
    }
}

async fn call(State((b, _)): Shared, Path(name): Path<String>, Json(mut args): Json<Value>) -> Response {
    // the pretend service answers in place of the real ones
    if name == "connect" && args["url"].as_str().is_some_and(|u| u.starts_with("https://")) {
        args["url"] = json!(format!("{}/v1", b.world.online));
    }
    reply(b.app.call(&name, args).await)
}

async fn shell(State((b, _)): Shared, Path(name): Path<String>, Json(args): Json<Value>) -> Response {
    b.shell.lock().unwrap().push(json!({ "name": name, "args": args }));
    if name == "export" {
        let to = tempfile::tempdir().unwrap();
        return reply(b.app.export(&to.path().join("all.zip")).await.map(|n| json!(n)));
    }
    reply(Ok(Value::Null))
}

async fn shell_log(State((b, _)): Shared) -> Json<Value> {
    Json(json!(*b.shell.lock().unwrap()))
}

async fn listen(State((b, _)): Shared) -> Stream<impl futures_util::Stream<Item = Result<Sse, Infallible>>> {
    let events = BroadcastStream::new(b.events.subscribe()).filter_map(|e| async { Some(Ok(Sse::default().json_data(e.ok()?).ok()?)) });
    Stream::new(events).keep_alive(KeepAlive::default())
}

async fn file(State((_, dist)): Shared, Path(path): Path<String>) -> Response {
    let kind = match path.rsplit('.').next() {
        Some("html") => "text/html",
        Some("js" | "mjs") => "text/javascript",
        Some("css") => "text/css",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    };
    match std::fs::read(format!("{dist}/{path}")) {
        Ok(data) if !path.contains("..") => ([("content-type", kind)], data).into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

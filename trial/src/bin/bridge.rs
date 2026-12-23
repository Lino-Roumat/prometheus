//! Serves the built interface with the real core behind it and pretend model apps behind that.
//! Usage: bridge <folder with the interface> <apps to open, separated by commas>. Prints its address.
//! "github" among the apps opens the pretend GitHub, where no repository was chosen yet.
//! "phone" among the apps begins with the private road to phones ready. Without it, the person first has to
//! install it and allow it, which they do as soon as its pages are opened.
//! "tool" among the apps gives the models a pretend tool, "closed" begins with running programs turned off.

use async_trait::async_trait;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::StatusCode;
use axum::response::sse::{Event as Sse, KeepAlive, Sse as Stream};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::StreamExt;
use prometheus_core::events::Event;
use prometheus_core::preview::{self, Previews};
use prometheus_core::{problem::Problem, secrets::InMemory, App, Config};
use prometheus_phone::link::{Link, Reach};
use prometheus_phone::{Home, Phones};
use prometheus_trial::sim::{LookUp, Said, Unfenced, World};
use serde_json::{json, Value};
use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;
use tokio_stream::wrappers::BroadcastStream;

struct Bridge {
    app: App,
    world: World,
    events: broadcast::Sender<Event>,
    /// What the screen asked the computer to do, for the tests to look at.
    shell: Mutex<Vec<Value>>,
    fence: Arc<Unfenced>,
    previews: Previews,
    /// The folder the person always chooses.
    boat: PathBuf,
    /// Pages run under an address of their own, as in the installed app.
    preview_address: String,
    dist: String,
    phones: Arc<Phones>,
    road: Arc<Road>,
}

/// A pretend Tailscale, which is not there, not allowed yet, or ready.
struct Road(Mutex<Reach>);
const ALLOW: &str = "https://login.tailscale.com/f/serve?node=trial";

#[async_trait]
impl Link for Road {
    async fn up(&self, port: u16, _: &(dyn Fn(Reach) + Send + Sync)) -> Reach {
        match self.0.lock().unwrap().clone() {
            Reach::Ready { .. } => Reach::Ready { address: format!("http://localhost:{port}") },
            other => other,
        }
    }
    async fn down(&self) {}
}

/// The same bridge, as the phones see it.
struct ForPhones(Arc<Bridge>);

#[async_trait]
impl Home for ForPhones {
    async fn call(&self, name: &str, args: Value) -> Result<Value, Problem> {
        self.0.call(name, args).await
    }
    async fn export(&self, to: &std::path::Path) -> Result<usize, Problem> {
        self.0.app.export(to).await
    }
    fn file_of(&self, message: &str, path: &str) -> Result<PathBuf, Problem> {
        self.0.app.file_of(message, path)
    }
    async fn programs(&self) -> Result<bool, Problem> {
        Ok(self.0.fence.on.load(Relaxed))
    }
    fn screen(&self, path: &str) -> Option<Vec<u8>> {
        std::fs::read(format!("{}/{path}", self.0.dist)).ok()
    }
}

impl Bridge {
    /// The person does what a page of GitHub asks: they type the code, and choose repositories.
    async fn visit(&self, url: &str) {
        if url.starts_with("https://tailscale.com/download") {
            *self.road.0.lock().unwrap() = Reach::Allow { url: ALLOW.into() };
        }
        if url == ALLOW {
            *self.road.0.lock().unwrap() = Reach::Ready { address: String::new() };
        }
        let Some(github) = &self.world.github else { return };
        if url.ends_with("/login/device") {
            tokio::time::sleep(std::time::Duration::from_millis(600)).await;
            github.now.lock().unwrap().said = Said::Yes;
        }
        if url.ends_with("/installations/new") {
            github.now.lock().unwrap().installed = true;
        }
    }

    async fn call(&self, name: &str, mut args: Value) -> Result<Value, Problem> {
        // the pretend service answers in place of the real ones
        if name == "connect" && args["url"].as_str().is_some_and(|u| u.starts_with("https://")) {
            args["url"] = json!(format!("{}/v1", self.world.online));
        }
        self.app.call(name, args).await
    }
}

#[tokio::main]
async fn main() {
    let mut args = std::env::args().skip(1);
    let dist = args.next().expect("the interface's folder");
    let apps = args.next().unwrap_or_default();
    let world = World::new(&apps.split(',').collect::<Vec<_>>()).await;
    if let Some(github) = &world.github {
        github.now.lock().unwrap().installed = false;
    }
    let (events, _) = broadcast::channel(4096);
    let folder = tempfile::tempdir().unwrap();
    let send = events.clone();
    let secrets = Arc::new(InMemory::default());
    let road = Arc::new(Road(Mutex::new(if apps.contains("phone") { Reach::Ready { address: String::new() } } else { Reach::Missing })));
    let phones = Phones::new(secrets.clone(), road.clone(), Arc::new(move |e| drop(send.send(e))));
    let hears = phones.clone();
    let fence = Arc::new(Unfenced { on: (!apps.contains("closed")).into() });
    let config = Config {
        folder: folder.path().into(),
        secrets,
        addresses: world.addresses.clone(),
        tell: Arc::new(move |e| hears.heard(e)),
        tools: if apps.contains("tool") { vec![Arc::new(LookUp::default())] } else { vec![] },
        runner: Some(fence.clone()),
    };
    let boat = tempfile::tempdir().unwrap().keep().join("Boat");
    make_boat(&boat);
    let pages = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let bridge = Arc::new(Bridge {
        app: App::open(config).unwrap(),
        world,
        events,
        shell: Mutex::default(),
        fence,
        previews: Previews::default(),
        boat,
        preview_address: format!("http://preview.localhost:{}", pages.local_addr().unwrap().port()),
        dist,
        phones: phones.clone(),
        road,
    });
    phones.open(Arc::new(ForPhones(bridge.clone()))).unwrap();
    let page_routes = Router::new().route("/{id}", get(page)).with_state(bridge.clone());
    tokio::spawn(async move { axum::serve(pages, page_routes).await.unwrap() });
    let routes = Router::new()
        .route("/api/call/{name}", post(call))
        .route("/api/shell/{name}", post(shell).get(shell_log))
        .route("/api/events", get(listen))
        .route("/{*path}", get(file))
        .route("/", get(|s| file(s, Path("index.html".into()))))
        .layer(DefaultBodyLimit::disable())
        .with_state(bridge);
    let on = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    println!("http://{}", on.local_addr().unwrap());
    axum::serve(on, routes).await.unwrap();
}

/// A small project for the coding agent.
fn make_boat(at: &std::path::Path) {
    std::fs::create_dir_all(at.join("src")).unwrap();
    for (name, text) in [
        ("README.md", "# Boat\n\nA small boat.\n"),
        ("src/sail.js", "export const height = 4\nexport const width = 2\n\nexport function area() {\n  return height * width\n}\n"),
        ("src/old.js", "export const oars = 2\n"),
        ("src/older.js", "export const paddle = 1\n"),
        (".env", "KEY=abcdefgh12345\n"),
    ] {
        std::fs::write(at.join(name), text).unwrap();
    }
}

type Shared = State<Arc<Bridge>>;

fn reply(r: Result<Value, Problem>) -> Response {
    match r {
        Ok(v) => Json(v).into_response(),
        Err(p) => (StatusCode::BAD_REQUEST, Json(p)).into_response(),
    }
}

async fn call(State(b): Shared, Path(name): Path<String>, Json(args): Json<Value>) -> Response {
    let answer = b.call(&name, args).await;
    if answer.is_ok() {
        b.phones.called(&name);
    }
    reply(answer)
}

async fn shell(State(b): Shared, Path(name): Path<String>, Json(args): Json<Value>) -> Response {
    b.shell.lock().unwrap().push(json!({ "name": name, "args": args }));
    if name == "export" {
        let to = tempfile::tempdir().unwrap();
        return reply(b.app.export(&to.path().join("all.zip")).await.map(|n| json!(n)));
    }
    match name.as_str() {
        "choose_folder" => reply(b.app.set_folder(args["id"].as_str().unwrap(), &b.boat)),
        "download_repo" => reply(b.app.download_repo(args["id"].as_str().unwrap(), args["repo"].as_str().unwrap(), &b.boat.parent().unwrap().join("GitHub")).await),
        "open_link" => {
            b.visit(args["url"].as_str().unwrap()).await;
            reply(Ok(Value::Null))
        }
        "open_file" => reply(b.app.file_of(args["id"].as_str().unwrap(), args["path"].as_str().unwrap()).map(|_| Value::Null)),
        "phones" => reply(b.phones.ask(args["what"].clone()).await),
        "programs" => {
            if let Some(on) = args["turn"].as_bool() {
                b.fence.on.store(on, Relaxed);
            }
            reply(Ok(json!(b.fence.on.load(Relaxed))))
        }
        "preview" => reply(Ok(json!(format!("{}/{}", b.preview_address, b.previews.add(args["page"].as_str().unwrap()))))),
        "save_text" => reply(Ok(json!(true))),
        _ => reply(Ok(Value::Null)),
    }
}

async fn page(State(b): State<Arc<Bridge>>, Path(id): Path<String>) -> Response {
    match b.previews.get(&id) {
        Some(p) => (preview::HEADERS, preview::with_libraries(&p, |file| std::fs::read(format!("{}/{file}", b.dist)).ok())).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn shell_log(State(b): Shared) -> Json<Value> {
    Json(json!(*b.shell.lock().unwrap()))
}

async fn listen(State(b): Shared) -> Stream<impl futures_util::Stream<Item = Result<Sse, Infallible>>> {
    let events = BroadcastStream::new(b.events.subscribe()).filter_map(|e| async { Some(Ok(Sse::default().json_data(e.ok()?).ok()?)) });
    Stream::new(events).keep_alive(KeepAlive::default())
}

/// What the installed app allows its own page, so the tests run under the same rules.
fn app_rules(b: &Bridge) -> String {
    let conf: Value = serde_json::from_str(include_str!("../../../src-tauri/tauri.conf.json")).unwrap();
    let rules = conf["app"]["security"]["csp"].as_str().unwrap();
    assert!(rules.contains("http://preview.localhost"));
    rules.replace("http://preview.localhost", &b.preview_address)
}

async fn file(State(b): Shared, Path(path): Path<String>) -> Response {
    let kind = match path.rsplit('.').next() {
        Some("html") => "text/html",
        Some("js" | "mjs") => "text/javascript",
        Some("css") => "text/css",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    };
    match std::fs::read(format!("{}/{path}", b.dist)) {
        Ok(data) if !path.contains("..") => ([("content-type", kind.to_string()), ("content-security-policy", app_rules(&b))], data).into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

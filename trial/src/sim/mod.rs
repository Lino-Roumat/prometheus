//! One small server per app. What a "model" answers depends on words in the question, see `script.rs`.

mod github;
mod harbour;
mod llamacpp;
mod lmstudio;
mod max;
mod ollama;
mod online;
mod runner;
mod script;
mod shop;
mod strata;
mod web;
mod tool;
mod yard;

pub use github::{GitHub, Said};
pub use harbour::git;
pub use runner::Unfenced;
pub use shop::Shop;
pub use tool::LookUp;

use axum::Router;
use prometheus_core::models::Addresses;
use serde_json::Value;
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, Mutex};
use tokio::net::TcpSocket;

pub const KEY: &str = "sk-good";

#[derive(Default)]
pub struct State {
    /// Every question received, as (app, body).
    pub asked: Mutex<Vec<(String, Value)>>,
    /// The model each app has in memory, as (app, model).
    pub loaded: Mutex<Vec<(String, String)>>,
    /// How many answers are being written now, and the most there ever were.
    pub writing: Mutex<(usize, usize)>,
    /// How many questions held more than the model could.
    pub too_long: AtomicUsize,
}

pub type Shared = Arc<State>;

impl State {
    fn is_loaded(&self, app: &str, model: &str) -> bool {
        self.loaded.lock().unwrap().iter().any(|(a, m)| a == app && m == model)
    }
    fn load(&self, app: &str, model: &str) {
        let mut l = self.loaded.lock().unwrap();
        l.retain(|(a, _)| a != app);
        l.push((app.into(), model.into()));
    }
    fn unload(&self, app: &str) {
        self.loaded.lock().unwrap().retain(|(a, _)| a != app);
    }
    /// The questions one app received, without what is asked after an answer.
    pub fn questions(&self, app: &str) -> Vec<Value> {
        let all = self.asked.lock().unwrap();
        all.iter().filter(|(a, b)| a == app && !b.to_string().contains("Name this conversation") && !script::is_learning(b)).map(|(_, b)| b.clone()).collect()
    }
    /// What the search service was asked, as (tool, inputs).
    pub fn searched(&self) -> Vec<Value> {
        self.asked.lock().unwrap().iter().filter(|(a, _)| a == "web").map(|(_, b)| b.clone()).collect()
    }
    /// What the models were given to look for something to remember.
    pub fn learned_from(&self) -> Vec<Value> {
        self.asked.lock().unwrap().iter().filter(|(_, b)| script::is_learning(b)).map(|(_, b)| b.clone()).collect()
    }
}

pub struct World {
    pub state: Shared,
    pub addresses: Addresses,
    /// Plays OpenRouter, OpenAI and Grok.
    pub online: String,
    /// Only there when it was asked for: it needs git.
    pub github: Option<Arc<GitHub>>,
    /// Has a newer Prometheus when "update" was asked for.
    pub shop: Arc<Shop>,
    /// Holds the addresses of the closed apps.
    _closed: Vec<TcpSocket>,
}

async fn serve(routes: Router) -> String {
    let on = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", on.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(on, routes).await.unwrap() });
    url
}

/// An address where nothing answers. The socket is kept, so no other server is given the same address.
fn nobody() -> (String, TcpSocket) {
    let socket = TcpSocket::new_v4().unwrap();
    socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    (format!("http://{}", socket.local_addr().unwrap()), socket)
}

impl World {
    /// Opens only the apps named, such as `&["strata", "ollama"]`.
    pub async fn new(open: &[&str]) -> World {
        let state = Shared::default();
        let s = || state.clone();
        let closed = Mutex::new(vec![]);
        let or_nobody = async |app: &str, routes: Router| {
            if open.contains(&app) {
                return serve(routes).await;
            }
            let (url, socket) = nobody();
            closed.lock().unwrap().push(socket);
            url
        };
        let github = if open.contains(&"github") { Some(Arc::new(GitHub::new(serve(github::files()).await))) } else { None };
        let site = or_nobody("github", github.clone().map(github::routes).unwrap_or_default()).await;
        let addresses = Addresses {
            strata: vec![or_nobody("strata", strata::routes(s())).await],
            ollama: or_nobody("ollama", ollama::routes(s())).await,
            lmstudio: or_nobody("lmstudio", lmstudio::routes(s())).await,
            llamacpp: or_nobody("llamacpp", llamacpp::routes(s())).await,
            web: serve(web::routes(s())).await + "/mcp/free",
            github: GitHub::site(&site),
        };
        let online = serve(online::routes(s())).await;
        World { shop: Arc::new(Shop(open.contains(&"update"))), state, addresses, online, github, _closed: closed.into_inner().unwrap() }
    }
}

//! Prometheus without its screen. See ARCHITECTURE.md for how the parts fit together.

mod backup;
mod calls;
mod chat;
pub mod events;
mod export;
pub mod models;
pub mod preview;
pub mod problem;
pub mod secrets;
mod store;
mod web;
pub mod tools;
mod wire;

use events::Tell;
use models::{Addresses, Hub};
use problem::{Problem, Result};
use secrets::Secrets;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use store::Store;

pub struct Config {
    /// Where chats and copies are kept.
    pub folder: PathBuf,
    pub secrets: Arc<dyn Secrets>,
    pub addresses: Addresses,
    pub tell: Tell,
    /// Tools for every model that can use them, besides the ones built in.
    pub tools: tools::Tools,
}

pub struct App {
    store: Arc<Store>,
    hub: Arc<Hub>,
    web: Arc<web::Web>,
    answers: chat::Answers,
    copies_dir: PathBuf,
    /// Something to tell the person at start, such as data brought back from a copy.
    notice: Option<Problem>,
    asking: Mutex<()>,
    /// The last thing deleted on the Memory page, to put it back when asked.
    deleted_facts: Mutex<Vec<store::Memory>>,
}

impl App {
    /// Opens the saved data and starts the daily copies. Needs a running tokio runtime.
    pub fn open(c: Config) -> Result<App> {
        std::fs::create_dir_all(&c.folder)?;
        let copies_dir = c.folder.join("copies");
        let (store, notice) = backup::open_or_restore(&c.folder.join("prometheus.db"), &copies_dir)?;
        let store = Arc::new(store);
        let web = Arc::new(web::Web::new(store.clone(), c.addresses.web.clone()));
        let hub = Arc::new(Hub::new(store.clone(), c.secrets, c.addresses));
        let answers = chat::Answers::new(store.clone(), hub.clone(), c.tell.clone(), tools::Toolbox { always: c.tools, web: web.clone(), store: store.clone() });
        keep_copies(store.clone(), copies_dir.clone(), c.tell);
        Ok(App { store, hub, web, answers, copies_dir, notice, asking: Mutex::default(), deleted_facts: Mutex::default() })
    }

    pub fn copies_dir(&self) -> &Path {
        &self.copies_dir
    }

    /// Stops every answer and saves its text. Called when the app closes.
    pub async fn close(&self) {
        self.answers.stop_all().await;
    }
}

fn keep_copies(store: Arc<Store>, dir: PathBuf, tell: Tell) {
    tokio::spawn(async move {
        loop {
            let (store, dir) = (store.clone(), dir.clone());
            let made = tokio::task::spawn_blocking(move || backup::daily(&store, &dir, &backup::today())).await;
            if let Ok(Err(p)) = made {
                (tell)(events::Event::Problem { problem: Problem { code: "copy_failed".into(), ..p } });
            }
            tokio::time::sleep(Duration::from_secs(3600)).await;
        }
    });
}

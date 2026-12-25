//! The person's phone shows the Prometheus on this PC: the same screens, on the same core.
//!
//! 1. `roads.rs` lets phones call: over the encrypted line of `prometheus-line`, or through Tailscale
//!    if they were added before there was an app.
//! 2. `door.rs` is the web server they talk to. It lets nobody in without the key of a phone that was
//!    added here.
//! 3. `book.rs` keeps which phones those are.
//!
//! What only the person at the PC may do is not behind the door at all: adding phones, choosing the
//! agent's folder, turning programs on, and opening windows of the PC.

mod book;
mod door;
pub mod link;
mod roads;
mod screen;
mod seal;
pub mod tailscale;

use async_trait::async_trait;
use book::{Book, Code, Phone, CODE_LASTS};
use link::{OldRoad, Reach};
use prometheus_core::events::{Event, Tell};
use prometheus_core::problem::{Problem, Result};
use prometheus_core::secrets::Secrets;
use prometheus_line::{Host, Ticket, Ways};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;
use tokio::sync::{broadcast, watch, Notify};
use tokio::task::JoinHandle;

/// Where the app is. The code stands behind it, after a "#", which a browser never sends anywhere. So a
/// camera without the app gets the app, and the app itself reads the code.
const APP: &str = "https://github.com/Lino-Roumat/prometheus/releases/latest/download/Prometheus.apk";

/// What the door shows and asks. The app and the test bridge each have their own.
#[async_trait]
pub trait Home: Send + Sync {
    /// What the core can be asked, and `install_update`, which closes the app.
    async fn call(&self, name: &str, args: Value) -> Result<Value>;
    async fn export(&self, to: &Path) -> Result<usize>;
    fn file_of(&self, message: &str, path: &str) -> Result<PathBuf>;
    async fn programs(&self) -> Result<bool>;
    /// A file of the interface, such as "index.html".
    fn screen(&self, path: &str) -> Option<Vec<u8>>;
    /// Whether the PC must stay awake, and whether the app stays on when its window closes.
    fn keep(&self, _awake: bool, _running: bool) {}
}

/// News for the phones, and the phone that caused it, which knows already.
type News = (Option<String>, Event);

pub struct Phones {
    secrets: Arc<dyn Secrets>,
    ways: Ways,
    old_road: Arc<dyn OldRoad>,
    /// Tells the screen on this PC.
    tell: Tell,
    home: OnceLock<Arc<dyn Home>>,
    now: Mutex<Now>,
    news: broadcast::Sender<News>,
    /// Changes whenever a phone may have lost its key.
    checked: watch::Sender<u64>,
    look_again: Notify,
}

#[derive(Default)]
struct Now {
    book: Book,
    code: Option<Code>,
    reach: Reach,
    host: Option<Arc<Host>>,
    /// The address of the old road, while it is there.
    old: Option<String>,
    serving: Option<(watch::Sender<bool>, JoinHandle<()>)>,
    /// How many screens each phone has open.
    here: HashMap<String, usize>,
}

/// What the Settings on the PC ask for.
#[derive(Deserialize)]
#[serde(tag = "ask", rename_all = "camelCase")]
enum Ask {
    State,
    Set { on: Option<bool>, awake: Option<bool>, running: Option<bool> },
    /// A new code, which ends the one before.
    Add,
    Cancel,
    Remove { id: String },
    /// Looks at once whether phones can get here now.
    Check,
}

/// What changes something other screens show.
fn changes(call: &str) -> bool {
    !matches!(call, "start" | "chats" | "chat" | "search" | "projects" | "memories" | "see_change" | "creations" | "creation_kept" | "creation_keep" | "creation_tried" | "creations_found" | "stop" | "stop_threads" | "picture" | "file_words" | "add_file" | "sources" | "offered" | "web" | "copies" | "github" | "wait_github" | "github_repos" | "repo_state" | "check_update" | "seen_update" | "install_update")
}

impl Phones {
    pub fn new(secrets: Arc<dyn Secrets>, ways: Ways, old_road: Arc<dyn OldRoad>, tell: Tell) -> Arc<Phones> {
        Arc::new(Phones { secrets, ways, old_road, tell, home: OnceLock::new(), now: Mutex::default(), news: broadcast::channel(4096).0, checked: watch::channel(0).0, look_again: Notify::new() })
    }

    /// Called once, when the core is ready. Phones can come in again if that was on.
    pub fn open(self: &Arc<Self>, home: Arc<dyn Home>) -> Result<()> {
        let _ = self.home.set(home);
        let book = Book::read(&*self.secrets)?;
        let on = book.on;
        self.now().book = book;
        if on {
            self.begin();
        }
        Ok(())
    }

    /// Called when the app closes, so that the address leads nowhere while nobody listens.
    pub async fn close(&self) {
        let _ = tokio::time::timeout(Duration::from_secs(5), self.end()).await;
    }

    /// The core has news, for the screen of the PC and for every phone.
    pub fn heard(&self, e: Event) {
        // pages are opened on the PC, which is stronger
        if !matches!(e, Event::TryOut { .. }) {
            let _ = self.news.send((None, e.clone()));
        }
        (self.tell)(e);
    }

    /// The screen of the PC asked the core for something.
    pub fn called(&self, name: &str) {
        self.elsewhere(None, name);
    }

    pub async fn ask(self: &Arc<Self>, args: Value) -> Result<Value> {
        match serde_json::from_value(args)? {
            Ask::State => {}
            Ask::Set { on, awake, running } => {
                self.change(|b| {
                    b.on = on.unwrap_or(b.on);
                    b.awake = awake.unwrap_or(b.awake);
                    b.running = running.unwrap_or(b.running);
                    Ok(())
                })?;
                match on {
                    Some(true) => self.begin(),
                    Some(false) => self.end().await,
                    None => self.keep(),
                }
            }
            Ask::Add => return self.new_code(),
            Ask::Cancel => {
                self.now().code = None;
                self.check();
            }
            Ask::Remove { id } => {
                self.remove(&id)?;
                self.check();
            }
            Ask::Check => self.look_again.notify_one(),
        }
        Ok(self.state())
    }

    fn state(&self) -> Value {
        let now = self.now();
        let phones: Vec<Value> = now.book.phones.iter().map(|p| json!({ "id": p.id, "name": p.name, "since": p.since * 1000, "here": now.here.contains_key(&p.id), "app": p.app })).collect();
        json!({ "on": now.book.on, "awake": now.book.awake, "running": now.book.running, "reach": now.reach, "phones": phones, "adding": now.code.as_ref().is_some_and(Code::is_open) })
    }

    fn new_code(self: &Arc<Self>) -> Result<Value> {
        let host = self.now().host.clone().ok_or_else(|| Problem::new("phone_unreachable"))?;
        if self.now().book.phones.len() >= book::MOST {
            return Err(Problem::new("phone_too_many"));
        }
        let (code, words) = Code::new(CODE_LASTS)?;
        self.now().code = Some(code);
        // a phone that only came for the code has to go when it is over
        self.check_after(CODE_LASTS);
        let url = format!("{APP}#{}", Ticket { place: host.place(), code: words });
        let drawn = qrcodegen::QrCode::encode_text(&url, qrcodegen::QrCodeEcc::Low).map_err(|e| Problem::new("unexpected").detail(e.to_string()))?;
        let size = drawn.size();
        let dots = (0..size).flat_map(|y| (0..size).map(move |x| (x, y))).filter(|&(x, y)| drawn.get_module(x, y));
        let path: String = dots.map(|(x, y)| format!("M{x} {y}h1v1h-1z")).collect();
        Ok(json!({ "url": url, "size": size, "path": path, "lasts": CODE_LASTS.as_secs() }))
    }

    /// A phone shows the code it scanned. It gets its key once.
    fn pair(&self, code: &str, line: &str, name: &str) -> Result<(Phone, String)> {
        let mut now = self.now();
        if !now.code.as_mut().is_some_and(|c| c.fits(code)) {
            return Err(Problem::new("phone_code"));
        }
        let mut book = now.book.clone();
        let added = book.add(line, name)?;
        book.write(&*self.secrets)?;
        now.book = book;
        now.code = None;
        drop(now);
        self.check();
        (self.tell)(Event::Phones);
        Ok(added)
    }

    /// From now on its key opens nothing.
    fn remove(&self, id: &str) -> Result<()> {
        self.change(|b| {
            b.phones.retain(|p| p.id != id);
            Ok(())
        })?;
        (self.tell)(Event::Phones);
        Ok(())
    }

    /// A phone goes by itself. It hears that this worked before the line ends.
    fn leave(self: &Arc<Self>, id: &str) -> Result<()> {
        self.remove(id)?;
        self.check_after(Duration::from_secs(1));
        Ok(())
    }

    fn check_after(self: &Arc<Self>, wait: Duration) {
        let later = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(wait).await;
            later.check();
        });
    }

    /// Phones that may not come in any more are cut off now.
    fn check(&self) {
        self.checked.send_modify(|n| *n += 1);
        let host = self.now().host.clone();
        if let Some(host) = host {
            host.check();
        }
    }

    /// Whether a phone with this name on the line gets as far as the door: it was added, or the person
    /// is just adding one.
    fn may_talk(&self, line: &str) -> bool {
        let now = self.now();
        now.book.on && (now.book.knows(line) || now.code.as_ref().is_some_and(Code::is_open))
    }

    /// The phone this key belongs to, if any may come in now.
    fn owner(&self, key: &str, line: Option<&str>) -> Option<Phone> {
        let now = self.now();
        now.book.on.then(|| now.book.owner(key, line).cloned()).flatten()
    }

    /// Where phones without the app come in, while there are any.
    pub fn old_address(&self) -> Option<String> {
        self.now().old.clone()
    }

    /// Whether a phone that was let in before still may stay.
    fn lets_in(&self, id: &str) -> bool {
        let now = self.now();
        now.book.on && now.book.phones.iter().any(|p| p.id == id)
    }

    fn elsewhere(&self, from: Option<&str>, call: &str) {
        if !changes(call) {
            return;
        }
        if from.is_some() {
            (self.tell)(Event::Elsewhere);
        }
        let _ = self.news.send((from.map(Into::into), Event::Elsewhere));
    }

    /// Counts a screen in while the answer lives.
    fn arrive(self: &Arc<Self>, id: &str) -> Here {
        *self.now().here.entry(id.into()).or_default() += 1;
        (self.tell)(Event::Phones);
        Here { phones: self.clone(), id: id.into() }
    }

    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Saved first: what could not be saved doesn't happen.
    fn change(&self, how: impl FnOnce(&mut Book) -> Result<()>) -> Result<()> {
        let mut now = self.now();
        let mut book = now.book.clone();
        how(&mut book)?;
        book.write(&*self.secrets)?;
        now.book = book;
        Ok(())
    }

    fn keep(&self) {
        let book = self.now().book.clone();
        if let Some(home) = self.home.get() {
            home.keep(book.on && book.awake, book.on && book.running);
        }
    }

    fn reached(&self, reach: Reach) {
        let mut now = self.now();
        if now.reach != reach {
            now.reach = reach;
            drop(now);
            (self.tell)(Event::Phones);
        }
    }

    fn begin(self: &Arc<Self>) {
        let mut now = self.now();
        let Some(home) = self.home.get().cloned() else { return };
        if now.serving.is_none() {
            let (stop, stopped) = watch::channel(false);
            now.reach = Reach::Starting;
            now.serving = Some((stop, tokio::spawn(roads::serve(self.clone(), home, stopped))));
        }
        drop(now);
        self.keep();
    }

    async fn end(&self) {
        let serving = {
            let mut now = self.now();
            now.reach = Reach::Off;
            now.code = None;
            now.serving.take()
        };
        self.checked.send_modify(|n| *n += 1);
        self.keep();
        if let Some((stop, done)) = serving {
            let _ = stop.send(true);
            let _ = done.await;
            // it may have found a way just before it stopped
            let mut now = self.now();
            if now.serving.is_none() {
                now.reach = Reach::Off;
            }
        }
    }
}

struct Here {
    phones: Arc<Phones>,
    id: String,
}

impl Drop for Here {
    fn drop(&mut self) {
        let mut now = self.phones.now();
        if let Some(n) = now.here.get_mut(&self.id) {
            *n -= 1;
            if *n == 0 {
                now.here.remove(&self.id);
            }
        }
        drop(now);
        (self.phones.tell)(Event::Phones);
    }
}

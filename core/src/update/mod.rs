//! New versions of Prometheus. They are looked for and fetched in the background, and go in when the person
//! presses one button, or at the next start.
//!
//! 1. `github.rs` knows what is published, and gets it.
//! 2. `shelf.rs` keeps what was fetched, starts its installer, and knows how that went.
//! 3. `going.rs` makes room for the installer when the person asks for it.
//! 4. This file knows what is going on right now, and tells the screens.

mod github;
mod going;
mod shelf;

pub use github::GitHub;
pub(crate) use github::comes_from;

use crate::backup;
use crate::events::{Event, Tell};
use crate::problem::{Problem, Result};
use crate::store::Store;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use shelf::Shelf;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::task::JoinHandle;

pub(crate) const CURRENT: &str = env!("CARGO_PKG_VERSION");
/// The start of the app has enough to do already.
const FIRST_LOOK: Duration = Duration::from_secs(20);
const NEXT_LOOK: Duration = Duration::from_secs(4 * 3600);

fn invalid() -> Problem {
    Problem::new("update_unverified")
}

fn version(s: &str) -> Result<[u32; 3]> {
    let mut parts = s.split('.');
    let mut numbers = [0; 3];
    for n in &mut numbers {
        let p = parts.next().ok_or_else(invalid)?;
        *n = p.parse().map_err(|_| invalid())?;
        if p != n.to_string() {
            return Err(invalid());
        }
    }
    if parts.next().is_some() {
        return Err(invalid());
    }
    Ok(numbers)
}

fn newer(this: &str, than: &str) -> Result<bool> {
    Ok(version(this)? > version(than)?)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A version that was published, and what its installer must be.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    pub size: u64,
    pub commit: String,
    pub digest: String,
}

impl Release {
    fn verified(&self, received: u64, hash: Sha256) -> Result<()> {
        if received != self.size || hex(&hash.finalize()) != self.digest {
            return Err(invalid());
        }
        Ok(())
    }
}

/// Where new versions come from. The tests have a pretend one.
#[async_trait]
pub trait Source: Send + Sync {
    /// The newest version, when it is newer than this one.
    async fn latest(&self) -> Result<Option<Release>>;
    /// Writes its installer to a new file and checks it. `got` hears how many bytes there are so far.
    async fn fetch(&self, new: &Release, to: &Path, got: &(dyn Fn(u64) + Send + Sync)) -> Result<()>;
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Stage {
    /// Nobody looked yet.
    Idle,
    Looking,
    /// This is the newest version.
    Current,
    Fetching { version: String, percent: u64 },
    /// It is on this PC, and only a restart is missing.
    Ready { version: String },
    /// The app closes for it in a moment.
    Leaving { version: String, request: String },
    Trouble { problem: Problem },
}

/// How the last update went, said once.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Went {
    pub version: String,
    pub well: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Update {
    #[serde(flatten)]
    pub stage: Stage,
    pub went: Option<Went>,
}

pub struct Updates {
    source: Arc<dyn Source>,
    shelf: Shelf,
    tell: Tell,
    now: Mutex<Update>,
    looking: tokio::sync::Mutex<()>,
}

impl Updates {
    /// `folder` is only for this. It isn't the one with the saved data.
    pub fn new(folder: PathBuf, source: Arc<dyn Source>, tell: Tell) -> Self {
        let shelf = Shelf::new(folder);
        let went = shelf.went();
        let stage = shelf.waiting().map_or(Stage::Idle, |r| Stage::Ready { version: r.version });
        Updates { source, shelf, tell, now: Mutex::new(Update { stage, went }), looking: Default::default() }
    }

    fn state(&self) -> MutexGuard<'_, Update> {
        self.now.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn now(&self) -> Update {
        self.state().clone()
    }

    /// The person read how the last update went.
    pub fn seen(&self) {
        self.state().went = None;
    }

    fn say(&self, stage: Stage) {
        let now = self.state();
        // nothing that is found out meanwhile may take the place of that
        if now.stage != stage && !matches!(now.stage, Stage::Leaving { .. }) {
            self.change(now, stage);
        }
    }

    fn change(&self, mut now: MutexGuard<'_, Update>, stage: Stage) {
        now.stage = stage;
        let update = now.clone();
        drop(now);
        (self.tell)(Event::Update { update });
    }

    /// The app closes for the version that is ready. Every screen hears it.
    fn leave(&self) -> Result<String> {
        let now = self.state();
        match now.stage.clone() {
            Stage::Ready { version } => {
                let request = crate::store::new_id();
                self.change(now, Stage::Leaving { version, request: request.clone() });
                Ok(request)
            }
            Stage::Leaving { .. } => Err(Problem::new("update_busy")),
            _ => Err(Problem::new("update_none")),
        }
    }

    /// It could not go in, and the app stays open.
    fn stay(&self) {
        let stage = self.waiting();
        self.change(self.state(), stage);
    }

    fn waiting(&self) -> Stage {
        self.shelf.waiting().map_or(Stage::Idle, |r| Stage::Ready { version: r.version })
    }

    /// Looks for a newer version and gets it. When the person didn't ask, trouble is kept quiet: the next look
    /// may go better.
    pub async fn look(&self, asked: bool) {
        let _one = match self.looking.try_lock() {
            Ok(one) => one,
            // whoever asked waits for what is under way, and then for a look of their own
            Err(_) if asked => self.looking.lock().await,
            Err(_) => return,
        };
        let before = self.now().stage;
        if asked {
            self.say(Stage::Looking);
        }
        let found = self.fetch().await;
        self.say(match (self.shelf.waiting(), found) {
            // also when a newer one couldn't be fetched: this one is still good
            (Some(ready), _) => Stage::Ready { version: ready.version },
            (None, Ok(())) => Stage::Current,
            (None, Err(problem)) if asked => Stage::Trouble { problem },
            (None, Err(_)) if matches!(before, Stage::Ready { .. }) => Stage::Idle,
            (None, Err(_)) => before,
        });
    }

    /// The same because someone asked, and to its end also when they go away meanwhile.
    pub fn look_now(self: &Arc<Self>) -> JoinHandle<()> {
        let me = self.clone();
        tokio::spawn(async move { me.look(true).await })
    }

    async fn fetch(&self) -> Result<()> {
        let Some(new) = self.source.latest().await? else { return Ok(()) };
        let ready = self.shelf.waiting();
        if ready.as_ref() == Some(&new) {
            return Ok(());
        }
        let work = self.shelf.work()?;
        let say = |got: u64| {
            // an older one that is ready can still go in meanwhile
            if ready.is_none() {
                self.say(Stage::Fetching { version: new.version.clone(), percent: got.saturating_mul(100) / new.size.max(1) });
            }
        };
        say(0);
        self.source.fetch(&new, &work.path().join(shelf::SETUP), &say).await?;
        self.shelf.put(work, &new)
    }

    /// Looks now and then, for as long as the app runs. `wanted` is asked each time.
    pub async fn keep_looking(self: Arc<Self>, wanted: impl Fn() -> bool + Send) {
        let mut wait = FIRST_LOOK;
        loop {
            tokio::time::sleep(wait).await;
            wait = NEXT_LOOK;
            if wanted() {
                self.look(false).await;
            }
        }
    }

    /// Starts the installer of the version that is ready. It waits for the app to close, and opens it again.
    /// The saved data must have been copied before.
    pub fn start(&self) -> Result<()> {
        let ready = self.shelf.waiting().ok_or_else(invalid)?;
        self.shelf.start(&ready)
    }

    /// Puts in what is ready before the app opens. Yes when the app must close for it.
    /// Each version is tried once this way, so that one that can't go in never keeps the app from opening.
    pub fn at_start(&self, data: &Path) -> bool {
        let ready = self.shelf.waiting().is_some_and(|r| !self.shelf.tried(&r));
        // whatever is wrong with the data is looked at when the app opens
        ready && copied(data).unwrap_or(false) && self.start().is_ok()
    }
}

/// Makes the copy before an update while nothing is open yet. No when the person wants to choose the moment.
fn copied(data: &Path) -> Result<bool> {
    let file = data.join("prometheus.db");
    if !file.try_exists()? {
        return Ok(false);
    }
    let store = Store::open(&file)?;
    Ok(wanted(&store)? && backup::before_update(&store, &data.join("copies"))?)
}

/// Whether new versions come by themselves. They do unless the person turned that off.
pub(crate) fn wanted(store: &Store) -> Result<bool> {
    Ok(store.setting("updates")? != Some(false.into()))
}

#[cfg(test)]
mod tests;

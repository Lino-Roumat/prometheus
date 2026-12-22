//! Git's own way of sending and receiving, carried by the same web requests as the rest of the app. The
//! address git sees names only the repository, so nothing in a project's git settings can lead the person's
//! key to another place.

use super::Site;
use crate::problem::Problem;
use crate::wire::http;
use git2::transport::{Service, SmartSubtransport, Transport};
use reqwest::{Method, Response};
use std::cell::RefCell;
use std::io::{self, Read, Write};
use std::sync::Once;
use std::time::Duration;
use tokio::runtime::Handle;
use tokio_util::sync::CancellationToken;

const SCHEME: &str = "prometheus";
/// GitHub sends signs of life while it prepares a large repository.
const SILENCE: Duration = Duration::from_secs(90);

/// The way to GitHub for one piece of work.
#[derive(Clone)]
pub struct Door {
    pub site: Site,
    pub key: String,
    pub runtime: Handle,
    pub stop: CancellationToken,
}

struct Open {
    door: Door,
    /// What really went wrong. Git only says that something did.
    trouble: Option<Problem>,
}

thread_local! {
    /// Git asks for its connection on the thread that works.
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

pub fn address(repo: &str) -> String {
    format!("{SCHEME}://{repo}")
}

impl Door {
    /// Lets git reach GitHub while `work` runs. Only for threads that may wait.
    pub fn open<T>(&self, work: impl FnOnce() -> Result<T, git2::Error>) -> Result<T, Problem> {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            // SAFETY: nothing else in the app adds ways to connect, and this is done before the first is used
            let added = unsafe { git2::transport::register(SCHEME, |remote| Transport::smart(remote, true, Way)) };
            added.expect("git takes one more way to connect");
        });
        OPEN.set(Some(Open { door: self.clone(), trouble: None }));
        let done = work();
        let trouble = OPEN.take().and_then(|o| o.trouble);
        done.map_err(|e| if self.stop.is_cancelled() { Problem::new("stopped") } else { trouble.unwrap_or_else(|| super::folder::broken(e)) }.hide(Some(&self.key)))
    }
}

struct Way;

impl SmartSubtransport for Way {
    fn action(&self, url: &str, action: Service) -> Result<Box<dyn git2::transport::SmartSubtransportStream>, git2::Error> {
        let door = OPEN.with_borrow(|o| o.as_ref().map(|o| o.door.clone())).ok_or_else(|| git2::Error::from_str("GitHub is not open"))?;
        let repo = url.strip_prefix(&address("")).unwrap_or_default().trim_matches('/').to_string();
        Ok(Box::new(Talk { door, repo, action, sent: vec![], reply: None, part: Default::default() }))
    }
    fn close(&self) -> Result<(), git2::Error> {
        Ok(())
    }
}

/// One question and its answer. Git writes everything first, then reads.
struct Talk {
    door: Door,
    repo: String,
    action: Service,
    sent: Vec<u8>,
    reply: Option<Response>,
    part: bytes::Bytes,
}

fn note(p: Problem) -> io::Error {
    let said = io::Error::other(p.code.clone());
    OPEN.with_borrow_mut(|o| if let Some(o) = o { o.trouble = Some(p) });
    said
}

impl Talk {
    async fn ask(&mut self) -> Result<Response, Problem> {
        let base = format!("{}/{}.git", self.door.site.web, self.repo);
        let (method, url, kind) = match self.action {
            Service::UploadPackLs => (Method::GET, format!("{base}/info/refs?service=git-upload-pack"), None),
            Service::ReceivePackLs => (Method::GET, format!("{base}/info/refs?service=git-receive-pack"), None),
            Service::UploadPack => (Method::POST, format!("{base}/git-upload-pack"), Some("application/x-git-upload-pack-request")),
            Service::ReceivePack => (Method::POST, format!("{base}/git-receive-pack"), Some("application/x-git-receive-pack-request")),
        };
        let mut q = http::client(&url, None)?.request(method, &url).basic_auth("x-access-token", Some(&self.door.key)).header("user-agent", super::AGENT);
        if let Some(kind) = kind {
            q = q.header("content-type", kind).header("accept", kind.replace("request", "result")).body(std::mem::take(&mut self.sent));
        }
        let reply = q.send().await.map_err(super::silent)?;
        match reply.status().as_u16() {
            200..=299 => Ok(reply),
            401 => Err(Problem::new("github_signed_out")),
            403 => Err(Problem::new("github_not_allowed").detail(reply.text().await.unwrap_or_default())),
            404 => Err(Problem::new("github_missing")),
            429 => Err(Problem::new("github_busy")),
            s => Err(Problem::new("github_trouble").detail(s.to_string())),
        }
    }

    async fn more(&mut self) -> Result<(), Problem> {
        if self.reply.is_none() {
            self.reply = Some(self.ask().await?);
        }
        let reply = self.reply.as_mut().expect("just asked");
        while self.part.is_empty() {
            match tokio::time::timeout(SILENCE, reply.chunk()).await {
                Err(_) => return Err(Problem::new("timed_out").app("GitHub")),
                Ok(Err(e)) => return Err(super::silent(e)),
                Ok(Ok(None)) => break,
                Ok(Ok(Some(part))) => self.part = part,
            }
        }
        Ok(())
    }
}

impl Read for Talk {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        if self.part.is_empty() {
            let (stop, runtime) = (self.door.stop.clone(), self.door.runtime.clone());
            let more = runtime.block_on(async {
                tokio::select! {
                    m = self.more() => m,
                    _ = stop.cancelled() => Err(Problem::new("stopped")),
                }
            });
            more.map_err(note)?;
        }
        let n = self.part.len().min(to.len());
        to[..n].copy_from_slice(&self.part.split_to(n));
        Ok(n)
    }
}

impl Write for Talk {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.sent.extend_from_slice(data);
        Ok(data.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

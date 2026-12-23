//! The PC's end of the line.

use crate::{broken, builder, Place, Ways, PROTOCOL, UNKNOWN};
use async_trait::async_trait;
use iroh::endpoint::{Connection, RecvStream, SendStream};
use iroh::{Endpoint, Watcher};
use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::task::JoinHandle;

/// One conversation: what a web browser would have sent over a connection of its own.
pub type Stream = tokio::io::Join<RecvStream, SendStream>;

/// Who decides about the phones that call.
#[async_trait]
pub trait Answers: Send + Sync + 'static {
    /// Whether this phone may talk now. Its name is proven.
    fn knows(&self, phone: &str) -> bool;
    async fn talk(&self, phone: String, stream: Stream);
}

pub struct Host {
    endpoint: Endpoint,
    /// There are meeting points to wait for.
    points: bool,
    calls: Arc<Calls>,
    listening: JoinHandle<()>,
}

struct Calls {
    answers: Arc<dyn Answers>,
    open: Mutex<HashMap<usize, Connection>>,
}

impl Host {
    pub async fn open(ways: &Ways, secret: &[u8; 32], answers: Arc<dyn Answers>) -> io::Result<Host> {
        let endpoint = builder(ways, secret).alpns(vec![PROTOCOL.into()]).bind().await.map_err(broken)?;
        let calls = Arc::new(Calls { answers, open: Mutex::default() });
        let listening = tokio::spawn(listen(endpoint.clone(), calls.clone()));
        Ok(Host { endpoint, points: !matches!(ways, Ways::Nearby), calls, listening })
    }

    /// Waits a moment for a meeting point. Without internet there is none, and phones at home still get through.
    pub async fn ready(&self, patience: Duration) -> bool {
        !self.points || tokio::time::timeout(patience, self.endpoint.online()).await.is_ok()
    }

    pub fn place(&self) -> Place {
        Place(self.endpoint.watch_addr().get())
    }

    /// Hangs up on every phone that may not talk any more.
    pub fn check(&self) {
        let open: Vec<Connection> = self.calls.open().values().cloned().collect();
        for call in open {
            if !self.calls.answers.knows(&call.remote_id().to_string()) {
                call.close(UNKNOWN.into(), b"unknown");
            }
        }
    }

    pub async fn close(&self) {
        self.listening.abort();
        self.endpoint.close().await;
    }
}

impl Calls {
    fn open(&self) -> std::sync::MutexGuard<'_, HashMap<usize, Connection>> {
        self.open.lock().unwrap_or_else(|e| e.into_inner())
    }
}

async fn listen(endpoint: Endpoint, calls: Arc<Calls>) {
    while let Some(incoming) = endpoint.accept().await {
        let calls = calls.clone();
        tokio::spawn(async move {
            let Ok(call) = incoming.await else { return };
            let id = call.stable_id();
            calls.open().insert(id, call.clone());
            answer(&call, &calls.answers).await;
            calls.open().remove(&id);
        });
    }
}

async fn answer(call: &Connection, answers: &Arc<dyn Answers>) {
    let phone = call.remote_id().to_string();
    if !answers.knows(&phone) {
        return call.close(UNKNOWN.into(), b"unknown");
    }
    // a phone waits for this word, so it knows the difference between a PC that is off and one that refuses
    let welcome = async {
        let mut say = call.open_uni().await.ok()?;
        say.write_all(b"1").await.ok()?;
        say.finish().ok()
    };
    if welcome.await.is_none() {
        return;
    }
    while let Ok((send, receive)) = call.accept_bi().await {
        // asked again each time: it may have been removed since
        if !answers.knows(&phone) {
            return call.close(UNKNOWN.into(), b"unknown");
        }
        let (answers, phone) = (answers.clone(), phone.clone());
        tokio::spawn(async move { answers.talk(phone, tokio::io::join(receive, send)).await });
    }
}

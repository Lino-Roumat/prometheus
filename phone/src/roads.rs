//! How phones get to the door. Those with the app come over the line that is built into Prometheus, so
//! nothing listens on this PC for anybody else. Phones added in 1.6.0 come through Tailscale.

use crate::link::Reach;
use crate::{door, Home, Phones};
use async_trait::async_trait;
use axum::{Extension, Router};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use hyper_util::rt::TokioIo;
use hyper_util::service::TowerToHyperService;
use prometheus_core::problem::{Problem, Result};
use prometheus_core::secrets::Secrets;
use prometheus_line::{new_secret, Answers, Host, Stream};
use std::sync::{Arc, Weak};
use std::time::Duration;
use tokio::sync::watch;

/// Where the secret name of this PC is in the password store. It has to stay the same: phones know it.
const PLACE: &str = "phone-line";

/// How somebody came to the door.
#[derive(Clone, Debug)]
pub enum Way {
    /// Over the line. The name of the phone is proven.
    Line(String),
    /// Through Tailscale, to this address.
    Old(String),
}

impl Way {
    pub fn line(&self) -> Option<&str> {
        match self {
            Way::Line(name) => Some(name),
            Way::Old(_) => None,
        }
    }
}

/// Lets phones in until it is told to stop.
pub async fn serve(phones: Arc<Phones>, home: Arc<dyn Home>, mut stop: watch::Receiver<bool>) {
    let door = door::routes(phones.clone(), home);
    tokio::select! {
        _ = async { tokio::join!(line(&phones, &door), old_road(&phones, &door)) } => {}
        _ = stop.wait_for(|s| *s) => {}
    }
    let host = phones.now().host.take();
    if let Some(host) = host {
        host.close().await;
    }
    if phones.now().old.take().is_some() {
        phones.old_road.down().await;
    }
}

fn secret(keys: &dyn Secrets) -> Result<[u8; 32]> {
    if let Some(known) = keys.get(PLACE)?.and_then(|t| STANDARD.decode(t).ok()?.try_into().ok()) {
        return Ok(known);
    }
    let new = new_secret();
    keys.set(PLACE, &STANDARD.encode(new))?;
    Ok(new)
}

async fn line(phones: &Arc<Phones>, door: &Router) {
    let answers = Arc::new(Door { phones: Arc::downgrade(phones), routes: door.clone() });
    loop {
        let open = async {
            let secret = secret(&*phones.secrets)?;
            Host::open(&phones.ways, &secret, answers.clone()).await.map_err(|e| Problem::new("phone_link").detail(e.to_string()))
        };
        match open.await {
            Ok(host) => {
                // without a meeting point phones still find this PC at home, so nobody waits long for one
                host.ready(Duration::from_secs(5)).await;
                phones.now().host = Some(Arc::new(host));
                phones.reached(Reach::Ready);
                return std::future::pending().await;
            }
            Err(problem) => phones.reached(Reach::Trouble { problem }),
        }
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(20)) => {}
            // asked for by the person, who may just have done something about it
            _ = phones.look_again.notified() => {}
        }
    }
}

struct Door {
    phones: Weak<Phones>,
    routes: Router,
}

#[async_trait]
impl Answers for Door {
    fn knows(&self, phone: &str) -> bool {
        self.phones.upgrade().is_some_and(|p| p.may_talk(phone))
    }
    async fn talk(&self, phone: String, stream: Stream) {
        let routes = self.routes.clone().layer(Extension(Way::Line(phone)));
        let _ = hyper::server::conn::http1::Builder::new().serve_connection(TokioIo::new(stream), TowerToHyperService::new(routes)).await;
    }
}

/// Only while there are phones that need it.
async fn old_road(phones: &Arc<Phones>, door: &Router) {
    let mut checked = phones.checked.subscribe();
    let needed = |phones: &Phones| phones.now().book.phones.iter().any(|p| !p.app);
    if !needed(phones) {
        return;
    }
    // the port is a new one each time and only this PC can reach it, so no other program can wait
    // there for a phone while Prometheus is closed
    let Ok(listener) = tokio::net::TcpListener::bind("127.0.0.1:0").await else { return };
    let Ok(at) = listener.local_addr() else { return };
    let keep_up = async {
        while needed(phones) {
            let address = phones.old_road.up(at.port()).await;
            let wait = Duration::from_secs(if address.is_some() { 300 } else { 30 });
            phones.now().old = address;
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = checked.changed() => {}
            }
        }
    };
    let asked = phones.clone();
    let old = door.clone().layer(axum::middleware::from_fn(move |mut request: axum::extract::Request, next: axum::middleware::Next| {
        let address = asked.now().old.clone().unwrap_or_default();
        request.extensions_mut().insert(Way::Old(address));
        next.run(request)
    }));
    tokio::select! {
        _ = axum::serve(listener, old) => {}
        _ = keep_up => {}
    }
    if phones.now().old.take().is_some() {
        phones.old_road.down().await;
    }
}

//! The phone's end of the line. The screens run in a web view, which can only talk to web addresses. So the
//! app listens at an address that only this phone can reach, and passes on what comes in to the PC.
//!
//! Other apps on the phone could knock there too. They get as far as the PC's door, which wants the key
//! that only our web view has.

use crate::{broken, builder, Place, Ways, PROTOCOL, UNKNOWN};
use iroh::endpoint::{Connection, ConnectionError};
use iroh::Endpoint;
use std::future::Future;
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{copy_bidirectional, AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

/// How long the PC gets to answer. The screens have their own patience, which is shorter.
const PATIENCE: Duration = Duration::from_secs(12);

/// How the line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// No PC was chosen yet.
    Nowhere,
    /// The PC doesn't answer, or nobody has asked it anything yet.
    Away,
    /// The PC doesn't know this phone, or removed it.
    Unknown,
    Connected {
        /// Without a meeting point in between.
        direct: bool,
    },
}

pub struct Guest {
    line: Arc<Line>,
    port: u16,
    listening: JoinHandle<()>,
}

struct Line {
    endpoint: Endpoint,
    /// Where to call, and whether the PC there said that it doesn't know us.
    to: Mutex<Option<(Place, bool)>>,
    call: tokio::sync::Mutex<Option<Connection>>,
    /// The same call, to look at without waiting for one that is being made.
    last: Mutex<Option<Connection>>,
    /// Ends a call that is only being made.
    never_mind: Notify,
}

enum Failed {
    Away,
    Unknown,
}

impl Guest {
    /// `port` is the one of last time: with another one the web view would forget its settings.
    pub async fn open(ways: &Ways, secret: &[u8; 32], port: u16) -> io::Result<Guest> {
        let listener = match TcpListener::bind(("127.0.0.1", port)).await {
            Ok(l) => l,
            Err(_) => TcpListener::bind(("127.0.0.1", 0)).await?,
        };
        let endpoint = builder(ways, secret).bind().await.map_err(broken)?;
        let line = Arc::new(Line { endpoint, to: Mutex::default(), call: Default::default(), last: Mutex::default(), never_mind: Notify::new() });
        Ok(Guest { port: listener.local_addr()?.port(), listening: tokio::spawn(listen(listener, line.clone())), line })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Chooses the PC to call, or none.
    pub async fn go_to(&self, place: Option<Place>) {
        *lock(&self.line.to) = place.map(|p| (p, false));
        self.line.hang_up().await;
    }

    pub fn state(&self) -> State {
        match &*lock(&self.line.to) {
            None => return State::Nowhere,
            Some((_, true)) => return State::Unknown,
            Some(_) => {}
        }
        match lock(&self.line.last).as_ref().filter(|c| c.close_reason().is_none()) {
            Some(call) => State::Connected { direct: call.paths().iter().any(|p| p.is_selected() && p.is_ip()) },
            None => State::Away,
        }
    }

    /// The phone went from Wi-Fi to mobile data or back.
    pub fn moved(&self) -> impl Future<Output = ()> + Send + 'static {
        let line = self.line.clone();
        async move { line.endpoint.network_change().await }
    }

    /// Ends the call, so that the next question makes a new one. For a phone that slept: its call may be long
    /// over, and it would take a while to notice, because the clock that measures the silence slept too.
    pub fn afresh(&self) -> impl Future<Output = ()> + Send + 'static {
        let line = self.line.clone();
        async move { line.hang_up().await }
    }

    pub async fn close(self) {
        self.listening.abort();
        self.line.endpoint.close().await;
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

async fn listen(listener: TcpListener, line: Arc<Line>) {
    loop {
        match listener.accept().await {
            Ok((browser, _)) => {
                let line = line.clone();
                tokio::spawn(async move { line.pass_on(browser).await });
            }
            // too many are open: it gets better when some close
            Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
        }
    }
}

impl Line {
    async fn hang_up(&self) {
        lock(&self.last).take();
        self.never_mind.notify_waiters();
        if let Some(call) = self.call.lock().await.take() {
            call.close(0u32.into(), b"bye");
        }
    }

    async fn pass_on(&self, mut browser: TcpStream) {
        let _ = browser.set_nodelay(true);
        // a browser opens some connections before it needs them, and a line nobody uses would only cost power
        if !matches!(browser.peek(&mut [0]).await, Ok(1)) {
            return;
        }
        match self.stream().await {
            Ok((send, receive)) => {
                let mut pc = tokio::io::join(receive, send);
                let _ = copy_bidirectional(&mut browser, &mut pc).await;
            }
            Err(failed) => say(browser, failed).await,
        }
    }

    async fn stream(&self) -> Result<(iroh::endpoint::SendStream, iroh::endpoint::RecvStream), Failed> {
        // the call may have ended without anybody noticing yet, so there is a second try
        for _ in 0..2 {
            let call = tokio::time::timeout(PATIENCE, self.call()).await.unwrap_or(Err(Failed::Away))?;
            match call.open_bi().await {
                Ok(stream) => return Ok(stream),
                Err(e) if refused(&e) => return Err(self.unknown()),
                Err(_) => {}
            }
        }
        Err(Failed::Away)
    }

    /// The call that is going on, or a new one. Everybody waits for the same one.
    async fn call(&self) -> Result<Connection, Failed> {
        let mut now = self.call.lock().await;
        if let Some(call) = &*now {
            match call.close_reason() {
                None => return Ok(call.clone()),
                Some(e) if refused(&e) => return Err(self.unknown()),
                Some(_) => *now = None,
            }
        }
        let never_mind = self.never_mind.notified();
        tokio::pin!(never_mind);
        // from here on nothing is missed
        never_mind.as_mut().enable();
        let place = match &*lock(&self.to) {
            None => return Err(Failed::Away),
            Some((_, true)) => return Err(Failed::Unknown),
            Some((place, false)) => place.clone(),
        };
        let made = async {
            let call = self.endpoint.connect(place.0, PROTOCOL).await.map_err(|_| Failed::Away)?;
            let welcome = async { call.accept_uni().await.ok()?.read_u8().await.ok() };
            match welcome.await {
                Some(_) => Ok(call),
                None if call.close_reason().is_some_and(|e| refused(&e)) => Err(self.unknown()),
                None => Err(Failed::Away),
            }
        };
        let call = tokio::select! {
            made = made => made?,
            _ = never_mind => return Err(Failed::Away),
        };
        *lock(&self.last) = Some(call.clone());
        *now = Some(call.clone());
        Ok(call)
    }

    /// Remembered until the person chooses a PC again: asking once more would change nothing.
    fn unknown(&self) -> Failed {
        if let Some((_, unknown)) = &mut *lock(&self.to) {
            *unknown = true;
        }
        Failed::Unknown
    }
}

fn refused(e: &ConnectionError) -> bool {
    matches!(e, ConnectionError::ApplicationClosed(c) if c.error_code == UNKNOWN.into())
}

/// Answers in place of the PC, in the words of its door.
async fn say(mut browser: TcpStream, failed: Failed) {
    let (status, code) = match failed {
        Failed::Away => ("503 Service Unavailable", "pc_away"),
        Failed::Unknown => ("401 Unauthorized", "phone_unknown"),
    };
    let body = format!(r#"{{"code":"{code}"}}"#);
    // what was asked has to be read, or the browser may miss the answer
    let _ = tokio::time::timeout(Duration::from_millis(200), browser.read(&mut [0; 16 * 1024])).await;
    let answer = format!("HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncache-control: no-store\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
    let _ = browser.write_all(answer.as_bytes()).await;
    let _ = browser.shutdown().await;
}

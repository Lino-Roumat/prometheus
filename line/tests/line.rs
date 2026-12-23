//! A phone and a PC on one line, with networks between them that differ.

use async_trait::async_trait;
use iroh_relay::server::{RelayConfig, Server, ServerConfig};
use prometheus_line::{new_secret, Answers, Guest, Host, State, Stream, Ticket, Ways};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// A PC that says who called, then repeats everything it hears.
#[derive(Default)]
struct Pc(Mutex<Option<Vec<String>>>);

#[async_trait]
impl Answers for Pc {
    fn knows(&self, phone: &str) -> bool {
        self.0.lock().unwrap().as_ref().is_none_or(|known| known.iter().any(|k| k == phone))
    }
    async fn talk(&self, phone: String, mut stream: Stream) {
        stream.write_all(phone.as_bytes()).await.unwrap();
        let (mut hear, mut say) = tokio::io::split(stream);
        let _ = tokio::io::copy(&mut hear, &mut say).await;
        let _ = say.shutdown().await;
    }
}

struct Trial {
    pc: Arc<Pc>,
    host: Host,
    phone: Guest,
}

async fn begin(ways: Ways) -> Trial {
    let pc = Arc::new(Pc::default());
    let host = Host::open(&ways, &new_secret(), pc.clone()).await.unwrap();
    if matches!(ways, Ways::Through(_)) {
        assert!(host.ready(Duration::from_secs(5)).await);
    }
    let phone = Guest::open(&ways, &new_secret(), 0).await.unwrap();
    assert_eq!(phone.state(), State::Nowhere);
    let ticket = Ticket { place: host.place(), code: "abc".into() }.to_string();
    phone.go_to(Some(ticket.parse::<Ticket>().unwrap().place)).await;
    assert_eq!(phone.state(), State::Away);
    Trial { pc, host, phone }
}

async fn call(port: u16, words: &[u8]) -> Vec<u8> {
    let mut browser = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let (mut hear, mut say) = browser.split();
    let mut heard = vec![];
    let speak = async {
        say.write_all(words).await.unwrap();
        say.shutdown().await.unwrap();
    };
    let (_, r) = tokio::join!(speak, hear.read_to_end(&mut heard));
    r.unwrap();
    heard
}

/// The name in front of every answer.
const NAME: usize = 64;

async fn a_line_works(t: &Trial, direct: bool) {
    let small = call(t.phone.port(), b"hello").await;
    assert_eq!(&small[NAME..], b"hello");
    assert_eq!(t.phone.state(), State::Connected { direct });
    // photos and files, several at once
    let large: Vec<u8> = (0..3_000_000u32).map(|n| n as u8).collect();
    let (a, b) = tokio::join!(call(t.phone.port(), &large), call(t.phone.port(), &large));
    assert!(a[NAME..] == large && b[NAME..] == large);
}

#[tokio::test(flavor = "multi_thread")]
async fn directly() {
    let t = begin(Ways::Nearby).await;
    a_line_works(&t, true).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn through_a_meeting_point_that_cannot_read_along() {
    let mut config = ServerConfig::default();
    let mut relay = RelayConfig::new((std::net::Ipv4Addr::LOCALHOST, 0));
    relay.tls = None;
    config.relay = Some(relay);
    let point = Server::spawn(config).await.unwrap();
    let url: iroh::RelayUrl = format!("http://{}", point.http_addr().unwrap()).parse().unwrap();
    let t = begin(Ways::Through(iroh::RelayMap::from_iter([url]))).await;
    a_line_works(&t, false).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn only_phones_the_pc_knows() {
    let t = begin(Ways::Nearby).await;
    let name = String::from_utf8(call(t.phone.port(), b"?").await[..NAME].to_vec()).unwrap();
    let mut open = TcpStream::connect(("127.0.0.1", t.phone.port())).await.unwrap();
    open.write_all(b"a").await.unwrap();
    open.read_exact(&mut [0; NAME + 1]).await.unwrap();

    *t.pc.0.lock().unwrap() = Some(vec!["somebody else".into()]);
    t.host.check();
    // what was going on ends at once, and nothing new begins
    assert_eq!(tokio::time::timeout(Duration::from_secs(2), open.read(&mut [0; 1])).await.unwrap().unwrap_or(0), 0);
    for _ in 0..2 {
        let answer = String::from_utf8(call(t.phone.port(), b"GET / HTTP/1.1\r\n\r\n").await).unwrap();
        assert!(answer.starts_with("HTTP/1.1 401 ") && answer.ends_with(r#"{"code":"phone_unknown"}"#), "{answer}");
    }
    assert_eq!(t.phone.state(), State::Unknown);

    // added again
    *t.pc.0.lock().unwrap() = Some(vec![name]);
    t.phone.go_to(Some(t.host.place())).await;
    assert_eq!(&call(t.phone.port(), b"back").await[NAME..], b"back");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pc_that_is_off_is_said_to_be_away() {
    let t = begin(Ways::Nearby).await;
    call(t.phone.port(), b"hello").await;
    t.host.close().await;
    let since = Instant::now();
    let answer = String::from_utf8(call(t.phone.port(), b"GET / HTTP/1.1\r\n\r\n").await).unwrap();
    assert!(answer.starts_with("HTTP/1.1 503 ") && answer.ends_with(r#"{"code":"pc_away"}"#), "{answer}");
    assert!(since.elapsed() < Duration::from_secs(15));
    assert_eq!(t.phone.state(), State::Away);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_address_on_the_phone_stays_the_same() {
    let phone = Guest::open(&Ways::Nearby, &new_secret(), 0).await.unwrap();
    let port = phone.port();
    let other = Guest::open(&Ways::Nearby, &new_secret(), port).await.unwrap();
    assert_ne!(other.port(), port, "somebody else has it");
    phone.close().await;
    let again = async {
        loop {
            let phone = Guest::open(&Ways::Nearby, &new_secret(), port).await.unwrap();
            if phone.port() == port {
                return;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(5), again).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_phone_that_slept_calls_again() {
    let t = begin(Ways::Nearby).await;
    let mut open = TcpStream::connect(("127.0.0.1", t.phone.port())).await.unwrap();
    open.write_all(b"a").await.unwrap();
    open.read_exact(&mut [0; NAME + 1]).await.unwrap();
    t.phone.afresh().await;
    let mut rest = vec![];
    let _ = open.read_to_end(&mut rest).await;
    assert_eq!(t.phone.state(), State::Away);
    assert_eq!(&call(t.phone.port(), b"here").await[NAME..], b"here");
    assert_eq!(t.phone.state(), State::Connected { direct: true });
}

#[tokio::test(flavor = "multi_thread")]
async fn another_pc_is_chosen_while_the_first_one_does_not_answer() {
    let (gone, t) = (begin(Ways::Nearby).await, begin(Ways::Nearby).await);
    let (old, new) = (gone.host.place(), t.host.place());
    gone.host.close().await;
    t.phone.go_to(Some(old)).await;
    let port = t.phone.port();
    let waiting = tokio::spawn(async move { call(port, b"POST").await });
    tokio::time::sleep(Duration::from_millis(300)).await;
    let before = Instant::now();
    t.phone.go_to(Some(new)).await;
    assert!(before.elapsed() < Duration::from_secs(1), "{:?}", before.elapsed());
    assert_eq!(&call(port, b"here").await[NAME..], b"here");
    let _ = waiting.await;
}

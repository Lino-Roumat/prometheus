//! The web server that phones talk to, however they got here. Every request passes `guard`, and everything except the
//! empty screens themselves needs the key that a phone got when it was added.

use crate::book::Phone;
use crate::roads::Way;
use crate::{screen, seal, Home, Phones};
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Path, Query, Request, State};
use axum::http::{header, HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use axum::middleware::{from_fn, from_fn_with_state, Next};
use axum::response::sse::{Event as Sse, KeepAlive, Sse as Stream};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use prometheus_core::preview::{with_libraries, Previews};
use prometheus_core::problem::{Problem, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::convert::Infallible;
use std::sync::Arc;
use tokio::sync::broadcast::error::RecvError;

/// The name of the cookie with the key, and what keeps it where it belongs.
fn cookie_of(way: &Way) -> (&'static str, &'static str) {
    match way {
        // It only goes from the app to the app, on the phone itself. What Android shows pages with keeps no secure ones there.
        Way::Line(_) => ("prometheus", ""),
        // "__Host-" makes the browser itself refuse to send it anywhere else or without encryption
        Way::Old(_) => ("__Host-prometheus", "Secure; "),
    }
}
/// The longest a browser keeps one. It starts again each time the app is opened.
const COOKIE_LASTS: u32 = 400 * 24 * 60 * 60;
/// A file of 20 MB, as the text that carries it.
const LARGEST: usize = 40 * 1024 * 1024;

pub struct Door {
    phones: Arc<Phones>,
    home: Arc<dyn Home>,
    previews: Previews,
}
type D = State<Arc<Door>>;

pub fn routes(phones: Arc<Phones>, home: Arc<dyn Home>) -> Router {
    let door = Arc::new(Door { phones, home, previews: Previews::default() });
    let inside = Router::new()
        .route("/api/hello", post(hello))
        .route("/api/leave", post(leave))
        .route("/api/call/{name}", post(call))
        .route("/api/programs", post(programs))
        .route("/api/preview", post(preview))
        .route("/api/events", get(events))
        .route("/api/export", get(export))
        .route("/api/file", get(file))
        .route("/preview/{id}", get(page))
        .route_layer(from_fn_with_state(door.clone(), known));
    Router::new()
        .merge(inside)
        .route("/api/pair", post(pair))
        .fallback(show)
        .layer(DefaultBodyLimit::max(LARGEST))
        .layer(from_fn(guard))
        .with_state(door)
}

fn refused(status: StatusCode, code: &str) -> Response {
    (status, Json(Problem::new(code))).into_response()
}

/// Turns away what doesn't come from our own page at our own address, before anything else looks at it.
async fn guard(Extension(way): Extension<Way>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    let text = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
    let host = text("host").unwrap_or_default();
    // where our own page lives: in the app that is an address on the phone itself, whose port differs
    let ours = match &way {
        Way::Line(_) => host.strip_prefix("127.0.0.1:").filter(|port| port.parse::<u16>().is_ok()).map(|_| format!("http://{host}")),
        // the public internet, if someone ever pointed it here, or a website whose name was made to lead here
        Way::Old(address) => (!headers.contains_key("tailscale-funnel-request") && address.split_once("://").is_some_and(|(_, a)| a.eq_ignore_ascii_case(host))).then(|| address.clone()),
    };
    // another website, open in the same browser
    let reads = matches!(*request.method(), Method::GET | Method::HEAD);
    let origin = reads || text("origin") == ours.as_deref();
    let private = request.uri().path().starts_with("/api/") || request.uri().path().starts_with("/preview/");
    let site = !private || text("sec-fetch-site").is_none_or(|s| s == "same-origin");
    if ours.is_none() || !origin || !site {
        return refused(StatusCode::FORBIDDEN, "phone_refused");
    }
    let mut answer = next.run(request).await;
    for (name, value) in [("x-content-type-options", "nosniff"), ("referrer-policy", "no-referrer"), ("cross-origin-resource-policy", "same-origin"), ("cross-origin-opener-policy", "same-origin")] {
        answer.headers_mut().entry(HeaderName::from_static(name)).or_insert(HeaderValue::from_static(value));
    }
    answer
}

/// Only a phone that was added goes on.
async fn known(State(door): D, Extension(way): Extension<Way>, mut request: Request, next: Next) -> Response {
    let Some(phone) = key(&way, request.headers()).and_then(|k| door.phones.owner(k, way.line())) else {
        return refused(StatusCode::UNAUTHORIZED, "phone_unknown");
    };
    request.extensions_mut().insert(phone);
    next.run(request).await
}

fn key<'a>(way: &Way, headers: &'a HeaderMap) -> Option<&'a str> {
    let (name, _) = cookie_of(way);
    let all = headers.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok());
    all.flat_map(|v| v.split(';')).find_map(|c| c.trim().strip_prefix(name)?.strip_prefix('='))
}

fn cookie(way: &Way, key: &str, lasts: u32) -> [(HeaderName, String); 1] {
    let (name, secure) = cookie_of(way);
    [(header::SET_COOKIE, format!("{name}={key}; Path=/; {secure}HttpOnly; SameSite=Strict; Max-Age={lasts}"))]
}

fn reply(r: Result<Value>) -> Response {
    match r {
        Ok(v) => ([(header::CACHE_CONTROL, "no-store")], Json(v)).into_response(),
        Err(p) => (StatusCode::BAD_REQUEST, Json(p)).into_response(),
    }
}

#[derive(Deserialize)]
struct Pair {
    code: String,
    name: String,
}

async fn pair(State(door): D, Extension(way): Extension<Way>, headers: HeaderMap, Json(p): Json<Pair>) -> Response {
    // scanning again with a phone that is already in must not add it twice
    if let Some(phone) = key(&way, &headers).and_then(|k| door.phones.owner(k, way.line())) {
        return reply(Ok(json!({ "name": phone.name })));
    }
    // new phones have the app
    let Some(line) = way.line() else { return reply(Err(Problem::new("phone_code"))) };
    match door.phones.pair(&p.code, line, &p.name) {
        Ok((phone, key)) => (cookie(&way, &key, COOKIE_LASTS), reply(Ok(json!({ "name": phone.name })))).into_response(),
        Err(p) => reply(Err(p)),
    }
}

/// The phone opened the app. Its key starts its long life again.
async fn hello(headers: HeaderMap, Extension(way): Extension<Way>, Extension(phone): Extension<Phone>) -> Response {
    (cookie(&way, key(&way, &headers).unwrap_or_default(), COOKIE_LASTS), reply(Ok(json!({ "name": phone.name })))).into_response()
}

async fn leave(State(door): D, Extension(way): Extension<Way>, Extension(phone): Extension<Phone>) -> Response {
    match door.phones.leave(&phone.id) {
        Ok(()) => (cookie(&way, "", 0), reply(Ok(Value::Null))).into_response(),
        Err(p) => reply(Err(p)),
    }
}

async fn call(State(door): D, Extension(phone): Extension<Phone>, Path(name): Path<String>, Json(args): Json<Value>) -> Response {
    // A phone keeps its own drafts. It cannot acknowledge a save on the PC.
    if name == "recover_drafts" || (name == "set" && args["key"] == "back") {
        return reply(Err(Problem::new("bad_request")));
    }
    let answer = door.home.call(&name, args).await;
    if answer.is_ok() {
        door.phones.elsewhere(Some(&phone.id), &name);
    }
    reply(answer)
}

/// Whether models can run programs. Turning that on or off is for the PC.
async fn programs(State(door): D) -> Response {
    reply(door.home.programs().await.map(|on| json!(on)))
}

#[derive(Deserialize)]
struct Page {
    page: String,
}

async fn preview(State(door): D, Json(p): Json<Page>) -> Response {
    reply(Ok(json!(format!("/preview/{}", door.previews.add(&p.page)))))
}

/// A page a model wrote, closed in: see `seal.rs`.
async fn page(State(door): D, Path(id): Path<String>) -> Response {
    let Some(page) = door.previews.get(&id) else { return StatusCode::NOT_FOUND.into_response() };
    // after closing it in, which reads every word of what the model wrote
    let whole = with_libraries(&seal::close_in(&page), |file| door.home.screen(file));
    let mut answer = whole.into_response();
    for (name, value) in seal::headers() {
        answer.headers_mut().insert(HeaderName::from_static(name), value.parse().expect("a header of our own"));
    }
    answer
}

/// What happens, as it happens. It ends when the phone is removed, or when it missed something:
/// the screen then connects again and reads everything afresh.
async fn events(State(door): D, Extension(phone): Extension<Phone>) -> Response {
    let (news, checked) = (door.phones.news.subscribe(), door.phones.checked.subscribe());
    let here = door.phones.arrive(&phone.id);
    let began = (news, checked, here, phone.id, door.phones.clone());
    let stream = futures_util::stream::unfold(began, |(mut news, mut checked, here, id, phones)| async move {
        loop {
            tokio::select! {
                biased;
                _ = checked.changed() => if !phones.lets_in(&id) { return None },
                heard = news.recv() => match heard {
                    Ok((from, _)) if from.as_ref() == Some(&id) => {}
                    Ok((_, event)) => {
                        let line = Ok::<_, Infallible>(Sse::default().json_data(event).unwrap_or_default());
                        return Some((line, (news, checked, here, id, phones)));
                    }
                    Err(RecvError::Lagged(_) | RecvError::Closed) => return None,
                },
            }
        }
    });
    // something at once, or what lies between could wait for the first news before it says that it is open
    let open = futures_util::stream::iter([Ok(Sse::default().comment("open"))]);
    Stream::new(futures_util::StreamExt::chain(open, stream)).keep_alive(KeepAlive::default()).into_response()
}

/// A file for the phone to keep. It is never opened as a page of ours, whatever is in it.
async fn download(from: tokio::fs::File, name: &str, guard: Option<tempfile::TempDir>) -> Response {
    let encoded: String = name.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    let size = from.metadata().await.map(|m| m.len()).ok();
    let kept = futures_util::StreamExt::map(tokio_util::io::ReaderStream::new(from), move |part| {
        let _ = &guard;
        part
    });
    let mut answer = Body::from_stream(kept).into_response();
    let headers = answer.headers_mut();
    for (name, value) in [
        (header::CONTENT_TYPE, "application/octet-stream".into()),
        (header::CONTENT_DISPOSITION, format!("attachment; filename*=UTF-8''{encoded}")),
        (header::CONTENT_SECURITY_POLICY, "sandbox; default-src 'none'".into()),
        (header::CACHE_CONTROL, "no-store".into()),
    ] {
        headers.insert(name, value.parse().expect("plain letters"));
    }
    if let Some(size) = size {
        headers.insert(header::CONTENT_LENGTH, size.into());
    }
    answer
}

async fn export(State(door): D) -> Response {
    let work = async {
        let folder = tempfile::tempdir()?;
        let zip = folder.path().join("all.zip");
        door.home.export(&zip).await?;
        Ok((tokio::fs::File::open(zip).await?, folder))
    };
    match work.await {
        Ok((file, folder)) => download(file, "Prometheus chats.zip", Some(folder)).await,
        Err(p) => reply(Err(p)),
    }
}

#[derive(Deserialize)]
struct Made {
    id: String,
    path: String,
}

/// A page, a picture or a text the agent made.
async fn file(State(door): D, Query(m): Query<Made>) -> Response {
    let open = async {
        let at = door.home.file_of(&m.id, &m.path)?;
        let name = at.file_name().unwrap_or_default().to_string_lossy().into_owned();
        Ok((tokio::fs::File::open(&at).await?, name))
    };
    match open.await {
        Ok((file, name)) => download(file, &name, None).await,
        Err(p) => reply(Err(p)),
    }
}

/// The screens themselves. There is nothing of the person in them, so a phone may see them before it is added.
async fn show(State(door): D, request: Request) -> Response {
    if !matches!(*request.method(), Method::GET | Method::HEAD) {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    match screen::file(&*door.home, request.uri().path()) {
        Some((headers, body)) => (headers, body).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}


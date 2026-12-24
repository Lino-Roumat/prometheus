//! Windows for the pages and web apps the agent made. A program that makes windows of its own needs none
//! of this, see `core/src/agent/apps.rs`.
//!
//! Such a window reaches its own page and nothing else: no other server on this PC, and the internet only
//! when the Play button said so. It can't call Prometheus either, see `from_the_screen` in main.rs.

use crate::{core, Core, Updates};
use prometheus_core::agent::apps::{Now, Opened, Shows};
use prometheus_core::agent::page;
use prometheus_core::events::Event;
use prometheus_core::problem::{Problem, Result};
use prometheus_core::App;
use serde_json::json;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{http, AppHandle, Manager, State, Url, WebviewUrl, WebviewWindowBuilder, Window, WindowEvent};

pub const SCREEN: &str = "main";
const MARK: &str = "app-";
/// Where a page without a server is, for its own window only.
const FILES: &str = "play.localhost";

/// The folders the open windows show, by the name of the window.
#[derive(Default)]
pub struct Folders(Mutex<HashMap<String, PathBuf>>);

/// Opens what a step offered, or brings it to the front.
#[tauri::command]
pub async fn play(updates: State<'_, Updates>, app: AppHandle, core_: State<'_, Core>, id: String) -> Result<()> {
    let _running = updates.calls.try_read().map_err(|_| Problem::new("update_busy"))?;
    let core = core(&core_)?;
    let Some(opened) = core.play(&id).await? else { return Ok(()) };
    if opened.shows == Shows::Own {
        return Ok(());
    }
    if let Err(e) = window(&app, opened) {
        let _ = core.call("close_app", json!({ "id": id })).await;
        return Err(Problem::new("cannot_run").detail(e.to_string()));
    }
    Ok(())
}

fn window(app: &AppHandle, o: Opened) -> tauri::Result<()> {
    let label = format!("{MARK}{}", o.step);
    if let Some(there) = app.get_webview_window(&label) {
        there.unminimize()?;
        return there.set_focus();
    }
    let (host, port, way) = match &o.shows {
        Shows::Files { root, page } => {
            app.state::<Folders>().0.lock().unwrap().insert(label.clone(), root.clone());
            (FILES, None, format!("/{page}"))
        }
        Shows::Server { port, way } => ("localhost", Some(*port), way.clone()),
        Shows::Own => return Ok(()),
    };
    let mut address = Url::parse(&format!("http://{host}{way}")).map_err(|_| tauri::Error::InvalidWebviewUrl("the page"))?;
    address.set_port(port).map_err(|()| tauri::Error::InvalidWebviewUrl("the page"))?;
    let mine = address.origin();
    // the same words as in tauri.conf.json, where they are explained in core/src/preview.rs
    let mut how = String::from("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --webrtc-ip-handling-policy=disable_non_proxied_udp");
    if !o.internet {
        how.push_str(" --proxy-server=http://127.0.0.1:1 --proxy-bypass-list=<-loopback>");
        if let Some(port) = port {
            how.push_str(&format!(";localhost:{port};127.0.0.1:{port}"));
        }
    }
    if let Some(port) = crate::check_port() {
        how.push_str(&format!(" --remote-debugging-port={}", port + 1));
    }
    // what an app keeps is its own, and windows that share a place must be started with the same words
    let keeps = format!("{}{}", port.map_or("page".into(), |p| p.to_string()), if o.internet { "-internet" } else { "" });
    WebviewWindowBuilder::new(app, &label, WebviewUrl::External(address))
        .title(&o.name)
        .inner_size(1100.0, 760.0)
        .center()
        .prevent_overflow()
        .data_directory(kept(app)?.join(&o.project).join(keeps))
        .additional_browser_args(&how)
        .zoom_hotkeys_enabled(true)
        .on_navigation(move |to| to.origin() == mine || ["about", "blob"].contains(&to.scheme()))
        .build()
        .map(drop)
}

/// A page's window asks for a file of its project.
pub fn file(app: &AppHandle, label: &str, address: &http::Uri) -> http::Response<Vec<u8>> {
    let root = app.state::<Folders>().0.lock().unwrap().get(label).cloned();
    let found = root.and_then(|r| page::file(&r, address.path()));
    let answer = http::Response::builder().header("cache-control", "no-store").header("x-content-type-options", "nosniff");
    match found {
        Some((data, kind)) => answer.header("content-type", kind).body(data),
        None => answer.status(404).body(vec![]),
    }
    .expect("fixed headers")
}

/// Closed on the screen or on a phone, or its server ended.
pub fn heard(app: &AppHandle, e: &Event) {
    if let Event::App { step, now: Now::Closed, .. } = e {
        if let Some(window) = app.get_webview_window(&format!("{MARK}{step}")) {
            let _ = window.destroy();
        }
    }
}

/// Closing the window ends the app, and closing Prometheus ends them all.
pub fn closed(window: &Window, event: &WindowEvent) {
    let WindowEvent::Destroyed = event else { return };
    let app = window.app_handle().clone();
    if window.label() == SCREEN {
        for (_, other) in app.webview_windows().into_iter().filter(|(label, _)| label != SCREEN) {
            let _ = other.destroy();
        }
        return;
    }
    let Some(step) = window.label().strip_prefix(MARK).map(String::from) else { return };
    app.state::<Folders>().0.lock().unwrap().remove(window.label());
    tauri::async_runtime::spawn(async move {
        if let Ok(core) = app.state::<Core>().inner() {
            let _ = core.call("close_app", json!({ "id": step })).await;
        }
    });
}

fn kept(app: &AppHandle) -> tauri::Result<PathBuf> {
    Ok(app.path().app_local_data_dir()?.join("apps"))
}

/// Forgets what the apps of deleted projects kept. At start, when no window has it open.
pub async fn tidy(app: &AppHandle, core: &App) {
    let Ok(projects) = core.call("projects", json!({})).await else { return };
    let known: Vec<&str> = projects.as_array().into_iter().flatten().filter_map(|p| p["id"].as_str()).collect();
    for folder in kept(app).ok().and_then(|k| std::fs::read_dir(k).ok()).into_iter().flatten().flatten() {
        if !known.contains(&folder.file_name().to_string_lossy().as_ref()) {
            let _ = std::fs::remove_dir_all(folder.path());
        }
    }
}

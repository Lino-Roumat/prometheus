//! The Windows app around the core: one window, and the few things only the computer can do.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod keys;

use prometheus_core::models::Addresses;
use prometheus_core::problem::{Problem, Result};
use prometheus_core::{App, Config};
use serde_json::Value;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_window_state::StateFlags;

/// The core, or the reason it could not open the saved data. The window opens either way, to say so.
type Core = Result<App>;

fn core(c: &Core) -> Result<&App> {
    c.as_ref().map_err(Clone::clone)
}

#[tauri::command]
async fn call(core_: State<'_, Core>, name: String, args: Value) -> Result<Value> {
    core(&core_)?.call(&name, args).await
}

/// Asks where to save, then writes everything there. None when the person changed their mind.
#[tauri::command]
async fn export(app: AppHandle, core_: State<'_, Core>) -> Result<Option<usize>> {
    let (send, chosen) = tokio::sync::oneshot::channel();
    app.dialog().file().set_file_name("Prometheus chats.zip").add_filter("Zip", &["zip"]).save_file(move |p| drop(send.send(p)));
    let Some(path) = chosen.await.ok().flatten().and_then(|p| p.into_path().ok()) else { return Ok(None) };
    core(&core_)?.export(&path).await.map(Some)
}

#[tauri::command]
fn open_copies(app: AppHandle, core_: State<'_, Core>) -> Result<()> {
    let dir = core(&core_)?.copies_dir();
    std::fs::create_dir_all(dir)?;
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|e| Problem::new("files").detail(e.to_string()))
}

/// Links come from what a model wrote, so only web and mail addresses are ever opened.
#[tauri::command]
fn open_link(app: AppHandle, url: String) -> Result<()> {
    if !["https://", "http://", "mailto:"].iter().any(|s| url.to_lowercase().starts_with(s)) {
        return Err(Problem::new("bad_link"));
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| Problem::new("bad_link").detail(e.to_string()))
}

#[tauri::command]
fn ready(window: WebviewWindow) {
    let _ = window.show();
    let _ = window.set_focus();
    // lets the check after each build see that the screen really came up
    if let Some(file) = std::env::var_os("PROMETHEUS_READY_FILE") {
        let _ = std::fs::write(file, "ready");
    }
}

#[tauri::command]
fn minimize(window: WebviewWindow) {
    let _ = window.minimize();
}

#[tauri::command]
fn maximize(window: WebviewWindow) {
    let _ = if window.is_maximized().unwrap_or(false) { window.unmaximize() } else { window.maximize() };
}

#[tauri::command]
fn close(window: WebviewWindow) {
    let _ = window.close();
}

fn main() {
    tauri::Builder::default()
        // a second start brings the open window forward: two apps on the same data would disturb each other
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_window_state::Builder::default().with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED).build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let handle = app.handle().clone();
            let config = Config {
                folder: app.path().app_data_dir()?,
                secrets: Arc::new(keys::WindowsKeys),
                addresses: Addresses::default(),
                tell: Arc::new(move |e| drop(handle.emit_to("main", "core", e))),
            };
            let core: Core = tauri::async_runtime::block_on(async { App::open(config) });
            app.manage(core);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![call, export, open_copies, open_link, ready, minimize, maximize, close])
        .build(tauri::generate_context!())
        .expect("the window could not be made")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                if let Ok(core) = app.state::<Core>().inner() {
                    tauri::async_runtime::block_on(core.close());
                }
            }
        });
}

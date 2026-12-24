//! What phones need from this PC: the core, the screens, and a PC that stays awake and on.

use crate::play::SCREEN;
use crate::{core, Core, Fenced, Updates};
use async_trait::async_trait;
use prometheus_core::problem::{Problem, Result};
use prometheus_phone::{Home, Phones};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{mpsc, Arc};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, State, Window, WindowEvent};
use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};

/// These two are the only words outside src/text: the icon beside the clock is there without the screen.
const OPEN: &str = "Open Prometheus";
const QUIT: &str = "Quit";
const TRAY: &str = "phones";

pub struct Pc {
    app: AppHandle,
    awake: mpsc::Sender<bool>,
}

/// Whether closing the window only hides it.
#[derive(Default)]
pub struct StaysOn(AtomicBool);

impl Pc {
    pub fn new(app: AppHandle) -> Self {
        let (awake, wanted) = mpsc::channel();
        // Windows remembers this wish for as long as the thread that made it lives
        std::thread::spawn(move || {
            for on in wanted {
                unsafe { SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS }) };
            }
        });
        Pc { app, awake }
    }
}

#[async_trait]
impl Home for Pc {
    async fn call(&self, name: &str, args: Value) -> Result<Value> {
        let updates = self.app.state::<Updates>();
        let _running = updates.calls.try_read().map_err(|_| Problem::new("update_busy"))?;
        core(self.app.state::<Core>().inner())?.call(name, args).await
    }

    async fn export(&self, to: &Path) -> Result<usize> {
        let updates = self.app.state::<Updates>();
        let _running = updates.calls.try_read().map_err(|_| Problem::new("update_busy"))?;
        core(self.app.state::<Core>().inner())?.export(to).await
    }

    fn file_of(&self, message: &str, path: &str) -> Result<PathBuf> {
        core(self.app.state::<Core>().inner())?.file_of(message, path)
    }

    async fn programs(&self) -> Result<bool> {
        let fenced = self.app.state::<Arc<Fenced>>().inner().clone();
        tokio::task::spawn_blocking(move || prometheus_core::agent::runner::Runner::ready(&*fenced)).await.map_err(|e| Problem::new("fence").detail(e.to_string()))
    }

    fn screen(&self, path: &str) -> Option<Vec<u8>> {
        screen_file(&self.app, path)
    }

    fn keep(&self, awake: bool, running: bool) {
        let _ = self.awake.send(awake);
        self.app.state::<StaysOn>().0.store(running, Relaxed);
        let app = self.app.clone();
        let _ = self.app.run_on_main_thread(move || beside_the_clock(&app, running));
    }
}

/// A file of the interface. For one that isn't there the app hands out its first page instead.
pub fn screen_file(app: &AppHandle, path: &str) -> Option<Vec<u8>> {
    let file = app.asset_resolver().get(path.into())?;
    (path == "index.html" || !file.mime_type.starts_with("text/html")).then_some(file.bytes)
}

/// The way back to a hidden window, and the way to really close it.
fn beside_the_clock(app: &AppHandle, wanted: bool) {
    if !wanted {
        // a hidden window could not be found again without it
        if app.remove_tray_by_id(TRAY).is_some() {
            show(app);
        }
        return;
    }
    if app.tray_by_id(TRAY).is_some() {
        return;
    }
    let make = || -> tauri::Result<()> {
        let menu = Menu::with_items(app, &[&MenuItem::with_id(app, "open", OPEN, true, None::<&str>)?, &MenuItem::with_id(app, "quit", QUIT, true, None::<&str>)?])?;
        let mut tray = TrayIconBuilder::with_id(TRAY).tooltip("Prometheus").menu(&menu).show_menu_on_left_click(false);
        if let Some(icon) = app.default_window_icon() {
            tray = tray.icon(icon.clone());
        }
        tray.on_menu_event(|app, e| if e.id() == "quit" { app.exit(0) } else { show(app) })
            .on_tray_icon_event(|tray, e| {
                if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                    show(tray.app_handle());
                }
            })
            .build(app)?;
        Ok(())
    };
    if make().is_err() {
        app.state::<StaysOn>().0.store(false, Relaxed);
    }
}

pub fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(SCREEN) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Closing the window leaves Prometheus on for the phones, when the person wants that.
pub fn closing(window: &Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event {
        if window.label() == SCREEN && window.state::<StaysOn>().0.load(Relaxed) {
            api.prevent_close();
            let _ = window.hide();
        }
    }
}

/// Everything about phones that the Settings ask for, see `Ask` in `phone/src/lib.rs`.
#[tauri::command]
pub async fn phones(phones: State<'_, Arc<Phones>>, what: Value) -> Result<Value> {
    phones.ask(what).await
}

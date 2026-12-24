//! New versions of this app: what the core knows about them, and closing for the installer. See core/src/update.

use crate::{core, Core};
use prometheus_core::events::Event;
use prometheus_core::problem::{Problem, Result};
use prometheus_core::update::{self, GitHub, Update};
use std::ops::Deref;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::RwLock;

/// How long a restart waits for something small that is still being saved.
const PATIENCE: Duration = Duration::from_secs(5);

pub struct Updates {
    inner: Arc<update::Updates>,
    /// Everything that saves something holds this for reading, so that nothing begins while the installer starts.
    pub calls: RwLock<()>,
}

impl Updates {
    pub fn new(app: &AppHandle, folder: PathBuf) -> Self {
        let screen = app.clone();
        let tell = Arc::new(move |e: Event| drop(screen.emit_to("main", "core", e)));
        Updates { inner: Arc::new(update::Updates::new(folder, Arc::new(GitHub), tell)), calls: RwLock::default() }
    }
}

impl Deref for Updates {
    type Target = update::Updates;
    fn deref(&self) -> &update::Updates {
        &self.inner
    }
}

/// Gets new versions in the background, for as long as the person wants that.
pub fn keep_looking(app: &AppHandle) {
    let updates = app.state::<Updates>().inner.clone();
    let app = app.clone();
    tauri::async_runtime::spawn(updates.keep_looking(move || app.state::<Core>().as_ref().is_ok_and(|c| c.wants_updates())));
}

#[tauri::command]
pub fn update(updates: State<'_, Updates>) -> Update {
    updates.now()
}

/// Looks for a new version because the person asked. The screen hears how it goes.
#[tauri::command]
pub async fn check_update(updates: State<'_, Updates>) -> Result<()> {
    updates.look(true).await;
    Ok(())
}

#[tauri::command]
pub fn seen_update(updates: State<'_, Updates>) {
    updates.seen();
}

/// Copies the data, starts the installer of the version that is ready, and closes. The installer opens the app again.
#[tauri::command]
pub async fn install_update(app: AppHandle, core_: State<'_, Core>, updates: State<'_, Updates>) -> Result<()> {
    let core = core(&core_)?;
    let _exclusive = tokio::time::timeout(PATIENCE, updates.calls.write()).await.map_err(|_| Problem::new("update_busy"))?;
    core.backup_for_update().await?;
    updates.start()?;
    app.exit(0);
    Ok(())
}

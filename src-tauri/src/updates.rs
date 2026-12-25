//! New versions of this app: telling every screen about them, and closing for the installer. See core/src/update.

use crate::{core, Core};
use prometheus_core::problem::{Problem, Result};
use prometheus_core::update::{GitHub, Updates};
use prometheus_phone::Phones;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tokio::sync::{RwLock, RwLockReadGuard};

/// How long a restart waits for something small that is still being saved.
const PATIENCE: Duration = Duration::from_secs(5);
/// How long the app stays after it said that it closes: the phone that asked for it hears that much.
const LAST_WORDS: Duration = Duration::from_millis(700);

/// Everything that saves something holds this for reading, so that nothing begins while the installer starts.
#[derive(Default)]
pub struct Calls(Arc<RwLock<()>>);

impl Calls {
    pub fn begin(&self) -> Result<RwLockReadGuard<'_, ()>> {
        self.0.try_read().map_err(|_| Problem::new("update_busy"))
    }
}

pub fn new(app: &AppHandle, folder: PathBuf) -> Arc<Updates> {
    let app = app.clone();
    let tell = Arc::new(move |e| {
        if let Some(phones) = app.try_state::<Arc<Phones>>() {
            phones.heard(e);
        }
    });
    Arc::new(Updates::new(folder, Arc::new(GitHub), tell))
}

/// Gets new versions in the background, for as long as the person wants that.
pub fn keep_looking(app: &AppHandle, updates: Arc<Updates>) {
    let app = app.clone();
    tauri::async_runtime::spawn(updates.keep_looking(move || app.state::<Core>().as_ref().is_ok_and(|c| c.wants_updates())));
}

/// Copies the data, starts the installer of the version that is ready, and closes. The installer opens the app again.
pub async fn install(app: AppHandle) -> Result<()> {
    let work = async move {
        let calls = app.state::<Calls>().0.clone();
        let calm = async { tokio::time::timeout(PATIENCE, calls.write_owned()).await.map_err(|_| Problem::new("update_busy")) };
        let calm = core(app.state::<Core>().inner())?.install_update(calm).await?;
        tauri::async_runtime::spawn(async move {
            let _calm = calm;
            tokio::time::sleep(LAST_WORDS).await;
            app.exit(0);
        });
        Ok(())
    };
    // to its end, also when the phone that asked is out of reach meanwhile
    tauri::async_runtime::spawn(work).await.unwrap_or_else(|e| Err(Problem::new("unexpected").detail(e.to_string())))
}

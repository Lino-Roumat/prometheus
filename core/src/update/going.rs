//! Closing for the version that is ready. Whoever asks for it, on the PC or on a phone, it goes the same way: every
//! screen notes what is open in it, everything saved is copied, and the installer starts.

use super::Updates;
use crate::problem::{Problem, Result};
use crate::{backup, App};
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::Instant;

/// How long the screen of this PC gets to note where the person is. Without a fresh save the app stays open.
const NOTING: Duration = Duration::from_secs(3);

impl App {
    pub fn updates(&self) -> &Arc<Updates> {
        &self.answers.toolbox.updates
    }

    /// Whether new versions of Prometheus come by themselves.
    pub fn wants_updates(&self) -> bool {
        super::wanted(&self.store).unwrap_or(false)
    }

    /// Starts the installer of the version that is ready. The app has to close right after, and opens again by
    /// itself. `calm` waits until nothing is being saved, and what it gives back keeps it that way.
    pub async fn install_update<T>(&self, calm: impl Future<Output = Result<T>>) -> Result<T> {
        self.idle()?;
        let request = self.updates().leave()?;
        let work = async {
            self.noted(&request).await?;
            let calm = calm.await?;
            self.copy_for_update().await?;
            self.updates().start()?;
            Ok(calm)
        };
        let done = work.await;
        if done.is_err() {
            self.updates().stay();
        }
        done
    }

    /// The screen of this PC hears that the app closes, and saves what is open and typed there.
    async fn noted(&self, request: &str) -> Result<()> {
        let until = Instant::now() + NOTING;
        while Instant::now() < until {
            if let Some(back) = self.store.setting("back")? {
                if back["request"] == request && back["words"].is_object() {
                    return if back["attachments"] == true { Err(Problem::new("update_files")) } else { Ok(()) };
                }
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        Err(Problem::new("update_drafts"))
    }

    fn idle(&self) -> Result<()> {
        if self.answers.busy_chats().is_empty() { Ok(()) } else { Err(Problem::new("update_busy")) }
    }

    async fn copy_for_update(&self) -> Result<()> {
        self.idle()?;
        let (store, dir) = (self.store.clone(), self.copies_dir.clone());
        let made = tokio::task::spawn_blocking(move || backup::before_update(&store, &dir)).await;
        if !matches!(made, Ok(Ok(true))) {
            return Err(Problem::new("update_backup"));
        }
        self.idle()
    }
}

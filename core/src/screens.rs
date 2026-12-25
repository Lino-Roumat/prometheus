//! Asking the screens for something only they can do, such as finding what models made or opening a page. Any screen
//! that is open answers, and the first one counts.

use crate::events::{Event, Tell};
use crate::store::new_id;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::oneshot;

pub struct Screens<T>(Mutex<HashMap<String, oneshot::Sender<T>>>);

impl<T> Default for Screens<T> {
    fn default() -> Self {
        Screens(Mutex::default())
    }
}

impl<T> Screens<T> {
    /// `event` gets the name to answer by. None when no screen answered in time.
    pub async fn ask(&self, tell: &Tell, patience: Duration, event: impl FnOnce(String) -> Event) -> Option<T> {
        let (id, (send, answer)) = (new_id(), oneshot::channel());
        self.0.lock().unwrap_or_else(|e| e.into_inner()).insert(id.clone(), send);
        tell(event(id.clone()));
        let answer = tokio::time::timeout(patience, answer).await;
        self.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
        answer.ok()?.ok()
    }

    pub fn answer(&self, ask: &str, said: T) {
        if let Some(send) = self.0.lock().unwrap_or_else(|e| e.into_inner()).remove(ask) {
            let _ = send.send(said);
        }
    }
}

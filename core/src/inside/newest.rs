//! "Update yourself": getting a newer Prometheus because the person asked in a conversation.

use super::{broke, with, Did, Inside};
use crate::update::{Stage, CURRENT};
use serde_json::{json, Value};

impl Inside {
    /// Looks for a newer version and gets it. Restarting stays with the person: it would cut this very answer off.
    pub async fn newest(&self, shown: &Value) -> Did {
        let updates = &self.all.toolbox.updates;
        let _ = updates.look_now().await;
        match updates.now().stage {
            Stage::Ready { version } => {
                let said = format!("This is Prometheus {CURRENT}. Version {version} is on this PC now, but it is not installed yet: Prometheus has to restart for it. The button for that is under your answer. Say in one sentence that version {version} is ready and that they press the button under your answer.");
                Ok((said, with(shown, json!({ "names": [version] }))))
            }
            Stage::Trouble { problem } => Err(broke(problem)),
            _ => Ok((format!("Version {CURRENT} is the newest version of Prometheus, so there is nothing to install."), with(shown, json!({ "names": [CURRENT], "same": true })))),
        }
    }
}

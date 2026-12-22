//! Questions to the person about a step that waits for their yes.

use crate::problem::{Problem, Result};
use crate::tools::Reply;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;
use tokio::sync::oneshot;

#[derive(Default)]
pub struct Asking(Mutex<HashMap<String, (String, oneshot::Sender<Reply>)>>);

/// An open question. Closed when the answer is stopped.
pub struct Question<'a> {
    all: &'a Asking,
    step: String,
    reply: oneshot::Receiver<Reply>,
}

impl Asking {
    pub fn open(&self, chat: &str, step: &str) -> Question<'_> {
        let (send, reply) = oneshot::channel();
        self.0.lock().unwrap().insert(step.into(), (chat.into(), send));
        Question { all: self, step: step.into(), reply }
    }

    pub fn all(&self) -> Vec<Open> {
        self.0.lock().unwrap().iter().map(|(step, (chat, _))| Open { step: step.clone(), chat: chat.clone() }).collect()
    }

    pub fn reply(&self, step: &str, reply: Reply) -> Result<()> {
        let (_, question) = self.0.lock().unwrap().remove(step).ok_or_else(|| Problem::new("not_asking"))?;
        question.send(reply).map_err(|_| Problem::new("not_asking"))
    }
}

/// A step that waits for the person, and its chat.
#[derive(Serialize)]
pub struct Open {
    pub step: String,
    pub chat: String,
}

impl Question<'_> {
    /// Silence is never a yes.
    pub async fn wait(mut self) -> Reply {
        (&mut self.reply).await.unwrap_or_default()
    }
}

impl Drop for Question<'_> {
    fn drop(&mut self) {
        self.all.0.lock().unwrap().remove(&self.step);
    }
}

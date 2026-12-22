//! Questions to the person about a step that waits for their yes.

use crate::problem::{Problem, Result};
use crate::tools::Reply;
use std::collections::HashMap;
use std::sync::Mutex;
use tokio::sync::oneshot;

#[derive(Default)]
pub struct Asking(Mutex<HashMap<String, oneshot::Sender<Reply>>>);

/// An open question. Closed when the answer is stopped.
pub struct Question<'a> {
    all: &'a Asking,
    step: String,
    reply: oneshot::Receiver<Reply>,
}

impl Asking {
    pub fn open(&self, step: &str) -> Question<'_> {
        let (send, reply) = oneshot::channel();
        self.0.lock().unwrap().insert(step.into(), send);
        Question { all: self, step: step.into(), reply }
    }

    pub fn reply(&self, step: &str, reply: Reply) -> Result<()> {
        let question = self.0.lock().unwrap().remove(step).ok_or_else(|| Problem::new("not_asking"))?;
        question.send(reply).map_err(|_| Problem::new("not_asking"))
    }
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

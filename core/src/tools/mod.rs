//! What a model can do besides writing. A tool is one file that implements `Tool`, one line in
//! `Toolbox::offered`, and the words for its steps in `src/steps/kinds.tsx`.

pub use crate::store::StepState;
pub use crate::wire::ToolSpec;

use crate::models::Model;
use crate::problem::Result;
use crate::store::{Chat, Store};
use crate::web::{self, Web};
use async_trait::async_trait;
use serde_json::Value;
use std::sync::Arc;

#[async_trait]
pub trait Tool: Send + Sync {
    /// What the model is told: a name, when to use it, and its inputs.
    fn spec(&self) -> ToolSpec;

    /// Words added to the instructions of the chat while this tool is offered.
    fn hint(&self) -> String {
        String::new()
    }

    /// How many times in a row a model may ask for tools in one answer.
    fn rounds(&self) -> usize {
        8
    }

    /// It can run at the same time as others that say so too.
    fn alongside(&self) -> bool {
        false
    }

    /// What the screen shows before the tool has done anything.
    fn starting(&self, _inputs: &Value) -> Value {
        Value::Null
    }

    /// Does the work. `inputs` is always an object, but what is in it is the model's and must be checked.
    /// The work is dropped at any point when the person presses Stop.
    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome;
}

/// Where a tool is being used.
pub struct At<'a> {
    pub chat_id: &'a str,
    pub message_id: &'a str,
    pub(crate) show: &'a (dyn Fn(Value) + Send + Sync),
}

impl At<'_> {
    /// Replaces what the screen shows of this step. It is saved each time, so not for every small change.
    pub fn show(&self, shown: Value) {
        (self.show)(shown);
    }
}

/// How the use of a tool ended.
#[derive(Debug, Clone)]
pub struct Outcome {
    pub state: StepState,
    /// For the model.
    pub said: String,
    /// For the screen, saved with the step.
    pub shown: Value,
    /// What later questions tell the model instead of `said`, for results that are long and soon useless.
    pub later: Option<String>,
}

impl Outcome {
    pub fn done(said: impl Into<String>, shown: Value) -> Outcome {
        Outcome { state: StepState::Done, said: said.into(), shown, later: None }
    }
    /// The model is told and goes on.
    pub fn failed(said: impl Into<String>, shown: Value) -> Outcome {
        Outcome { state: StepState::Failed, ..Outcome::done(said, shown) }
    }
    pub fn later(mut self, said: impl Into<String>) -> Outcome {
        self.later = Some(said.into());
        self
    }
}

pub type Tools = Vec<Arc<dyn Tool>>;

/// Decides what a model may use in an answer.
pub struct Toolbox {
    /// Given to every model that can use tools.
    pub always: Tools,
    pub web: Arc<Web>,
    pub store: Arc<Store>,
}

impl Toolbox {
    pub fn offered(&self, chat: &Chat, model: &Model) -> Result<Tools> {
        if !model.tools {
            return Ok(vec![]);
        }
        let mut tools = self.always.clone();
        if chat.web {
            tools.extend(web::offered(&self.web, &self.store, model));
        }
        Ok(tools)
    }
}

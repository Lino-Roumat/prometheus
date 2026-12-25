//! What a model can do besides writing. A tool is one file that implements `Tool`, one line in
//! `Toolbox::offered`, and the words for its steps in `src/steps/kinds.tsx`.

pub(crate) mod calculate;

pub use crate::store::StepState;
pub use calculate::{Calculate, CALCULATE};
pub use crate::wire::ToolSpec;

use crate::agent::Agent;
use crate::github::GitHub;
use crate::chat::MAX;
use crate::models::{Model, Place};
use crate::problem::Result;
use crate::store::{Chat, Store};
use crate::update::Updates;
use crate::web::{self, Web};
use async_trait::async_trait;
use futures_util::future::BoxFuture;
use serde::Deserialize;
use serde_json::Value;
use std::sync::Arc;

/// What it means when a model used a tool, for Max, which goes over the work again. See chat/max/mod.rs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Deed {
    /// It found something out, or showed something. Nothing is different.
    Looked,
    /// It ran something in the project's folder, such as its tests.
    Ran,
    /// It changed files of the project, which can be looked over and repaired.
    Made,
    /// Anything else. It is done once, and not again.
    Acted,
}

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

    fn deed(&self) -> Deed {
        if self.alongside() { Deed::Looked } else { Deed::Acted }
    }

    /// Asking for exactly the same again makes sense, such as looking whether something has ended.
    fn repeats(&self) -> bool {
        false
    }

    /// The person's files are its place to write, so whole files don't belong in the answer.
    fn writes_files(&self) -> bool {
        false
    }

    /// What the screen shows before the tool has done anything.
    fn starting(&self, _inputs: &Value) -> Value {
        Value::Null
    }

    /// Does the work. `inputs` is always an object, but what is in it is the model's and must be checked.
    /// The work is dropped at any point when the person presses Stop.
    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome;

    /// Called once when the answer is over, however it ended and whether the tool was used or not.
    async fn ended(&self, _message_id: &str) {}
}

/// Where a tool is being used.
pub struct At<'a> {
    pub chat_id: &'a str,
    pub message_id: &'a str,
    /// About how many letters of a result the model can take in without losing the rest of its work.
    pub room: usize,
    pub(crate) show: &'a (dyn Fn(Value) + Send + Sync),
    pub(crate) ask: &'a (dyn Fn(Value) -> BoxFuture<'a, Reply> + Send + Sync),
}

/// What the person answered to a question about a step.
#[derive(Deserialize, Debug, Clone, Default)]
pub struct Reply {
    pub yes: bool,
    /// What to do instead, in their words.
    #[serde(default)]
    pub words: String,
    /// The ones they chose, counted from 0, when the question was a list. None means all of it.
    #[serde(default)]
    pub picked: Option<Vec<usize>>,
    /// What the step shows now, when the answer changed that.
    #[serde(skip)]
    pub shown: Option<Value>,
}

impl At<'_> {
    /// Replaces what the screen shows of this step. It is saved each time, so not for every small change.
    pub fn show(&self, shown: Value) {
        (self.show)(shown);
    }

    /// Shows the question and waits until the person answers, however long that takes.
    pub async fn ask(&self, shown: Value) -> Reply {
        (self.ask)(shown).await
    }
}

/// What happens in the answer after a tool was used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// The model reads what was found and goes on.
    GoOn,
    /// What the tool put on the screen is the answer. The model says nothing more, and nobody waits for that.
    Over,
    /// The person had their say, so the model goes on in an answer of its own, under theirs.
    Anew,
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
    pub next: Next,
}

impl Outcome {
    pub fn done(said: impl Into<String>, shown: Value) -> Outcome {
        Outcome { state: StepState::Done, said: said.into(), shown, later: None, next: Next::GoOn }
    }
    /// The model is told and goes on.
    pub fn failed(said: impl Into<String>, shown: Value) -> Outcome {
        Outcome { state: StepState::Failed, ..Outcome::done(said, shown) }
    }
    /// What the person said instead is kept in the step as `words`.
    pub fn refused(reply: &Reply, mut shown: Value) -> Outcome {
        let words = match reply.words.trim() {
            "" => "The person said no, so nothing was done. Do not try the same in another way. Go on without it, or say what you need and why.".into(),
            w => {
                if let Some(s) = shown.as_object_mut() {
                    s.insert("words".into(), w.into());
                }
                format!("The person said no, so nothing was done. They said: {w}")
            }
        };
        Outcome { state: StepState::Refused, ..Outcome::done(words, shown) }
    }
    pub fn later(mut self, said: impl Into<String>) -> Outcome {
        self.later = Some(said.into());
        self
    }
    pub fn next(mut self, next: Next) -> Outcome {
        self.next = next;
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
    pub agent: Arc<Agent>,
    pub github: Arc<GitHub>,
    pub updates: Arc<Updates>,
}

impl Toolbox {
    pub fn offered(&self, chat: &Chat, model: &Model) -> Result<Tools> {
        if !model.tools {
            return Ok(vec![]);
        }
        let mut tools = self.always.clone();
        if chat.web {
            tools.extend(web::offered(&self.web, &self.store, model, chat.effort == MAX && model.place == Place::Local));
        }
        let project = chat.project_id.as_ref().map(|id| self.store.project(id)).transpose()?;
        let session = project.as_ref().map(|p| self.agent.session(p)).transpose()?.flatten();
        let place = project.as_ref().zip(session.as_ref());
        if let Some((project, session)) = place {
            tools.extend(self.agent.tools(session, chat));
            tools.extend(self.github.tools(project, session));
        }
        tools.extend(self.github.keeping(place));
        Ok(tools)
    }
}

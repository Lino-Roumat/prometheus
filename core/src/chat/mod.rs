//! Answers being written. They belong to the app, not to the screen: switching chats never touches them,
//! and what has arrived is saved as it comes.

mod after;
mod asking;
mod attached;
mod count;
mod draft;
mod fit;
mod gate;
mod job;
mod journal;
mod learn;
mod lessons;
mod max;
pub(crate) mod parts;
mod project;
mod prompt;
mod recall;
mod rounds;
mod title;
mod using;

pub(crate) use draft::from_js;
pub(crate) use fit::cut;
pub use fit::tokens;
pub use max::MAX;
pub use parts::closest;
pub use title::from_question as first_title;

use crate::events::{Phase, Tell};
use crate::inside::creations::Creation;
use crate::models::{Hub, Model, Source};
use crate::problem::{Problem, Result};
use crate::screens::Screens;
use crate::store::{Message, Store};
use crate::tools::{Reply, Toolbox};
use draft::{held, Draft};
use gate::Gate;
use job::Job;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

#[derive(Clone)]
pub struct Answers {
    pub(crate) store: Arc<Store>,
    pub(crate) hub: Arc<Hub>,
    pub(crate) tell: Tell,
    /// Held from looking whether a chat is free until its answer has begun, so that two never begin at once.
    pub(crate) one: Arc<Mutex<()>>,
    gate: Gate,
    pub(crate) toolbox: Arc<Toolbox>,
    /// Where screens put the creations a model asked for.
    pub(crate) creations: Arc<Screens<Vec<Creation>>>,
    /// Held while a creation is changed, so that no change is lost to another one.
    pub(crate) making: Arc<tokio::sync::Mutex<()>>,
    /// The same for opening the pages of an answer with Max. What went wrong in each, or None without a page.
    pub(crate) opened: Arc<Screens<Option<Vec<String>>>>,
    /// Steps that wait for the person.
    asking: Arc<asking::Asking>,
    /// Models that turned out not to accept tools, by key.
    no_tools: Arc<Mutex<HashSet<String>>>,
    running: Arc<Mutex<HashMap<String, Running>>>,
    /// Chats that are being deleted.
    pub(crate) leaving: Arc<Mutex<HashSet<String>>>,
    /// The small things a model app does after an answer. A question is worth more, so it can stop them.
    extras: Arc<Mutex<HashMap<String, CancellationToken>>>,
    /// Prometheus closes. An answer that ends now was not stopped by the person.
    closing: Arc<AtomicBool>,
}

struct Running {
    answer: String,
    /// The app or service that writes it.
    source: String,
    stop: CancellationToken,
    draft: Arc<Mutex<Draft>>,
    phase: Option<Phase>,
    behind: Option<String>,
    /// Since it gave out work, until it goes on writing.
    hold: Option<gate::Hold>,
}

/// Where a running answer stands, for a screen that opens the chat halfway.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub message_id: String,
    pub phase: Option<Phase>,
    pub behind: Option<String>,
}

impl Answers {
    pub fn new(store: Arc<Store>, hub: Arc<Hub>, tell: Tell, toolbox: Toolbox) -> Answers {
        Answers { store, hub, tell, one: Arc::default(), gate: Gate::default(), toolbox: Arc::new(toolbox), creations: Arc::default(), making: Arc::default(), opened: Arc::default(), asking: Arc::default(), no_tools: Arc::default(), running: Arc::default(), leaving: Arc::default(), extras: Arc::default(), closing: Arc::default() }
    }

    /// Models that turned out not to accept tools say so from then on.
    pub fn correct(&self, sources: &mut [Source]) {
        let refuse = self.no_tools.lock().unwrap();
        sources.iter_mut().flat_map(|s| &mut s.models).for_each(|m| m.tools &= !refuse.contains(&m.key));
    }

    pub fn busy(&self, chat: &str) -> bool {
        self.running.lock().unwrap().contains_key(chat)
    }

    /// One answer at a time in each chat.
    pub fn check_free(&self, chat: &str) -> Result<()> {
        if self.busy(chat) { Err(Problem::new("still_answering")) } else { Ok(()) }
    }

    pub fn stop(&self, chat: &str) {
        if let Some(r) = self.running.lock().unwrap().get(chat) {
            r.stop.cancel();
        }
    }

    /// Stops an answer and waits until its text is saved.
    pub async fn stop_and_wait(&self, chat: &str) {
        while self.busy(chat) {
            // each time, because one that just ended may have begun another
            self.stop(chat);
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    /// The person allowed a step, or not.
    pub fn reply(&self, step: &str, reply: Reply) -> Result<()> {
        self.asking.reply(step, reply)
    }

    pub fn open_questions(&self) -> Vec<asking::Open> {
        self.asking.all()
    }

    pub async fn stop_all(&self) {
        self.closing.store(true, Ordering::SeqCst);
        let chats: Vec<String> = self.running.lock().unwrap().keys().cloned().collect();
        for c in &chats {
            self.stop(c);
        }
        for c in &chats {
            self.stop_and_wait(c).await;
        }
    }

    /// Starts writing an answer that is already saved as waiting.
    pub fn begin(&self, chat: String, answer: String, model: Model, effort: String) {
        let stop = CancellationToken::new();
        let draft = Arc::<Mutex<Draft>>::default();
        let running = Running { answer: answer.clone(), source: model.source.clone(), stop: stop.clone(), draft: draft.clone(), phase: None, behind: None, hold: None };
        self.running.lock().unwrap().insert(chat.clone(), running);
        let me = self.clone();
        tokio::spawn(async move {
            let job = Job { all: me.clone(), chat: chat.clone(), answer, model, effort, waited: Mutex::default() };
            job.run(stop, &draft).await;
        });
    }

    /// What this chat gives out now begins after it said its last words about it.
    pub(crate) fn hold_threads(&self, chat: &str, answer: &str) -> Result<()> {
        let job = self.store.job_number(answer)?;
        if let Some(r) = self.running.lock().unwrap().get_mut(chat) {
            r.hold = Some(self.gate.hold(&r.source, job));
        }
        Ok(())
    }

    fn let_threads_go(&self, chat: &str) {
        let hold = self.running.lock().unwrap().get_mut(chat).and_then(|r| r.hold.take());
        drop(hold);
    }

    /// The chats being answered now.
    pub fn busy_chats(&self) -> Vec<String> {
        self.running.lock().unwrap().keys().cloned().collect()
    }

    /// Those of them that wait for their turn.
    pub fn waiting_chats(&self) -> Vec<String> {
        self.running.lock().unwrap().iter().filter(|(_, r)| r.phase == Some(Phase::Waiting)).map(|(id, _)| id.clone()).collect()
    }

    /// Brings messages read from the store up to the last word the screen was sent, so the next words fit on.
    pub fn catch_up(&self, chat: &str, messages: &mut [Message]) -> Option<Progress> {
        let all = self.running.lock().unwrap();
        let r = all.get(chat)?;
        if let Some(m) = messages.iter_mut().find(|m| m.id == r.answer) {
            let d = held(&r.draft);
            m.body = d.body[..d.shown.0].into();
            m.thinking = d.thinking[..d.shown.1].into();
            m.thinking_ms = d.thinking_ms;
        }
        Some(Progress { message_id: r.answer.clone(), phase: r.phase, behind: r.behind.clone() })
    }
}

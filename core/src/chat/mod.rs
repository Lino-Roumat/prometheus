//! Answers being written. They belong to the app, not to the screen: switching chats never touches them,
//! and what has arrived is saved as it comes.

mod fit;
mod gate;
mod learn;
mod lessons;
mod project;
mod prompt;
mod recall;
mod title;

pub use fit::tokens;
pub use project::closest;
pub use title::from_question as first_title;

use crate::events::{Event, Phase, Tell};
use crate::models::{Hub, Model, Place, Route};
use crate::problem::{Problem, Result};
use crate::store::{Finish, Message, State, Store};
use crate::wire::{self, CutShort, Piece, Request};
use gate::{Gate, Turn};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

/// How often the screen gets new words, and how often they are saved.
const SHOW: Duration = Duration::from_millis(40);
const SAVE: Duration = Duration::from_millis(500);

#[derive(Clone)]
pub struct Answers {
    store: Arc<Store>,
    hub: Arc<Hub>,
    tell: Tell,
    gate: Gate,
    running: Arc<Mutex<HashMap<String, Running>>>,
    /// The small things a model app does after an answer. A question is worth more, so it can stop them.
    extras: Arc<Mutex<HashMap<String, CancellationToken>>>,
}

struct Running {
    answer: String,
    /// The app or service that writes it.
    source: String,
    stop: CancellationToken,
    draft: Arc<Mutex<Draft>>,
    phase: Option<Phase>,
    behind: Option<String>,
}

/// Where a running answer stands, for a screen that opens the chat halfway.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub message_id: String,
    pub phase: Option<Phase>,
    pub behind: Option<String>,
}

/// What has arrived so far.
#[derive(Default)]
struct Draft {
    body: String,
    thinking: String,
    /// How much of each the screen already has, in bytes.
    shown: (usize, usize),
    thinking_from: Option<Instant>,
    thinking_ms: Option<i64>,
}

impl Draft {
    fn add(&mut self, p: Piece) {
        match p {
            Piece::Thinking(t) => {
                self.thinking_from.get_or_insert_with(Instant::now);
                self.thinking.push_str(&t);
            }
            Piece::Text(t) => {
                self.stop_thinking();
                self.body.push_str(&t);
            }
        }
    }
    fn stop_thinking(&mut self) {
        if let (Some(from), None) = (self.thinking_from, self.thinking_ms) {
            self.thinking_ms = Some(from.elapsed().as_millis() as i64);
        }
    }
}

fn held(draft: &Mutex<Draft>) -> std::sync::MutexGuard<'_, Draft> {
    draft.lock().unwrap_or_else(|e| e.into_inner())
}

impl Answers {
    pub fn new(store: Arc<Store>, hub: Arc<Hub>, tell: Tell) -> Answers {
        Answers { store, hub, tell, gate: Gate::default(), running: Arc::default(), extras: Arc::default() }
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
        self.stop(chat);
        while self.busy(chat) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    pub async fn stop_all(&self) {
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
        let running = Running { answer: answer.clone(), source: model.source.clone(), stop: stop.clone(), draft: draft.clone(), phase: None, behind: None };
        self.running.lock().unwrap().insert(chat.clone(), running);
        let me = self.clone();
        tokio::spawn(async move {
            let job = Job { all: me.clone(), chat: chat.clone(), answer, model, effort };
            job.run(stop, &draft).await;
        });
    }

    /// The chats being answered now.
    pub fn busy_chats(&self) -> Vec<String> {
        self.running.lock().unwrap().keys().cloned().collect()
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

struct Job {
    all: Answers,
    chat: String,
    answer: String,
    model: Model,
    effort: String,
}

type Written = (CutShort, Route, Option<String>, Turn);

impl Job {
    fn phase(&self, phase: Phase) {
        let behind = {
            let mut all = self.all.running.lock().unwrap();
            let first = all.iter().find(|(id, r)| **id != self.chat && r.source == self.model.source && !matches!(r.phase, None | Some(Phase::Waiting)));
            let behind = first.map(|(id, _)| id.clone()).filter(|_| phase == Phase::Waiting);
            if let Some(me) = all.get_mut(&self.chat) {
                me.phase = Some(phase);
                me.behind = behind.clone();
            }
            behind
        };
        (self.all.tell)(Event::Phase { chat_id: self.chat.clone(), message_id: self.answer.clone(), phase, behind });
    }

    async fn run(self, stop: CancellationToken, draft: &Mutex<Draft>) {
        let started = Instant::now();
        let end = tokio::select! {
            biased;
            _ = stop.cancelled() => None,
            r = self.write(draft) => Some(r),
        };
        let d = {
            let mut d = held(draft);
            d.stop_thinking();
            Draft { body: d.body.clone(), thinking: d.thinking.clone(), ..*d }
        };
        let (state, problem, written) = match end {
            None => (State::Stopped, None, None),
            Some(Err(p)) => (State::Failed, Some(p), None),
            Some(Ok(_)) if d.body.trim().is_empty() => (State::Failed, Some(Problem::new("empty_answer").app(&self.model.source_name)), None),
            Some(Ok(w)) => (State::Done, w.0 .0.then(|| Problem::new("cut_short")), Some(w)),
        };
        let finish = Finish { state, problem: problem.as_ref(), body: &d.body, thinking: &d.thinking, thinking_ms: d.thinking_ms, total_ms: started.elapsed().as_millis() as i64 };
        if let Err(p) = self.all.store.finish(&self.answer, &finish) {
            (self.all.tell)(Event::Problem { problem: p });
        }
        self.all.running.lock().unwrap().remove(&self.chat);
        (self.all.tell)(Event::Finished { chat_id: self.chat.clone(), message_id: self.answer.clone() });
        // Never a cloud model: that would use up the person's free requests for something they did not ask.
        if let Some((_, route, key, _turn)) = written.filter(|_| self.model.place == Place::Local) {
            let stop = CancellationToken::new();
            self.all.extras.lock().unwrap().insert(self.model.source.clone(), stop.clone());
            if !self.all.gate.someone_waits(&self.model.source) {
                tokio::select! {
                    _ = stop.cancelled() => {}
                    _ = async { self.name(&route, key.clone(), &d.body).await; self.learn(&route, key).await } => {}
                }
            }
        }
    }

    async fn write(&self, draft: &Mutex<Draft>) -> Result<Written> {
        let hub = &self.all.hub;
        let turn = self.all.gate.enter(&self.model.source, &self.model.key, hub.at_once(&self.model), || {
            if let Some(extras) = self.all.extras.lock().unwrap().get(&self.model.source) {
                extras.cancel();
            }
            self.phase(Phase::Waiting);
        });
        let turn = turn.await;
        self.phase(if self.model.place == Place::Local && !self.model.loaded { Phase::Loading } else { Phase::Reading });
        let (route, key) = hub.prepare(&self.model, || self.phase(Phase::Opening)).await?;
        let store = &self.all.store;
        let (mut turns, left) = prompt::turns(store, &store.message(&self.answer)?, &self.model, route.memory)?;
        let left_out = fit::fit(&mut turns, route.memory)?;
        store.set_running(&self.answer, left_out, left.files, left.facts)?;
        self.phase(Phase::Reading);
        let request = Request {
            dialect: route.dialect,
            url: route.url.clone(),
            key: key.clone(),
            model: route.model.clone(),
            turns,
            effort: self.model.effort(&self.effort),
            memory: route.ask_memory,
            max_tokens: None,
            temperature: None,
        };
        let mut on = |p| held(draft).add(p);
        let answer = wire::stream(&request, &mut on);
        tokio::pin!(answer);
        let mut show = tokio::time::interval(SHOW);
        let mut saved = Instant::now();
        let end = loop {
            tokio::select! {
                r = &mut answer => break r,
                _ = show.tick() => {
                    self.show(draft);
                    if saved.elapsed() > SAVE {
                        saved = Instant::now();
                        let (body, thinking) = { let d = held(draft); (d.body.clone(), d.thinking.clone()) };
                        store.save_progress(&self.answer, &body, &thinking)?;
                    }
                }
            }
        };
        self.show(draft);
        Ok((end.map_err(|p| p.app(&self.model.source_name))?, route, key, turn))
    }

    /// Sends the screen what is new since last time.
    fn show(&self, draft: &Mutex<Draft>) {
        let mut d = held(draft);
        let (b, t) = d.shown;
        if d.body.len() == b && d.thinking.len() == t {
            return;
        }
        // the screen counts the way JavaScript does
        let at = |s: &str| s.encode_utf16().count();
        let event = Event::Words {
            chat_id: self.chat.clone(),
            message_id: self.answer.clone(),
            body_at: at(&d.body[..b]),
            body: d.body[b..].into(),
            thinking_at: at(&d.thinking[..t]),
            thinking: d.thinking[t..].into(),
            thinking_ms: d.thinking_ms,
        };
        d.shown = (d.body.len(), d.thinking.len());
        drop(d);
        (self.all.tell)(event);
    }

    /// After the first answer, the model is asked for a better name.
    async fn name(&self, route: &Route, key: Option<String>, body: &str) {
        let store = &self.all.store;
        let Ok(messages) = store.messages(&self.chat) else { return };
        let first = messages.len() == 2 && messages[1].id == self.answer;
        let named = store.chat(&self.chat).map_or(true, |c| c.named);
        let can_be_quick = self.model.efforts.is_empty() || self.model.efforts[0] == "off";
        if !first || named || !can_be_quick {
            return;
        }
        if let Some(t) = title::suggest(route, key, self.model.effort("off"), &messages[0].body, body).await {
            if let Ok(chat) = store.suggest_title(&self.chat, &t) {
                (self.all.tell)(Event::Chat { chat });
            }
        }
    }

    /// Looks for something worth remembering in what was asked. When a new question stops this, the next
    /// answer makes up for it.
    async fn learn(&self, route: &Route, key: Option<String>) {
        let store = &self.all.store;
        let learned = async {
            if !store.memory_on()? {
                return Ok(());
            }
            let mut asked = store.unlearned(&self.answer)?;
            let recent = asked.split_off(asked.len().saturating_sub(3));
            store.learn(&self.answer, &asked.into_iter().map(|(id, _)| id).collect::<Vec<_>>(), &[])?;
            let project = store.chat(&self.chat)?.project_id.map(|id| store.project(&id)).transpose()?;
            let look = learn::Lookout { route, key, effort: self.model.effort("off"), project: project.as_ref().map(|p| p.name.as_str()) };
            // one at a time, because small models mix up what stands in two questions
            for (id, words) in recent {
                let known = store.facts_for(project.as_ref().map(|p| p.id.as_str()))?;
                let Some(lessons) = look.read(&words, known).await else { break };
                if store.learn(&self.answer, &[id], &lessons)? {
                    (self.all.tell)(Event::Memory { chat_id: self.chat.clone(), message_id: self.answer.clone() });
                }
            }
            Result::Ok(())
        };
        match learned.await {
            Ok(()) => {}
            // the chat was deleted meanwhile
            Err(p) if p.code == "not_found" => {}
            Err(problem) => (self.all.tell)(Event::Problem { problem }),
        }
    }
}

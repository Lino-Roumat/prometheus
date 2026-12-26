//! One answer, from waiting for its turn to its last word. How it is written is in `rounds.rs`.

use super::draft::{held, js_len, Draft};
use super::rounds::Written;
use super::{gate, Answers};
use crate::events::{Event, Phase};
use crate::models::{Model, Place, Route};
use crate::problem::{Problem, Result};
use crate::store::{Finish, NewAnswer, NewQuestion, State, ANSWERS};
use crate::tools::{Next, Tools};
use crate::{cards, files, inside, threads};
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

pub struct Job {
    pub all: Answers,
    pub chat: String,
    pub answer: String,
    pub model: Model,
    pub effort: String,
    /// How long it waited for the person, which is not work.
    pub waited: Mutex<Duration>,
}

/// The model app, ready and ours to use.
pub struct Desk {
    pub route: Route,
    pub key: Option<String>,
    /// None while a tool takes long, so that others can use the app.
    pub turn: Option<gate::Turn>,
}

impl Job {
    pub fn phase(&self, phase: Phase) {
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

    pub async fn run(self, stop: CancellationToken, draft: &Mutex<Draft>) {
        let started = Instant::now();
        let mut tools = vec![];
        let offered = tokio::select! {
            biased;
            _ = stop.cancelled() => None,
            o = self.offered() => Some(o),
        };
        let end = match offered {
            None => None,
            Some(Err(p)) => Some(Err(p)),
            Some(Ok(offered)) => {
                tools = offered;
                tokio::select! {
                    biased;
                    _ = stop.cancelled() => None,
                    r = async { if self.is_max() { self.write_max(draft, tools.clone()).await } else { self.write(draft, tools.clone()).await } } => Some(r),
                }
            }
        };
        for t in &tools {
            t.ended(&self.answer).await;
        }
        let (best, body, thinking, thinking_ms, usage) = {
            let mut d = held(draft);
            d.stop_thinking();
            (!d.best.trim().is_empty(), d.answer().to_string(), d.thinking.clone(), d.thinking_ms, d.usage.clone())
        };
        let (state, problem, written) = match end {
            None => (if self.all.closing.load(Ordering::SeqCst) { State::Interrupted } else { State::Stopped }, None, None),
            // Max had an answer already when something went wrong
            Some(Err(_)) if best => (State::Done, Some(Problem::new("max_early")), None),
            Some(Err(p)) => (State::Failed, Some(p), None),
            Some(Ok(w)) if body.trim().is_empty() && w.next == Next::GoOn => (State::Failed, Some(Problem::new("empty_answer").app(&self.model.source_name)), None),
            Some(Ok(w)) => (State::Done, w.but.map(Problem::new), Some(w)),
        };
        // what a round took is only known at its end, so an answer that broke off has no true count
        let usage = (state == State::Done).then_some(&usage);
        let worked = started.elapsed().saturating_sub(*self.waited.lock().unwrap());
        let finish = Finish { state, problem: problem.as_ref(), body: &body, thinking: &thinking, thinking_ms, total_ms: worked.as_millis() as i64, usage };
        if let Err(p) = self.all.store.finish(&self.answer, &finish) {
            (self.all.tell)(Event::Problem { problem: p });
        }
        let written = match written {
            Some(w) if w.next == Next::Anew => {
                // the new answer needs the model app
                drop(w);
                if self.anew(&stop) {
                    return;
                }
                None
            }
            w => w,
        };
        self.all.running.lock().unwrap().remove(&self.chat);
        (self.all.tell)(Event::Finished { chat_id: self.chat.clone(), message_id: self.answer.clone() });
        self.all.share(&self.chat);
        // Never a cloud model: that would use up the person's free requests for something they did not ask.
        if let Some(Written { desk, .. }) = written.filter(|_| self.model.place == Place::Local) {
            let stop = CancellationToken::new();
            self.all.extras.lock().unwrap().insert(self.model.source.clone(), stop.clone());
            if !self.all.gate.someone_waits(&self.model.source) {
                tokio::select! {
                    _ = stop.cancelled() => {}
                    _ = async { self.name(&desk.route, desk.key.clone(), &body).await; self.learn(&desk.route, desk.key.clone()).await } => {}
                }
            }
        }
    }

    /// The person had their say, and the model goes on under it. False when it can't.
    fn anew(&self, stop: &CancellationToken) -> bool {
        // nothing else begins here between the two answers
        let _one = self.all.one.lock().unwrap_or_else(|e| e.into_inner());
        let web = self.all.store.chat(&self.chat).is_ok_and(|c| c.web);
        let new = NewAnswer { model: &self.model, effort: &self.effort, web };
        let id = match self.all.store.ask(&self.chat, &NewQuestion { written_by: Some(ANSWERS), ..NewQuestion::default() }, &new) {
            Ok(id) => id,
            Err(problem) => {
                (self.all.tell)(Event::Problem { problem });
                return false;
            }
        };
        (self.all.tell)(Event::Finished { chat_id: self.chat.clone(), message_id: self.answer.clone() });
        self.all.begin(self.chat.clone(), id, self.model.clone(), self.effort.clone());
        // Stop was pressed just as the answer ended
        if stop.is_cancelled() {
            self.all.stop(&self.chat);
        }
        (self.all.tell)(Event::Begun { chat_id: self.chat.clone() });
        true
    }

    /// Waits for a turn at the model app, and gets the model ready.
    pub async fn sit_down(&self) -> Result<Desk> {
        let hub = &self.all.hub;
        // the person waits for an answer of their own, not for each thread
        let job = self.all.store.job_number(&self.answer)?;
        let turn = self.all.gate.enter(&self.model.source, &self.model.key, hub.at_once(&self.model), job, || {
            if let Some(extras) = self.all.extras.lock().unwrap().get(&self.model.source) {
                extras.cancel();
            }
            self.phase(Phase::Waiting);
        });
        let turn = turn.await;
        self.all.let_threads_go(&self.chat);
        self.phase(if self.model.place == Place::Local && !self.model.loaded { Phase::Loading } else { Phase::Reading });
        let (route, key) = hub.prepare(&self.model, || self.phase(Phase::Opening)).await?;
        Ok(Desk { route, key, turn: Some(turn) })
    }

    async fn offered(&self) -> Result<Tools> {
        if !self.model.tools || self.all.no_tools.lock().unwrap().contains(&self.model.key) {
            return Ok(vec![]);
        }
        let chat = self.all.store.chat(&self.chat)?;
        let mut tools = self.all.toolbox.offered(&chat, &self.model)?;
        tools.extend(cards::offered(&self.all, &self.answer)?);
        tools.extend(files::offered(&self.all, &chat, &self.model).await?);
        tools.extend(threads::offered(&self.all, &chat, &self.model, &self.effort)?);
        tools.extend(inside::offered(&self.all, &chat, &self.model, &self.effort, &self.answer)?);
        Ok(tools)
    }

    pub fn save(&self, draft: &Mutex<Draft>) -> Result<()> {
        let (body, thinking) = { let d = held(draft); (d.answer().to_string(), d.thinking.clone()) };
        self.all.store.save_progress(&self.answer, &body, &thinking)
    }

    /// Sends the screen what is new since last time.
    pub fn show(&self, draft: &Mutex<Draft>) {
        let mut d = held(draft);
        let (b, t) = d.shown;
        if d.body.len() == b && d.thinking.len() == t {
            return;
        }
        let (body, thinking): (String, String) = (d.body[b..].into(), d.thinking[t..].into());
        let (body_at, thinking_at) = d.shown_js;
        d.shown = (d.body.len(), d.thinking.len());
        d.shown_js = (body_at + js_len(&body), thinking_at + js_len(&thinking));
        let thinking_ms = d.thinking_ms;
        drop(d);
        (self.all.tell)(Event::Words {
            chat_id: self.chat.clone(),
            message_id: self.answer.clone(),
            body_at,
            body,
            thinking_at,
            thinking,
            thinking_ms,
        });
    }
}

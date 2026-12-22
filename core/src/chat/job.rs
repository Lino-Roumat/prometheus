//! One answer, from waiting for its turn to its last word. A model that uses tools writes in rounds:
//! it asks for tools, reads what they found, and goes on.

use super::draft::{held, js_len, Draft};
use super::{fit, gate, prompt, Answers};
use crate::events::{Event, Phase};
use crate::models::{Model, Place, Route};
use crate::problem::{Problem, Result};
use crate::store::{Finish, State};
use crate::tools::Tools;
use crate::wire::{self, CutShort, Request, Turn};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

/// How often the screen gets new words, and how often they are saved.
const SHOW: Duration = Duration::from_millis(40);
const SAVE: Duration = Duration::from_millis(500);

/// Said when a model stops without a word after it used tools, as small ones do.
const GO_ON: &str = "Now answer my question, using what you found.";

pub struct Job {
    pub all: Answers,
    pub chat: String,
    pub answer: String,
    pub model: Model,
    pub effort: String,
}

/// The model app, ready and ours to use.
pub struct Desk {
    pub route: Route,
    pub key: Option<String>,
    /// None while a tool takes long, so that others can use the app.
    pub turn: Option<gate::Turn>,
}

type Written = (CutShort, Desk);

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

    pub async fn run(self, stop: CancellationToken, draft: &Mutex<Draft>) {
        let started = Instant::now();
        let mut tools = vec![];
        let end = match self.offered() {
            Err(p) => Some(Err(p)),
            Ok(offered) => {
                tools = offered;
                tokio::select! {
                    biased;
                    _ = stop.cancelled() => None,
                    r = self.write(draft, tools.clone()) => Some(r),
                }
            }
        };
        for t in &tools {
            t.ended(&self.answer).await;
        }
        let (body, thinking, thinking_ms) = {
            let mut d = held(draft);
            d.stop_thinking();
            (d.body.clone(), d.thinking.clone(), d.thinking_ms)
        };
        let (state, problem, written) = match end {
            None => (State::Stopped, None, None),
            Some(Err(p)) => (State::Failed, Some(p), None),
            Some(Ok(_)) if body.trim().is_empty() => (State::Failed, Some(Problem::new("empty_answer").app(&self.model.source_name)), None),
            Some(Ok(w)) => (State::Done, w.0 .0.then(|| Problem::new("cut_short")), Some(w)),
        };
        let finish = Finish { state, problem: problem.as_ref(), body: &body, thinking: &thinking, thinking_ms, total_ms: started.elapsed().as_millis() as i64 };
        if let Err(p) = self.all.store.finish(&self.answer, &finish) {
            (self.all.tell)(Event::Problem { problem: p });
        }
        self.all.running.lock().unwrap().remove(&self.chat);
        (self.all.tell)(Event::Finished { chat_id: self.chat.clone(), message_id: self.answer.clone() });
        // Never a cloud model: that would use up the person's free requests for something they did not ask.
        if let Some((_, desk)) = written.filter(|_| self.model.place == Place::Local) {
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

    /// Waits for a turn at the model app, and gets the model ready.
    pub async fn sit_down(&self) -> Result<Desk> {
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
        Ok(Desk { route, key, turn: Some(turn) })
    }

    fn offered(&self) -> Result<Tools> {
        if self.all.no_tools.lock().unwrap().contains(&self.model.key) {
            return Ok(vec![]);
        }
        self.all.toolbox.offered(&self.all.store.chat(&self.chat)?, &self.model)
    }

    async fn write(&self, draft: &Mutex<Draft>, mut tools: Tools) -> Result<Written> {
        let mut desk = self.sit_down().await?;
        let mut turns = self.read(&desk, &tools)?;
        let (mut round, mut reminded) = (0, false);
        loop {
            self.phase(Phase::Reading);
            let limit = tools.iter().map(|t| t.rounds()).max().unwrap_or(0);
            let request = Request {
                dialect: desk.route.dialect,
                url: desk.route.url.clone(),
                key: desk.key.clone(),
                model: desk.route.model.clone(),
                turns: std::mem::take(&mut turns),
                effort: self.model.effort(&self.effort),
                memory: desk.route.ask_memory,
                max_tokens: None,
                temperature: None,
                tools: tools.iter().map(|t| t.spec()).collect(),
                no_more_tools: round >= limit || reminded,
            };
            let end = match self.listen(&request, draft).await {
                Err(p) if p.code == "no_tools" && round == 0 => {
                    self.all.no_tools.lock().unwrap().insert(self.model.key.clone());
                    tools.clear();
                    turns = self.read(&desk, &tools)?;
                    continue;
                }
                end => end?,
            };
            turns = request.turns;
            let mut wrote = held(draft).end_round();
            if request.no_more_tools {
                wrote.calls.clear();
            }
            if wrote.calls.is_empty() {
                if round == 0 || reminded || end.0 || !wrote.text.is_empty() {
                    return Ok((end, desk));
                }
                reminded = true;
                turns.push(Turn::new("user", GO_ON));
                continue;
            }
            round += 1;
            let results = self.use_tools(&tools, &wrote.calls, round as i64, &turns, draft, &mut desk).await?;
            turns.push(Turn { calls: wrote.calls, thinking: wrote.thinking, sealed: wrote.sealed, ..Turn::new("assistant", wrote.text) });
            turns.extend(results);
            fit::fit(&mut turns, fit::beside(desk.route.memory, &tools))?;
        }
    }

    /// Everything the model has to read for this question.
    fn read(&self, desk: &Desk, tools: &Tools) -> Result<Vec<Turn>> {
        let store = &self.all.store;
        let memory = fit::beside(desk.route.memory, tools);
        let (mut turns, left) = prompt::turns(store, &store.message(&self.answer)?, &self.model, memory, tools)?;
        let left_out = fit::fit(&mut turns, memory)?;
        store.set_running(&self.answer, left_out, left.files, left.facts)?;
        Ok(turns)
    }

    /// Receives one round of the answer.
    async fn listen(&self, request: &Request, draft: &Mutex<Draft>) -> Result<CutShort> {
        let mut on = |p| held(draft).add(p);
        let answer = wire::stream(request, &mut on);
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
                        self.save(draft)?;
                    }
                }
            }
        };
        self.show(draft);
        end.map_err(|p| p.app(&self.model.source_name))
    }

    pub fn save(&self, draft: &Mutex<Draft>) -> Result<()> {
        let (body, thinking) = { let d = held(draft); (d.body.clone(), d.thinking.clone()) };
        self.all.store.save_progress(&self.answer, &body, &thinking)
    }

    /// Sends the screen what is new since last time.
    fn show(&self, draft: &Mutex<Draft>) {
        let mut d = held(draft);
        let (b, t) = d.shown;
        if d.body.len() == b && d.thinking.len() == t {
            return;
        }
        let event = Event::Words {
            chat_id: self.chat.clone(),
            message_id: self.answer.clone(),
            body_at: js_len(&d.body[..b]),
            body: d.body[b..].into(),
            thinking_at: js_len(&d.thinking[..t]),
            thinking: d.thinking[t..].into(),
            thinking_ms: d.thinking_ms,
        };
        d.shown = (d.body.len(), d.thinking.len());
        drop(d);
        (self.all.tell)(event);
    }
}

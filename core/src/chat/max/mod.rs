//! Max: the most a model can do, however long it takes. A model that answers once gives its first idea. With Max
//! it answers the same question many times over, each time without knowing the other answers. Then it compares them,
//! improves the best one, and looks for mistakes until it finds none any more. What the model has in it comes out
//! that way, and it makes up for much of what a larger one does better. What it never learned stays unknown, so it
//! may look things up first, and it calculates with a tool instead of in its head.
//!
//! - `mod.rs`: the course of it, and one pass.
//! - `judge.rs`: choosing between answers, looking for mistakes, and repairing them.
//! - `open.rs`: opening the pages it made, to see whether they work.
//! - `ran.rs`: running the small programs in an answer, to see what they really print.
//! - `work.rs`: the same for work in a project's folder, which can't be done many times over: it is looked over.
//! - `words.rs`: what the model is told.
//!
//! Each pass is a step of the answer, so the person sees where it is. What it writes stands among its thoughts, and
//! only the last one becomes the answer. The best so far is kept, for when they stop it or something breaks.

mod judge;
mod open;
mod ran;
mod words;
mod work;

use super::draft::{held, js_len, Draft};
use super::fit::{cut, fit, Hold};
use super::job::Job;
use super::prompt;
use super::rounds::{aside, Bench, Said, Written};
use crate::events::Event;
use crate::models::Place;
use crate::problem::{Problem, Result};
use crate::store::{NewStep, Step, StepState};
use crate::tools::{Calculate, Deed, Next, Tools, CALCULATE};
use crate::wire::{self, Piece, Request, Turn};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The effort, and the name its steps have among those of tools.
pub const MAX: &str = "max";

/// How often it goes over one question at most. With any other effort it is once.
const PASSES: usize = 40;
/// How many times it answers without knowing its other answers.
const TRIES: usize = 8;
/// Rounds of tools, compared with any other effort.
const PATIENCE: usize = 4;
/// A model app that breaks down once in an hour of work gets another chance.
const REST: Duration = Duration::from_secs(5);
const BROKEN: [&str; 6] = ["connection_lost", "unreachable", "server_error", "not_running", "timed_out", "load_failed"];
/// A message longer than this is never only small talk.
const SHORT: usize = 80;

pub struct Max<'a> {
    job: &'a Job,
    draft: &'a Mutex<Draft>,
    bench: Bench,
    /// What it may use in each pass. Everything else was used before the first answer, or changes something.
    tools: Tools,
    /// What was looked up before the first answer.
    found: String,
    passes: usize,
    /// Passes that were cut off since the model last thought less.
    cuts: usize,
    /// What went wrong in the answers that were opened. None for those with nothing to open after all.
    opened: HashMap<String, Option<Vec<String>>>,
    no_screen: bool,
    /// What the programs in an answer print.
    ran: HashMap<String, Option<String>>,
}

impl Job {
    pub fn is_max(&self) -> bool {
        // online, each answer would use up a day of free requests, or cost what forty cost
        self.effort == MAX && self.model.place == Place::Local
    }

    pub async fn write_max(&self, draft: &Mutex<Draft>, mut tools: Tools) -> Result<Written> {
        let mut bench = self.bench(&mut tools).await?;
        if self.is_talk(&bench).await? {
            let said = self.rounds(draft, &mut bench, tools, 1, &|hold, tools| self.read(hold, tools)).await?;
            return Ok(Written { but: said.cut_short.then_some("cut_short"), next: said.next, desk: bench.desk });
        }
        // a small model can lose itself in its thoughts, and nobody is watching
        bench.most = bench.desk.route.memory.map(|m| m as u32);
        let own: Tools = if tools.is_empty() { vec![] } else { vec![Arc::new(Calculate)] };
        tools.extend(own.clone());
        held(draft).trying = true;
        let mut max = Max { job: self, draft, bench, tools: own, found: String::new(), passes: 1, cuts: 0, opened: HashMap::new(), no_screen: false, ran: HashMap::new() };
        let (text, next) = max.answer(tools).await?;
        let mut d = held(draft);
        d.trying = false;
        d.body = text;
        d.end_round();
        drop(d);
        self.show(draft);
        Ok(Written { but: None, next, desk: max.bench.desk })
    }

    /// "Thanks!" needs no eight answers. Asked only when the message is short, and anything unclear is work.
    async fn is_talk(&self, bench: &Bench) -> Result<bool> {
        let store = &self.all.store;
        let asked = store.messages_before(&self.answer)?.pop().filter(|q| q.files.is_empty() && q.brings.is_empty() && q.written_by.is_none());
        let Some(words) = asked.map(|q| q.body).filter(|w| w.chars().count() <= SHORT) else { return Ok(false) };
        let route = &bench.desk.route;
        let request = Request {
            dialect: route.dialect,
            url: route.url.clone(),
            key: bench.desk.key.clone(),
            model: route.model.clone(),
            turns: vec![Turn::new("user", words::is_talk(&words))],
            effort: self.model.effort("off"),
            memory: route.ask_memory,
            max_tokens: Some(400),
            temperature: Some(0.0),
            tools: vec![],
            no_more_tools: false,
        };
        let mut said = String::new();
        wire::stream(&request, &mut |p| if let Piece::Text(t) = p { said.push_str(&t) }).await.map_err(|p| p.app(&self.model.source_name))?;
        Ok(said.trim_start_matches(|c: char| !c.is_alphabetic()).to_lowercase().starts_with("yes"))
    }
}

impl Max<'_> {
    /// Returns the answer, and what comes after it.
    async fn answer(&mut self, tools: Tools) -> Result<(String, Next)> {
        let job = self.job;
        // the first one is written the usual way, with everything the model can use
        let step = self.begin(json!({ "what": "try", "n": 1, "of": TRIES }))?;
        let first = job.rounds(self.draft, &mut self.bench, tools.clone(), PATIENCE, &|hold, tools| job.read(hold, tools)).await;
        self.end(step, first.as_ref().ok().map(|_| ""))?;
        let first = first?;
        let text = first.whole();
        if !first.cut_short {
            held(self.draft).best = text.clone();
        }
        match self.did(&tools, 0)? {
            // what is done is done: a message was sent, work was shared out, or something stands on the screen
            _ if first.next != Next::GoOn => Ok((text, first.next)),
            Some(Deed::Acted) => Ok((text, Next::GoOn)),
            Some(Deed::Made | Deed::Ran) => Ok((self.look_over(first, tools).await?, Next::GoOn)),
            _ => Ok((self.think(first).await?, Next::GoOn)),
        }
    }

    async fn think(&mut self, first: Said) -> Result<String> {
        let first = self.with_what_it_prints(first).await;
        self.found = looked_up(&first.turns, self.bench.desk.route.memory);
        let mut all: Vec<String> = vec![];
        // one that was cut off is better than none, but not better than a whole one
        let cut_off = if first.cut_short { first.whole() } else { all.push(first.whole()); String::new() };
        for n in 1..TRIES {
            let way = words::WAYS[(n - 1) % words::WAYS.len()];
            let Some(said) = self.pass(json!({ "what": "try", "n": n + 1, "of": TRIES }), &words::again(way)).await? else { continue };
            if held(self.draft).best.is_empty() {
                held(self.draft).best = said.clone();
            }
            all.push(said);
        }
        all.retain(|a| !a.trim().is_empty());
        if all.is_empty() {
            return Ok(cut_off);
        }
        self.improve(all).await
    }

    /// The strongest thing it did with these tools, after so many steps.
    fn did(&self, tools: &Tools, since: usize) -> Result<Option<Deed>> {
        let steps = self.job.all.store.message(&self.job.answer)?.steps;
        let done: Vec<Deed> = steps.iter().skip(since).filter(|s| s.state == StepState::Done).filter_map(|s| tools.iter().find(|t| t.spec().name == s.tool)).map(|t| t.deed()).collect();
        Ok([Deed::Acted, Deed::Made, Deed::Ran, Deed::Looked].into_iter().find(|d| done.contains(d)))
    }

    /// Asks the question once more, with something added. None when nothing came of it.
    async fn pass(&mut self, shown: Value, added: &str) -> Result<Option<String>> {
        self.passes += 1;
        let job = self.job;
        let step = self.begin(shown)?;
        for another in [true, false] {
            // others wait for minutes at most, not for an hour
            if job.all.gate.someone_waits(&job.model.source) {
                self.bench.desk.turn = None;
                self.bench.desk = job.sit_down().await?;
            }
            let added = format!("{}{added}{}", self.found, if self.tools.is_empty() { "" } else { words::TOOL });
            let read = |hold: &Hold, _: &Tools| compose(job, hold, &added);
            let said = job.rounds(self.draft, &mut self.bench, self.tools.clone(), 1, &read).await;
            held(self.draft).end_round();
            match said {
                Ok(s) => {
                    let s = self.with_what_it_prints(s).await;
                    let whole = Some(s.whole()).filter(|t| !t.is_empty() && !s.cut_short);
                    if s.cut_short {
                        self.think_less();
                    }
                    self.end(step, whole.as_deref())?;
                    return Ok(whole);
                }
                Err(p) if p.code == "too_long" => {
                    self.end(step, None)?;
                    return Ok(None);
                }
                Err(p) if another && BROKEN.contains(&p.code.as_str()) => {
                    self.bench.desk.turn = None;
                    tokio::time::sleep(REST).await;
                    self.bench.desk = job.sit_down().await?;
                }
                Err(p) => {
                    self.end(step, None)?;
                    return Err(p);
                }
            }
        }
        Err(Problem::new("connection_lost"))
    }

    /// A model that wrote a program and guessed what it prints says its answer again, with what it really prints.
    async fn with_what_it_prints(&mut self, said: Said) -> Said {
        let whole = if said.cut_short { String::new() } else { said.whole() };
        let Ok(Some(prints)) = tokio::task::spawn_blocking(move || ran::unsaid(&whole)).await else { return said };
        let mut turns = said.turns.clone();
        turns.push(Turn::new("assistant", said.text.as_str()));
        turns.push(aside(words::prints(&prints)));
        let tools = self.tools.clone();
        match self.go_on(&turns, &tools, 1).await {
            Ok(again) if !again.cut_short && !again.text.trim().is_empty() => Said { turns: said.turns, ..again },
            // the answer is still there
            _ => said,
        }
    }

    /// With little memory, thoughts can fill all of it before the first word.
    fn think_less(&mut self) {
        self.cuts += 1;
        let model = &self.job.model;
        let now = self.bench.effort.as_ref().and_then(|e| model.efforts.iter().position(|x| x == e).or(model.efforts.len().checked_sub(1)));
        if let (Some(at @ 1..), true) = (now, self.cuts > 1) {
            self.bench.effort = Some(model.efforts[at - 1].clone());
            self.cuts = 0;
        }
    }

    fn begin(&mut self, shown: Value) -> Result<(Step, Instant)> {
        let job = self.job;
        self.bench.steps += 1;
        job.save(self.draft)?;
        let (body_at, thinking_at) = { let d = held(self.draft); (js_len(&d.body) as i64, js_len(&d.thinking) as i64) };
        let new = NewStep { tool: MAX.into(), inputs: "{}".into(), shown };
        let mut step = job.all.store.add_steps(&job.answer, self.bench.steps, body_at, thinking_at, vec![new])?.remove(0);
        step.state = StepState::Running;
        self.tell(&step)?;
        Ok((step, Instant::now()))
    }

    /// None when it gave nothing.
    fn end(&self, (mut step, since): (Step, Instant), said: Option<&str>) -> Result<()> {
        step.state = if said.is_some() { StepState::Done } else { StepState::Failed };
        step.total_ms = Some(since.elapsed().as_millis() as i64);
        self.tell(&step)
    }

    fn tell(&self, step: &Step) -> Result<()> {
        let job = self.job;
        job.all.store.save_step(step, None)?;
        (job.all.tell)(Event::Step { chat_id: job.chat.clone(), message_id: job.answer.clone(), step: step.clone() });
        Ok(())
    }
}

/// The conversation with something added to its question. It takes half of the memory at most, because with Max a
/// model thinks for long.
fn compose(job: &Job, hold: &Hold, added: &str) -> Result<Vec<Turn>> {
    let store = &job.all.store;
    let half = hold.memory().map(|m| m * 2 / 3);
    let left = half.map(|m| m.saturating_sub(super::fit::tokens(added)).max(m / 4));
    // what was used before is told in words, because those tools are not there now
    let (mut turns, _) = prompt::turns(store, &store.message(&job.answer)?, &job.model, left, &vec![])?;
    if let Some(question) = turns.last_mut() {
        question.text.push_str(added);
    }
    fit(&mut turns, half)?;
    Ok(turns)
}

/// What the tools found before the first answer, for the tries that don't have them.
fn looked_up(turns: &[Turn], memory: Option<u64>) -> String {
    let from = turns.iter().rposition(|t| t.role == "user" && !t.aside).unwrap_or(0);
    let all: Vec<(&str, &Turn)> = turns[from..].iter().filter_map(|t| t.of.as_ref().map(|c| (c.name.as_str(), t))).filter(|(name, _)| *name != CALCULATE).collect();
    if all.is_empty() {
        return String::new();
    }
    // a sixth of the memory, at a careful three letters for each token
    let each = memory.map_or(100_000, |m| m as usize / 2) / all.len();
    let what: Vec<String> = all.iter().map(|(name, t)| format!("{name} {}: {}", t.of.as_ref().map_or("", |c| &c.inputs), cut(&t.text, each.max(500)))).collect();
    words::found(&what.join("\n\n"))
}

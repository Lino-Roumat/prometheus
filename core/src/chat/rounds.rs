//! Writing an answer. A model that uses tools does so in rounds: it asks for tools, reads what they found,
//! and goes on until it asks for nothing more. Long tasks take many rounds, so this also keeps the
//! conversation small enough and gets a model going again that was cut off.

use super::count::Count;
use super::draft::{held, Draft};
use super::fit::{cost, described, fit, make_room, Hold};
use super::job::{Desk, Job};
use super::prompt;
use crate::events::{Event, Phase};
use crate::problem::Result;
use crate::tools::{Next, Tools};
use crate::wire::{self, Ended, Request, ToolCall, Turn};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How often the screen gets new words, and how often they are saved.
const SHOW: Duration = Duration::from_millis(40);
const SAVE: Duration = Duration::from_millis(500);

/// Said when a model stops without a word after it used tools, as small ones do.
const GO_ON: &str = "Now answer my question, using what you found.";
const NO_MORE: &str = "That was the last step for one answer. Say what is done now and what is still left to do. I can ask you to go on.";
/// How often one answer is helped along after a cut, and how often it is made smaller after a refusal.
const CUTS: usize = 3;
const REFUSALS: usize = 4;
/// The same call this many times in a row, and it won't stop by itself.
const LOST: usize = 5;

/// Prometheus speaks, not the person.
fn aside(words: impl Into<String>) -> Turn {
    Turn { aside: true, ..Turn::new("user", words) }
}

fn after_cut(during: Option<&str>) -> String {
    match during {
        Some(tool) => format!("Your call of {tool} was cut off because it was too long, so nothing was done. Do it in smaller parts."),
        None => "You were cut off there because it got too long. Go on from where you stopped, and keep it short.".into(),
    }
}

fn is_lost(turns: &[Turn], calls: &[ToolCall], tools: &Tools) -> bool {
    let [call] = calls else { return false };
    let may = tools.iter().any(|t| t.repeats() && t.spec().name == call.name);
    let same = turns.iter().rev().filter_map(|t| t.of.as_ref()).take_while(|c| c.name == call.name && c.inputs == call.inputs).count();
    !may && same + 1 >= LOST
}

/// How an answer came to its end.
pub struct Written {
    pub cut_short: bool,
    /// Not `GoOn` when it ended with something on the screen, so it may be without words.
    pub next: Next,
    pub desk: Desk,
}

impl Job {
    pub async fn write(&self, draft: &Mutex<Draft>, mut tools: Tools) -> Result<Written> {
        let mut count = Count::default();
        let mut desk = self.sit_down().await?;
        make_room(&mut tools, desk.route.memory);
        let mut hold = Hold::new(desk.route.memory, &tools);
        let mut turns = self.read(&hold, &tools)?;
        let (mut round, mut silent, mut cuts, mut refusals, mut lost) = (0, 0, 0, 0, false);
        loop {
            self.phase(Phase::Reading);
            let limit = tools.iter().map(|t| t.rounds()).max().unwrap_or(0);
            let request = Request {
                dialect: desk.route.dialect,
                url: desk.route.url.clone(),
                key: desk.key.clone(),
                model: desk.route.model.clone(),
                turns,
                effort: self.model.effort(&self.effort),
                memory: desk.route.ask_memory,
                max_tokens: None,
                temperature: None,
                tools: tools.iter().map(|t| t.spec()).collect(),
                no_more_tools: round >= limit || silent > 1 || lost,
            };
            let end = self.listen(&request, draft).await;
            let last = request.no_more_tools;
            turns = request.turns;
            let end = match end {
                Err(p) if p.code == "no_tools" && round == 0 => {
                    self.all.no_tools.lock().unwrap().insert(self.model.key.clone());
                    (self.all.tell)(Event::Models);
                    tools.clear();
                    hold = Hold::new(desk.route.memory, &tools);
                    turns = self.read(&hold, &tools)?;
                    continue;
                }
                // our guess of what fits was too high
                Err(p) if p.code == "too_long" && refusals < REFUSALS => {
                    refusals += 1;
                    hold.refused(&turns);
                    if round == 0 {
                        turns = self.read(&hold, &tools).map_err(|_| p)?;
                    } else {
                        fit(&mut turns, hold.memory()).map_err(|_| p)?;
                    }
                    continue;
                }
                end => end?,
            };
            hold.counted(&turns, &tools, end.read);
            let mut wrote = held(draft).end_round();
            held(draft).usage = count.add(&end, &wrote, desk.route.memory, || turns.iter().map(cost).sum::<u64>() + described(&tools));
            if last {
                wrote.calls.clear();
            }
            if wrote.calls.is_empty() {
                // only a task is helped along: a plain answer that was cut off says so to the person
                let cut = end.cut_short && !last && cuts < CUTS && (round > 0 || end.during.is_some());
                let nothing = !end.cut_short && round > 0 && wrote.text.is_empty() && silent < 2;
                if !cut && !nothing {
                    return Ok(Written { cut_short: end.cut_short, next: Next::GoOn, desk });
                }
                if cut {
                    cuts += 1;
                    // some models refuse an empty turn, and two questions in a row
                    turns.push(Turn::new("assistant", if wrote.text.is_empty() { "(cut off)" } else { &wrote.text }));
                    turns.push(aside(after_cut(end.during.as_deref())));
                } else {
                    silent += 1;
                    if turns.last().is_some_and(|t| t.role != "user") {
                        turns.push(aside(GO_ON));
                    }
                }
                fit(&mut turns, hold.memory())?;
                continue;
            }
            (round, silent) = (round + 1, 0);
            lost = is_lost(&turns, &wrote.calls, &tools);
            let (results, next) = self.use_tools(&tools, &wrote.calls, round as i64, &turns, draft, &mut desk).await?;
            if next != Next::GoOn {
                return Ok(Written { cut_short: false, next, desk });
            }
            turns.push(Turn { calls: wrote.calls, thinking: wrote.thinking, sealed: wrote.sealed, ..Turn::new("assistant", wrote.text) });
            turns.extend(results);
            if round >= limit {
                turns.push(aside(NO_MORE));
            }
            fit(&mut turns, hold.memory())?;
        }
    }

    /// Everything the model has to read for this question.
    fn read(&self, hold: &Hold, tools: &Tools) -> Result<Vec<Turn>> {
        let store = &self.all.store;
        let (mut turns, left) = prompt::turns(store, &store.message(&self.answer)?, &self.model, hold.memory(), tools)?;
        let left_out = fit(&mut turns, hold.memory())?;
        store.set_running(&self.answer, left_out, left.files, left.facts)?;
        Ok(turns)
    }

    /// Receives one round of the answer.
    async fn listen(&self, request: &Request, draft: &Mutex<Draft>) -> Result<Ended> {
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
}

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
use crate::tools::{Next, Tools, CALCULATE};
use crate::wire::{self, Ended, Request, ToolCall, Turn};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How often the screen gets new words, and how often they are saved.
const SHOW: Duration = Duration::from_millis(40);
const SAVE: Duration = Duration::from_millis(500);
/// How often it is looked whether a model goes round in circles.
const LOOK: Duration = Duration::from_secs(5);

/// Said when a model stops without a word after it used tools, as small ones do.
const GO_ON: &str = "Now answer my question, using what you found.";
const NO_MORE: &str = "That was the last step for one answer. Say what is done now and what is still left to do. I can ask you to go on.";
/// How often one answer is helped along after a cut, and how often it is made smaller after a refusal.
const CUTS: usize = 3;
const REFUSALS: usize = 4;
/// Words between steps that are no longer than this only say what comes next.
const ASIDE: usize = 300;
/// The same call, or the same result of a calculation, this many times in a row, and it won't stop by itself.
const LOST: usize = 5;

/// Prometheus speaks, not the person.
pub fn aside(words: impl Into<String>) -> Turn {
    Turn { aside: true, ..Turn::new("user", words) }
}

fn after_cut(during: Option<&str>) -> String {
    match during {
        Some(tool) => format!("Your call of {tool} was cut off because it was too long, so nothing was done. Do it in smaller parts."),
        None => "You were cut off there because it got too long. Go on from where you stopped, and keep it short.".into(),
    }
}

/// Detect short cycles of unchanged read calls such as list, search, list, search.
/// Check whole rounds, stopping at a user message. A write or a status poll breaks the cycle.
fn repeated_reads(turns: &[Turn], calls: &[ToolCall], tools: &Tools) -> bool {
    let batches: Vec<_> = std::iter::once(calls).chain(turns.iter().rev().take_while(|t| t.role != "user")
        .filter(|t| !t.calls.is_empty()).map(|t| t.calls.as_slice())).take(12).collect();
    for width in 1..=4 {
        if batches.len() < width * 3 || (width == 1 && calls.len() == 1) {
            continue;
        }
        let same = |a: &[ToolCall], b: &[ToolCall]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| {
            x.name == y.name && (x.inputs == y.inputs || x.read_inputs().is_some_and(|v| y.read_inputs() == Some(v)))
        });
        if (width..width * 3).all(|i| same(batches[i], batches[i % width]))
            && batches[..width].iter().flat_map(|b| b.iter()).all(|c| tools.iter().any(|t| {
                t.alongside() && !t.repeats() && t.deed() == crate::tools::Deed::Looked && t.spec().name == c.name
            })) {
            return true;
        }
    }
    false
}

fn is_lost(turns: &[Turn], calls: &[ToolCall], tools: &Tools) -> bool {
    if repeated_reads(turns, calls, tools) {
        return true;
    }
    let [call] = calls else { return false };
    let may = tools.iter().any(|t| t.repeats() && t.spec().name == call.name);
    let before = || turns.iter().rev().take_while(|t| t.role != "user").filter_map(|t| t.of.as_ref().map(|c| (c, &t.text))).take_while(|(c, _)| c.name == call.name);
    let same = before().take_while(|(c, _)| c.inputs == call.inputs || call.read_inputs().is_some_and(|v| c.read_inputs() == Some(v))).count();
    // a small model writes the same mistake again and again in other words
    let stuck = call.name == CALCULATE && before().zip(before().skip(1)).take_while(|((_, a), (_, b))| a == b).count() + 1 >= LOST;
    !may && (same + 1 >= LOST || stuck)
}

/// How an answer came to its end.
pub struct Written {
    /// The answer is there, but there is something to say about it. The code of a problem.
    pub but: Option<&'static str>,
    /// Not `GoOn` when it ended with something on the screen, so it may be without words.
    pub next: Next,
    pub desk: Desk,
}

/// What an answer is written with, from its first round to its last.
pub struct Bench {
    pub desk: Desk,
    pub hold: Hold,
    pub count: Count,
    /// The rounds that had steps, so that each has a number of its own.
    pub steps: i64,
    /// The most it may write in one go. None leaves that to the model app.
    pub most: Option<u32>,
    /// How hard the model thinks in each round, in the words of its app.
    pub effort: Option<String>,
}

/// What a model said when it asked for nothing more.
pub struct Said {
    pub text: String,
    /// What it said before that is long enough to be a part of the answer, see `src/steps/say.ts`.
    pub before: String,
    pub cut_short: bool,
    pub next: Next,
    /// Everything it had read by then.
    pub turns: Vec<Turn>,
}

impl Said {
    pub fn whole(&self) -> String {
        [self.before.as_str(), &self.text].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join("\n\n")
    }
}

/// What the model reads first, as long as it fits.
type Read<'a> = &'a (dyn Fn(&Hold, &Tools) -> Result<Vec<Turn>> + Send + Sync);

impl Job {
    pub async fn write(&self, draft: &Mutex<Draft>, mut tools: Tools) -> Result<Written> {
        let mut bench = self.bench(&mut tools).await?;
        let said = self.rounds(draft, &mut bench, tools, 1, &|hold, tools| self.read(hold, tools)).await?;
        Ok(Written { but: said.cut_short.then_some("cut_short"), next: said.next, desk: bench.desk })
    }

    pub async fn bench(&self, tools: &mut Tools) -> Result<Bench> {
        let desk = self.sit_down().await?;
        make_room(tools, desk.route.memory);
        let hold = Hold::new(desk.route.memory, tools);
        Ok(Bench { desk, hold, count: Count::default(), steps: 0, most: None, effort: self.model.effort(&self.effort) })
    }

    /// Goes on until the model asks for nothing more. `patience` is how many times more rounds than usual it may take.
    pub async fn rounds(&self, draft: &Mutex<Draft>, bench: &mut Bench, mut tools: Tools, patience: usize, read: Read<'_>) -> Result<Said> {
        bench.hold.beside(bench.desk.route.memory, &tools);
        let mut turns = read(&bench.hold, &tools)?;
        let (mut round, mut silent, mut cuts, mut refusals, mut lost, mut before) = (0, 0, 0, 0, false, String::new());
        loop {
            self.phase(Phase::Reading);
            let limit = tools.iter().map(|t| t.rounds()).max().unwrap_or(0) * patience;
            let route = &bench.desk.route;
            let request = Request {
                dialect: route.dialect,
                url: route.url.clone(),
                key: bench.desk.key.clone(),
                model: route.model.clone(),
                turns,
                effort: bench.effort.clone(),
                memory: route.ask_memory,
                max_tokens: bench.most,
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
                    bench.hold.beside(bench.desk.route.memory, &tools);
                    turns = read(&bench.hold, &tools)?;
                    continue;
                }
                // our guess of what fits was too high
                Err(p) if p.code == "too_long" && refusals < REFUSALS => {
                    refusals += 1;
                    bench.hold.refused(&turns);
                    if round == 0 {
                        turns = read(&bench.hold, &tools).map_err(|_| p)?;
                    } else {
                        fit(&mut turns, bench.hold.memory()).map_err(|_| p)?;
                    }
                    continue;
                }
                end => end?,
            };
            bench.hold.counted(&turns, &tools, end.read);
            let mut wrote = held(draft).end_round();
            held(draft).usage = bench.count.add(&end, &wrote, bench.desk.route.memory, || turns.iter().map(cost).sum::<u64>() + described(&tools));
            if last {
                wrote.calls.clear();
            }
            if wrote.calls.is_empty() {
                // only a task is helped along: a plain answer that was cut off says so to the person
                let cut = end.cut_short && !last && cuts < CUTS && (round > 0 || end.during.is_some());
                let nothing = !end.cut_short && round > 0 && wrote.text.is_empty() && silent < 2;
                if !cut && !nothing {
                    return Ok(Said { text: wrote.text, before, cut_short: end.cut_short, next: Next::GoOn, turns });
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
                fit(&mut turns, bench.hold.memory())?;
                continue;
            }
            (round, silent) = (round + 1, 0);
            bench.steps += 1;
            lost = is_lost(&turns, &wrote.calls, &tools);
            let part = wrote.text.chars().count() > ASIDE || wrote.text.contains("```");
            if part {
                before.push_str(if before.is_empty() { "" } else { "\n\n" });
                before.push_str(&wrote.text);
            }
            let (results, next) = self.use_tools(&tools, &wrote.calls, bench.steps, &turns, draft, &mut bench.desk).await?;
            if next != Next::GoOn {
                return Ok(Said { text: if part { String::new() } else { wrote.text }, before, cut_short: false, next, turns });
            }
            turns.push(Turn { calls: wrote.calls, thinking: wrote.thinking, sealed: wrote.sealed, ..Turn::new("assistant", wrote.text) });
            turns.extend(results);
            if lost {
                turns.push(aside("These calls keep repeating. Stop here. Summarize the results, any failures and what remains unverified."));
            } else if round >= limit {
                turns.push(aside(NO_MORE));
            }
            fit(&mut turns, bench.hold.memory())?;
        }
    }

    /// Everything the model has to read for this question.
    pub fn read(&self, hold: &Hold, tools: &Tools) -> Result<Vec<Turn>> {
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
        let (mut saved, mut looked) = (Instant::now(), Instant::now());
        let end = loop {
            tokio::select! {
                r = &mut answer => break r,
                _ = show.tick() => {
                    self.show(draft);
                    if looked.elapsed() > LOOK {
                        looked = Instant::now();
                        if held(draft).in_circles() {
                            break Ok(Ended { cut_short: true, ..Ended::default() });
                        }
                    }
                    // the thoughts of an answer with Max can be as long as a book
                    if saved.elapsed() > SAVE.max(Duration::from_millis(held(draft).thinking.len() as u64 / 200)) {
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

//! Doing what a model asks for. Everything that goes wrong here is told to the model, which then goes on.

use super::draft::{held, js_len, Draft};
use super::job::{Desk, Job};
use crate::events::Event;
use crate::problem::Result;
use crate::store::{NewStep, Step, StepState};
use crate::tools::{At, Next, Outcome, Reply, Tool, Tools};
use crate::wire::{ToolCall, Turn};
use futures_util::future::{join_all, BoxFuture};
use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A tool that takes longer gives others a turn at the model app.
const PATIENCE: Duration = Duration::from_secs(5);
/// The same call this many times in a row is a model going round in circles.
const CIRCLES: usize = 2;

/// A call that was looked at, and is ready to be made or answered.
enum Ready {
    Use(Arc<dyn Tool>, Value),
    Wrong(String),
}

impl Job {
    /// Uses the tools and returns the results, in the order they were asked for, and what comes after them.
    pub async fn use_tools(&self, tools: &Tools, calls: &[ToolCall], round: i64, before: &[Turn], draft: &Mutex<Draft>, desk: &mut Desk) -> Result<(Vec<Turn>, Next)> {
        // a crash while a tool runs must not lose what came before it
        self.save(draft)?;
        let (body_at, thinking_at) = { let d = held(draft); (js_len(&d.body) as i64, js_len(&d.thinking) as i64) };
        let mut ready: Vec<Ready> = calls.iter().map(|c| look_at(tools, c, before)).collect();
        let new = calls.iter().zip(&ready).map(|(c, r)| NewStep {
            tool: c.name.clone(),
            inputs: c.tidy_inputs().to_string(),
            shown: if let Ready::Use(tool, inputs) = r { tool.starting(inputs) } else { Value::Null },
        });
        let mut steps = self.all.store.add_steps(&self.answer, round, body_at, thinking_at, new.collect())?;
        steps.iter().for_each(|s| self.tell_step(s));

        // a quarter of the memory, at a careful three letters for each token
        let room = desk.route.memory.map_or(60_000, |m| (m as usize / 4 * 3).clamp(2000, 60_000));
        let work = async {
            let mut said = vec![];
            while !ready.is_empty() {
                let beside = ready.iter().take_while(|r| matches!(r, Ready::Use(t, _) if t.alongside())).count().max(1);
                let group = ready.drain(..beside).zip(steps.drain(..beside)).map(|(r, s)| self.step(r, s, room));
                for result in join_all(group).await {
                    said.push(result?);
                }
            }
            Result::Ok(said)
        };
        tokio::pin!(work);
        let mut done = None;
        tokio::select! {
            r = &mut work => done = Some(r),
            _ = tokio::time::sleep(PATIENCE) => {
                self.all.let_threads_go(&self.chat);
                desk.turn = None;
                if let Some(me) = self.all.running.lock().unwrap().get_mut(&self.chat) {
                    me.phase = None;
                }
            }
        }
        let ended = match done {
            Some(r) => r?,
            None => {
                let ended = work.await?;
                if after(&ended) == Next::GoOn {
                    *desk = self.sit_down().await?;
                }
                ended
            }
        };
        let next = after(&ended);
        Ok((calls.iter().zip(ended).map(|(c, o)| Turn { of: Some(c.clone()), ..Turn::new("tool", o.said) }).collect(), next))
    }

    fn tell_step(&self, step: &Step) {
        (self.all.tell)(Event::Step { chat_id: self.chat.clone(), message_id: self.answer.clone(), step: step.clone() });
    }

    /// One step, from its start to its end.
    async fn step(&self, ready: Ready, step: Step, room: usize) -> Result<Outcome> {
        let store = &self.all.store;
        let started = Instant::now();
        let step = Mutex::new(step);
        let change = |f: &dyn Fn(&mut Step), result: Option<&str>| {
            let mut s = step.lock().unwrap();
            f(&mut s);
            let saved = store.save_step(&s, result);
            self.tell_step(&s);
            saved
        };
        change(&|s| s.state = StepState::Running, None)?;
        let end = match ready {
            Ready::Wrong(why) => Outcome::failed(why, Value::Null),
            Ready::Use(tool, inputs) => {
                let id = step.lock().unwrap().id.clone();
                let ask = |shown: Value| -> BoxFuture<Reply> {
                    let id = id.clone();
                    let change = &change;
                    Box::pin(async move {
                        // open before it is shown, so that the quickest click finds it
                        let question = self.all.asking.open(&self.chat, &id);
                        let _ = change(&|s| (s.state, s.shown) = (StepState::Asking, shown.clone()), None);
                        let since = Instant::now();
                        let reply = question.wait().await;
                        *self.waited.lock().unwrap() += since.elapsed();
                        let _ = change(
                            &|s| {
                                s.state = StepState::Running;
                                if let Some(shown) = &reply.shown {
                                    s.shown = shown.clone();
                                }
                            },
                            None,
                        );
                        reply
                    })
                };
                let show = |shown: Value| {
                    // it is saved again when the step ends
                    let _ = change(&|s| s.shown = shown.clone(), None);
                };
                tool.run(inputs, &At { chat_id: &self.chat, message_id: &self.answer, room, show: &show, ask: &ask }).await
            }
        };
        let ended = |s: &mut Step| {
            s.state = end.state;
            s.shown = end.shown.clone();
            s.total_ms = Some(started.elapsed().as_millis() as i64);
        };
        change(&ended, Some(end.later.as_ref().unwrap_or(&end.said)))?;
        Ok(end)
    }
}

/// What comes after tools that were used together.
fn after(all: &[Outcome]) -> Next {
    if all.iter().any(|o| o.next == Next::Anew) {
        return Next::Anew;
    }
    // what goes wrong is still to be said or tried again
    let well = all.iter().all(|o| o.state == StepState::Done);
    if well && all.iter().any(|o| o.next == Next::Over) { Next::Over } else { Next::GoOn }
}

fn look_at(tools: &Tools, call: &ToolCall, before: &[Turn]) -> Ready {
    let Some(tool) = tools.iter().find(|t| t.spec().name == call.name) else {
        let names: Vec<&str> = tools.iter().map(|t| t.spec().name).collect();
        return Ready::Wrong(format!("There is no tool called \"{}\". You can use: {}.", call.name, names.join(", ")));
    };
    let Some(inputs) = call.read_inputs() else {
        return Ready::Wrong("The inputs were not a complete JSON object, so nothing was done. Write the call again.".into());
    };
    let same = before.iter().rev().filter_map(|t| t.of.as_ref()).take_while(|c| c.name == call.name && c.inputs == call.inputs).count();
    if same >= CIRCLES && !tool.repeats() {
        return Ready::Wrong("You already asked for exactly this, and the result above is still right. Use it, or do something else.".into());
    }
    Ready::Use(tool.clone(), inputs)
}

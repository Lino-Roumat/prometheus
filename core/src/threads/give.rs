//! Sharing work out. The model writes the list, the person starts it.

use super::by_name;
use crate::chat::Answers;
use crate::events::Event;
use crate::models::{Model, Place};
use crate::problem::Result;
use crate::store::{Chat, NewAnswer, NewChat, NewQuestion, JOB};
use crate::tools::{At, Outcome, Tool, ToolSpec};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// More than this at once is a model that cuts too fine.
const MOST: usize = 8;
const NAME: usize = 60;

const HINT: &str = "This is the main chat of the project: here the person says what they want, and larger work is done in threads. When they want something made of several parts, such as acts, chapters, pages, topics or options to compare, don't write those parts here, not even as a first draft. Call start_threads right away with one thread for each part, all in one call: the person sees that list and decides. The same when they ask for threads or agents. Questions, small talk and single pieces of work you answer yourself, right here.";

/// Small models would rather guess than ask, and a guess costs the work of every thread.
const UNKNOWN: &str = " This project is new and says nothing yet about what it is. When the person wants work on something of theirs and doesn't say what it is about, start nothing and write no draft: ask them in one short question first.";

pub struct Give {
    pub all: Answers,
    /// The main chat.
    pub chat: Chat,
    pub model: Model,
    pub effort: String,
}

#[derive(Deserialize)]
struct Job {
    #[serde(default, alias = "title")]
    name: String,
    #[serde(default, alias = "task", alias = "work")]
    job: String,
}

/// One line of the list, as the screen shows it.
#[derive(Serialize)]
struct Line {
    name: String,
    job: String,
    /// The thread that does it: known before the start when it goes on in one that is there.
    chat: Option<String>,
}

/// Small models write the list as text now and then, or a single thread without a list.
fn jobs(inputs: &Value) -> Vec<Job> {
    let list = &inputs["threads"];
    let read = list.as_str().and_then(|t| serde_json::from_str::<Value>(t).ok());
    let list = read.as_ref().unwrap_or(list);
    let one = |v: &Value| serde_json::from_value::<Job>(v.clone()).ok();
    let all = match list {
        Value::Array(all) => all.iter().filter_map(one).collect(),
        Value::Object(_) => one(list).into_iter().collect(),
        _ => one(inputs).into_iter().collect::<Vec<_>>(),
    };
    all.into_iter().filter(|j| !j.name.trim().is_empty() && !j.job.trim().is_empty()).collect()
}

fn short(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(NAME).collect()
}

fn names<'a>(all: impl IntoIterator<Item = &'a Line>) -> String {
    all.into_iter().map(|l| format!("\"{}\"", l.name)).collect::<Vec<_>>().join(", ")
}

impl Give {
    /// Neither the project nor this chat says what the work is about.
    fn knows_nothing(&self) -> Result<bool> {
        let p = self.all.store.project(self.chat.project_id.as_deref().unwrap_or_default())?;
        let said = !p.about.is_empty() || !p.instructions.is_empty() || !p.files.is_empty() || p.folder.is_some() || p.repo.is_some();
        // the question and the answer to it that is being written
        Ok(!said && self.all.store.messages(&self.chat.id)?.len() <= 2)
    }

    fn lines(&self, inputs: &Value) -> Result<Vec<Line>> {
        let project = self.chat.project_id.as_deref().unwrap_or_default();
        let mut out: Vec<Line> = vec![];
        for j in jobs(inputs) {
            let name = short(&j.name);
            // the same name twice in one list would be one thread with two jobs at once
            if out.iter().any(|l| l.name.to_lowercase() == name.to_lowercase()) {
                continue;
            }
            let there = by_name(&self.all.store, project, &self.chat.id, self.model.place == Place::Cloud, &name)?.filter(|c| c.title.to_lowercase() == name.to_lowercase());
            out.push(Line { name, job: j.job.trim().into(), chat: there.map(|c| c.id) });
        }
        Ok(out)
    }

    /// Begins one job, in a new thread or in one that is there. Returns the thread.
    fn begin(&self, line: &Line, web: bool) -> Result<String> {
        let store = &self.all.store;
        let new = NewAnswer { model: &self.model, effort: &self.effort, web };
        let question = NewQuestion { body: &line.job, written_by: Some(JOB), ..NewQuestion::default() };
        let (chat, answer) = match &line.chat {
            Some(chat) => (chat.clone(), store.ask(chat, &question, &new)?),
            None => store.start_chat(&NewChat { title: &line.name, named: true, project: self.chat.project_id.as_deref(), main: false }, &question, &new)?,
        };
        store.add_job(&self.chat.id, &chat)?;
        (self.all.tell)(Event::Chat { chat: store.chat(&chat)? });
        self.all.begin(chat.clone(), answer, self.model.clone(), self.effort.clone());
        (self.all.tell)(Event::Begun { chat_id: chat.clone() });
        Ok(chat)
    }

    fn start(&self, lines: &mut [Line], picked: &[usize]) -> Result<()> {
        let _one = self.all.one.lock().unwrap_or_else(|e| e.into_inner());
        let web = self.all.store.chat(&self.chat.id)?.web;
        self.all.hold_threads(&self.chat.id);
        for n in picked {
            // the person may have asked something in it while the list was waiting
            if lines[*n].chat.as_ref().is_some_and(|c| self.all.busy(c)) {
                lines[*n].chat = None;
            }
            lines[*n].chat = Some(self.begin(&lines[*n], web)?);
        }
        Ok(())
    }
}

#[async_trait]
impl Tool for Give {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "start_threads",
            about: "Shares work out: starts one thread for each job. Threads work by themselves and their results come back to this chat. A thread knows the project's instructions and files, but nothing that was said here. The person sees the list first and can say no.".into(),
            inputs: json!({ "type": "object", "properties": { "threads": { "type": "array", "items": { "type": "object", "properties": {
                "name": { "type": "string", "description": "Two to five words. The name of a thread that is already there gives that one more to do." },
                "job": { "type": "string", "description": "Everything it needs: what to do, what was decided here that matters for it, and what its result must hold." }
            }, "required": ["name", "job"] } } }, "required": ["threads"] }),
        }
    }

    fn hint(&self) -> String {
        let first = if self.knows_nothing().unwrap_or(false) { UNKNOWN } else { "" };
        format!("{HINT}{first}")
    }

    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let mut lines = match self.lines(&inputs) {
            Ok(l) => l,
            Err(p) => return Outcome::failed(format!("This failed inside Prometheus: {}", p.code), Value::Null),
        };
        if lines.is_empty() {
            return Outcome::failed("Nothing was started. Give a list of threads, each with a name and a job.", Value::Null);
        }
        if lines.len() > MOST {
            return Outcome::failed(format!("Nothing was started. {MOST} threads at once is the most: put small jobs together."), Value::Null);
        }
        let shown = json!({ "threads": lines });
        let mut question = shown.clone();
        question["ask"] = json!({ "what": "threads" });
        let reply = at.ask(question).await;
        if !reply.yes {
            return Outcome::refused(&reply, shown);
        }
        let mut picked: Vec<usize> = reply.picked.unwrap_or_else(|| (0..lines.len()).collect());
        picked.retain(|n| *n < lines.len());
        picked.dedup();
        if let Err(p) = self.start(&mut lines, &picked) {
            return Outcome::failed(format!("Not everything could be started ({}). Tell the person.", p.code), json!({ "threads": lines }));
        }
        let (started, left): (Vec<_>, Vec<_>) = lines.into_iter().enumerate().partition(|(n, _)| picked.contains(n));
        let (started, left): (Vec<Line>, Vec<Line>) = (started.into_iter().map(|(_, l)| l).collect(), left.into_iter().map(|(_, l)| l).collect());
        let without = if left.is_empty() { String::new() } else { format!(" The person left out {}.", names(&left)) };
        let shown = json!({ "threads": started });
        Outcome::done(
            format!("Started: {}.{without} They work now, and their results come to this chat by themselves. Tell the person that in one short sentence, then stop. Don't do their jobs here and don't guess what they will find.", names(&started)),
            shown,
        )
        .later(format!("Started: {}.{without}", names(&started)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_is_read_however_it_was_written() {
        let two = json!([{ "name": "Act one", "job": "Plan it" }, { "title": " Act two ", "task": "Plan it" }, { "name": "", "job": "x" }]);
        for inputs in [json!({ "threads": two }), json!({ "threads": two.to_string() })] {
            assert_eq!(jobs(&inputs).iter().map(|j| short(&j.name)).collect::<Vec<_>>(), ["Act one", "Act two"]);
        }
        assert_eq!(jobs(&json!({ "threads": { "name": "One", "job": "x" } })).len(), 1);
        assert_eq!(jobs(&json!({ "name": "One", "job": "x" })).len(), 1);
        assert!(jobs(&json!({ "threads": "soon" })).is_empty() && jobs(&json!({})).is_empty());
    }
}

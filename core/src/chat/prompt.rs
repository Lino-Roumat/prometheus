//! Turning a saved chat into what the model reads.

use super::attached::Attached;
use super::draft::from_js;
use super::fit;
use super::parts::whole;
use super::{project, recall};
use crate::cards;
use crate::files::news;
use crate::models::{Model, Place};
use crate::problem::{Problem, Result};
use crate::store::{Chat, FilesLeft, Message, State, Store, Used, ALONE, ANSWERS, JOB, RESULTS};
use crate::threads::told;
use crate::tools::Tools;
use crate::wire::{call_id, Picture, ToolCall, Turn};
use base64::{engine::general_purpose::STANDARD, Engine};

/// How to change something without writing all of it again. `src/panel/edits.ts` puts such changes in.
/// Only for a chat with something to change in it: a small model that knew of this answered "hi" with such a change.
const CHANGES: &str = "To change an earlier file, don't write all of it again. Write only the lines that change, like this:\n\n```html\n<<<<<<< SEARCH\nthe lines to change, copied exactly\n=======\nthe new lines\n>>>>>>> REPLACE\n```\n\nUse one such part for each place that changes. Everything else stays as it is.";

/// In a chat without anything to change yet. "hi" gets a title and a speech more often when this is left out.
const WHOLE: &str = "To change an earlier file, write all of it again under the same name.";

/// What the person clicked, as their next words. `trial/src/sim/script.rs` knows how this begins.
fn clicked(said: &str) -> String {
    if said.is_empty() { "I have answered your questions now. Go on with what I asked for.".into() } else { format!("My answers:\n{said}\n\nGo on with what I asked for, with these.") }
}

/// Kept short on purpose: small local models pay for every extra word in speed and attention.
fn instructions(files: bool, history: &[Message], shared: &[String]) -> String {
    let today = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc()).date();
    let first = format!("Today is {today}. Answer in the language of the question, in Markdown.");
    if files {
        return first;
    }
    let linked = |m: &Message| m.role == "user" && m.files.iter().any(|f| f.link.as_ref().is_some_and(|l| l.creation.is_some()) && !shared.contains(&f.id));
    let changes = if history.iter().any(|m| m.role == "assistant" && m.body.contains("```") || linked(m)) { CHANGES } else { WHOLE };
    // without the first of these sentences a small model answers "hi" with a web page
    format!("{first} Most questions only need words. When asked to make something, write a web page, app, game or chart as one ```html file, a diagram as ```mermaid, a document as ```markdown Its title, and any other file with its name after the language, like ```python main.py. The ```html file runs without internet, but Chart.js, D3, three.js, React and Tailwind load from their usual address, and localStorage is kept. {changes}")
}

/// The creations the person linked that belong to this project, so that a tool changes them for every chat in it.
/// Any other link is a copy, which the model changes in its answer.
fn shared(store: &Store, history: &[Message], chat: &Chat, tools: &Tools) -> Result<Vec<String>> {
    let mut out = vec![];
    if chat.project_id.is_none() || !tools.iter().any(|t| t.spec().name == "change_project_file") {
        return Ok(out);
    }
    for f in history.iter().flat_map(|m| &m.files) {
        let home = f.link.as_ref().and_then(|l| l.creation.as_ref()).map(|c| store.home_of(c)).transpose()?.flatten();
        if home.is_some_and(|id| id != chat.id && store.chat(&id).is_ok_and(|c| c.project_id == chat.project_id)) {
            out.push(f.id.clone());
        }
    }
    Ok(out)
}

/// `apart` when the files come with the last question instead.
fn turn(store: &Store, m: &Message, model: &Model, is_question: bool, added: &Added) -> Result<Turn> {
    let Added { all: added, shared, folder, apart } = *added;
    let mut text = String::new();
    let mut pictures = vec![];
    for f in m.files.iter().filter(|_| m.role == "user") {
        if shared.contains(&f.id) {
            text.push_str(&format!("[I linked \"{}\", which was made in this project. To change it, call change_project_file with this name.]\n\n", f.name));
        } else if !folder && f.link.as_ref().is_some_and(|l| l.creation.is_some()) {
            // without this a small model looked for a tool to change it with
            text.push_str(&format!("[I linked \"{}\", a copy of something made earlier. You can change it without a tool: write the lines to change into your answer, between SEARCH and REPLACE, and they are put in.]\n\n", f.name));
        }
        let Some(file) = added.files.get(&f.id) else { continue };
        match &file.data {
            None if apart && is_question => {}
            None if apart => text.push_str(&format!("[{} was added here. It comes with the last question.]\n\n", f.name)),
            None => text.push_str(&whole(std::slice::from_ref(file))),
            Some(data) if model.vision => pictures.push(Picture { mime: file.mime.clone(), base64: STANDARD.encode(data) }),
            _ if is_question => return Err(Problem::new("no_vision")),
            // the chat moved to a model that cannot see, so it is told a picture was here
            _ => text.push_str(&format!("[A picture was here: {}]\n\n", f.name)),
        }
    }
    if m.written_by.as_deref() == Some(JOB) {
        text.push_str(&told::job(&store.chat(&m.chat_id)?.title, &m.said));
    }
    text.push_str(&m.body);
    Ok(Turn { pictures, ..Turn::new(if m.role == "user" { "user" } else { "assistant" }, text) })
}

/// An answer that used tools, as the model wrote it: what it asked for, what came back, and its last words.
fn with_calls(m: &Message, used: &[Used]) -> Vec<Turn> {
    let mut out = vec![];
    let mut from = 0;
    for round in used.chunk_by(|a, b| a.round == b.round) {
        let to = from_js(&m.body, round[0].body_at).max(from);
        // the ids are our own, because some models refuse those of another
        let calls: Vec<ToolCall> = round.iter().map(|u| ToolCall { id: call_id(&u.id), name: u.tool.clone(), inputs: u.inputs.clone() }).collect();
        out.push(Turn { calls: calls.clone(), ..Turn::new("assistant", m.body[from..to].trim()) });
        out.extend(calls.into_iter().zip(round).map(|(c, u)| Turn { of: Some(c), ..Turn::new("tool", u.result.clone()) }));
        from = to;
    }
    let rest = m.body[from..].trim();
    // some models refuse a question right after a result
    let last = if !rest.is_empty() { rest } else if m.state == State::Done { "Here you go." } else { "I stopped here." };
    out.push(Turn::new("assistant", last));
    out
}

/// The same for a model that gets no tools now, to be told with the next question.
fn in_words(used: &[Used]) -> String {
    let lines: String = used.iter().map(|u| format!("\n- {} {}: {}", u.tool, u.inputs, u.result)).collect();
    format!("[For the answer above, these tools were used:{lines}]\n\n")
}

/// The project is not as the model left it when the person took its changes back.
fn undone(m: &Message) -> &'static str {
    match m.changes.as_ref().and_then(|c| c["state"].as_str()) {
        Some("undone" | "undoing") => "[I undid every change you made to the files in the answer above, so they are as they were before it.]\n\n",
        _ => "",
    }
}

/// What there was no room for, besides older messages.
#[derive(Default)]
pub struct Left {
    pub files: FilesLeft,
    pub facts: i64,
}

/// The files that come with the questions.
#[derive(Clone, Copy)]
struct Added<'a> {
    all: &'a Attached,
    shared: &'a [String],
    /// The model writes files itself, in the project's folder.
    folder: bool,
    apart: bool,
}

/// The conversation after the instructions, up to the question. `results` is the room for what threads bring, in
/// letters.
fn conversation(store: &Store, history: &[Message], model: &Model, tools: &Tools, added: &Added, results: usize) -> Result<Vec<Turn>> {
    let mut out: Vec<Turn> = vec![];
    let question = history.len().saturating_sub(1);
    let mut aside = String::new();
    // what the person answered to the questions of the answer before
    let mut said = String::new();
    for (n, m) in history.iter().enumerate() {
        // Recompute permitted facts for this question. Never replay a past lookup or
        // its answer, which can quote deleted or project-specific facts verbatim.
        if m.steps.iter().any(|s| s.shown["what"] == "memory")
            || (model.place == Place::Cloud && m.place == Some(Place::Local) && m.steps.iter().any(|s| !ALONE.contains(&s.tool.as_str()))) {
            continue;
        }
        if m.role == "assistant" {
            said = cards::said(&m.steps).join("\n");
        }
        let used = if m.steps.is_empty() { vec![] } else { store.used(&m.id)? };
        if !used.is_empty() && !tools.is_empty() {
            out.extend(with_calls(m, &used));
            aside.push_str(undone(m));
            continue;
        }
        if !used.is_empty() {
            aside.push_str(&in_words(&used));
            aside.push_str(undone(m));
        }
        if m.role == "assistant" && m.body.trim().is_empty() {
            // an answer that failed before its first word; its question goes with the next one
            continue;
        }
        let mut t = turn(store, m, model, n == question, added)?;
        if m.written_by.as_deref() == Some(ANSWERS) {
            t.text.push_str(&clicked(&std::mem::take(&mut said)));
        }
        if !m.brings.is_empty() {
            // the newest results in full as far as they fit, the older ones only so that they are not forgotten
            let room = if n == question { results } else { told::OLDER * m.brings.len() };
            // what it shared out was asked by the last question that somebody wrote
            let job = history[..n].iter().rfind(|q| q.role == "user" && q.written_by.as_deref() != Some(RESULTS)).is_some_and(|q| q.written_by.as_deref() == Some(JOB));
            t.text.insert_str(0, &told::brought(store, m, model.place == Place::Cloud, room, job)?);
        }
        if m.role == "user" {
            t.text.insert_str(0, &std::mem::take(&mut aside));
        }
        match out.last_mut().filter(|last| last.role == t.role) {
            // many models refuse two questions in a row
            Some(last) => {
                last.text.push_str("\n\n");
                last.text.push_str(&t.text);
                last.pictures.extend(t.pictures);
            }
            None => out.push(t),
        }
    }
    Ok(out)
}

/// Everything up to the question this answer belongs to, and what had to be left out.
pub fn turns(store: &Store, answer: &Message, model: &Model, memory: Option<u64>, tools: &Tools) -> Result<(Vec<Turn>, Left)> {
    let history = store.history(&answer.id, model.place == Place::Cloud)?;
    let chat = store.chat(&answer.chat_id)?;
    let shared = shared(store, &history, &chat, tools)?;
    let folder = tools.iter().any(|t| t.writes_files());
    let mut system = Turn::new("system", instructions(folder, &history, &shared));
    for hint in tools.iter().map(|t| t.hint()).filter(|h| !h.is_empty()) {
        system.text.push_str(&format!("\n\n{hint}"));
    }
    let project = chat.project_id.as_ref().map(|id| store.project(id)).transpose()?;
    // what tools find needs room too
    let memory = if tools.is_empty() { memory } else { memory.map(|m| m / 4 * 3) };
    // before the files, which measure how much room is left
    let facts = recall::add(&mut system.text, store, project.as_ref().map(|p| p.id.as_str()), model, memory, tools)?;
    let files = project.as_ref().map(|p| project::Files::read(store, p, model)).transpose()?.unwrap_or_default();
    // a short "and the other one?" only makes sense with the question before it
    let asked: Vec<&str> = history.iter().rev().filter(|m| m.role == "user" && m.written_by.as_deref() != Some(ANSWERS)).take(2).map(|m| m.body.as_str()).collect();
    let asked = asked.join(" ");
    let mut left = Left { facts, ..Left::default() };

    let added = Attached::read(store, &history)?;
    // half of the memory, at a careful three letters for each token
    let results = memory.map_or(100_000, |m| fit::room(m) as usize / 2 * 3);
    let mut out = vec![system];
    out.extend(conversation(store, &history, model, tools, &Added { all: &added, shared: &shared, folder, apart: false }, results)?);
    let mut attached = 0;
    if let Some(m) = memory {
        let taken = files.cost(fit::room(m));
        if !added.stay(&out, m, taken) {
            out.truncate(1);
            out.extend(conversation(store, &history, model, tools, &Added { all: &added, shared: &shared, folder, apart: true }, results)?);
            attached = added.with_last(&mut out, m, taken, &asked);
        }
    }
    if chat.project_id.is_some() && !tools.is_empty() {
        let last = out.len() - 1;
        out[last].text.insert_str(0, &told::list(store, &chat, model.place == Place::Cloud)?);
    }
    if chat.project_id.is_some() {
        let can = tools.iter().any(|t| t.spec().name == "change_project_file");
        let last = out.len() - 1;
        out[last].text.insert_str(0, &news(store, &chat.id, model, can, memory.map_or(u64::MAX, |m| fit::room(m) / 4))?);
    }
    if let Some(p) = &project {
        left.files = project::add(&mut out, p, files, memory, &asked);
    }
    left.files.attached = attached;
    Ok((out, left))
}

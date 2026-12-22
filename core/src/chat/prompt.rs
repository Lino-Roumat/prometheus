//! Turning a saved chat into what the model reads.

use super::project::{self, file_block};
use crate::models::Model;
use crate::problem::{Problem, Result};
use crate::store::{FilesLeft, Message, Store};
use crate::wire::{Picture, Turn};
use base64::{engine::general_purpose::STANDARD, Engine};

/// Kept short on purpose: small local models pay for every extra word in speed and attention.
fn instructions() -> String {
    let today = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc()).date();
    format!("Today is {today}. Answer in the language of the question, in Markdown. When a code block is a whole file, put its name after the language, like ```python main.py. Write a web page as one ```html file that loads nothing from the internet, and a document worth keeping as ```markdown Its title. To change an earlier file, write all of it again under the same name.")
}

fn turn(store: &Store, m: &Message, model: &Model, is_question: bool) -> Result<Turn> {
    let mut text = String::new();
    let mut pictures = vec![];
    for f in &m.files {
        let file = store.file(&f.id)?;
        match (file.text, file.data) {
            (Some(t), _) => text.push_str(&file_block(&f.name, &t)),
            (_, Some(data)) if model.vision => pictures.push(Picture { mime: file.mime, base64: STANDARD.encode(data) }),
            _ if is_question => return Err(Problem::new("no_vision")),
            // the chat moved to a model that cannot see, so it is told a picture was here
            _ => text.push_str(&format!("[A picture was here: {}]\n\n", f.name)),
        }
    }
    text.push_str(&m.body);
    Ok(Turn { role: if m.role == "user" { "user" } else { "assistant" }, text, pictures })
}

/// Everything up to the question this answer belongs to, and what could not be read of the project's files.
pub fn turns(store: &Store, answer: &Message, model: &Model, memory: Option<u64>) -> Result<(Vec<Turn>, FilesLeft)> {
    let mut out = vec![Turn { role: "system", text: instructions(), pictures: vec![] }];
    let history = store.messages_before(&answer.id)?;
    let question = history.len().saturating_sub(1);
    for (n, m) in history.iter().enumerate() {
        if m.role == "assistant" && m.body.trim().is_empty() {
            // an answer that failed before its first word; its question goes with the next one
            continue;
        }
        let t = turn(store, m, model, n == question)?;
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
    let mut left = FilesLeft::default();
    if let Some(id) = store.chat(&answer.chat_id)?.project_id {
        // a short "and the other one?" only makes sense with the question before it
        let asked: Vec<&str> = history.iter().rev().filter(|m| m.role == "user").take(2).map(|m| m.body.as_str()).collect();
        left = project::add(&mut out, store, &store.project(&id)?, model, memory, &asked.join(" "))?;
    }
    Ok((out, left))
}

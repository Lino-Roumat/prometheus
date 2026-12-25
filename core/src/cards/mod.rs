//! Cards the person answers with a click.
//! - `ask.rs`: questions with choices, when the model needs something only the person can tell. The answer waits,
//!   ends with what they said, and the model goes on in a new one.
//! - `quiz.rs`: a quiz. Nothing waits for it: it stays in the chat, and the person can finish it at any time.
//! - `answer.rs`: what happens when they click.
//!
//! What was answered is saved in the step with each click, in order, so the question after the last answer is the
//! one on every screen. When Prometheus was closed halfway, the questions are still there.

mod answer;
mod ask;
mod quiz;

pub(crate) use ask::{said, ASK};
pub(crate) use quiz::QUIZ;

use crate::chat::{from_js, Answers};
use crate::problem::Result;
use crate::store::Message;
use crate::tools::{Tool, Tools};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::sync::Arc;

/// Work that a chat gave to a thread doesn't ask the person, because everything else waits for it.
pub(crate) fn offered(all: &Answers, answer: &str) -> Result<Tools> {
    let by_person = all.store.job_number(answer)?.is_none();
    let quiz: Arc<dyn Tool> = Arc::new(quiz::Quiz { last: by_person });
    Ok(if by_person { vec![Arc::new(ask::Ask), quiz] } else { vec![quiz] })
}

/// For the page of a chat in an export: the words of a message, with what was asked and answered where it stands.
pub(crate) fn page(m: &Message) -> String {
    let (mut parts, mut from) = (vec![], 0);
    for s in &m.steps {
        let quiz = Some(s).filter(|s| s.tool == QUIZ).and_then(|s| shown::<quiz::Test>(&s.shown)).map(|q| q.page());
        let Some(card) = quiz.or_else(|| said(std::slice::from_ref(s)).pop()) else { continue };
        let to = from_js(&m.body, s.body_at).max(from);
        parts.extend([m.body[from..to].to_string(), card]);
        from = to;
    }
    parts.push(m.body[from..].into());
    parts.iter().map(|p| p.trim()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n\n")
}

/// What a step shows, read back.
fn shown<T: DeserializeOwned>(v: &Value) -> Option<T> {
    serde_json::from_value(v.clone()).ok()
}

/// A list the model wrote, which small ones write as text now and then, or as a single thing without a list.
fn list(inputs: &Value, name: &str) -> Vec<Value> {
    let read = inputs[name].as_str().and_then(|t| serde_json::from_str::<Value>(t).ok());
    match read.as_ref().unwrap_or(&inputs[name]) {
        Value::Array(all) => all.clone(),
        Value::Object(one) => vec![Value::Object(one.clone())],
        _ => vec![inputs.clone()],
    }
}

/// The first of these fields that holds words. Models don't always use the name they were told.
fn words(v: &Value, names: &[&str]) -> String {
    names.iter().find_map(|n| text(&v[*n])).unwrap_or_default()
}

fn text(v: &Value) -> Option<String> {
    let t = match v {
        Value::String(s) => s.split_whitespace().collect::<Vec<_>>().join(" "),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => return None,
    };
    Some(t).filter(|t| !t.is_empty())
}

const CHOICES: [&str; 3] = ["choices", "options", "answers"];
const QUESTION: [&str; 3] = ["question", "text", "title"];

/// The choices of a question, in whatever form.
fn choices(v: &Value) -> Vec<Value> {
    let found = CHOICES.iter().map(|n| &v[*n]).find(|c| !c.is_null());
    let read = found.and_then(Value::as_str).and_then(|t| serde_json::from_str::<Value>(t).ok());
    match read.as_ref().or(found) {
        Some(Value::Array(all)) => all.clone(),
        // {"A": "Lisbon", "B": "Porto"}
        Some(Value::Object(all)) => all.values().cloned().collect(),
        _ => vec![],
    }
}

/// Without the letter or number that models put in front of a choice, such as "A) " or "2. ".
fn bare(choice: &str) -> &str {
    let mut c = choice.chars();
    let mark = c.next().is_some_and(|l| l.is_ascii_uppercase() || l.is_ascii_digit()) && c.next().is_some_and(|l| l == ')' || l == '.' || l == ':');
    match c.as_str().strip_prefix(' ') {
        Some(rest) if mark && !rest.trim().is_empty() => rest.trim(),
        _ => choice.trim(),
    }
}

/// For comparing what a model wrote twice.
fn plain(t: &str) -> String {
    bare(t).trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()
}

/// The choice these words mean: the same words, or the only one that holds them.
fn which(all: &[String], wanted: &str) -> Option<usize> {
    // a sign alone, such as "+", is nothing but itself
    if let Some(n) = all.iter().position(|c| c == bare(wanted)) {
        return Some(n);
    }
    let wanted = plain(wanted);
    if wanted.is_empty() {
        return None;
    }
    let all: Vec<String> = all.iter().map(|c| plain(c)).collect();
    all.iter().position(|c| *c == wanted).or_else(|| {
        let words = |t: &str| format!(" {} ", t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "));
        let near: Vec<usize> = all.iter().enumerate().filter(|(_, c)| !c.is_empty() && (words(c).contains(&words(&wanted)) || words(&wanted).contains(&words(c)))).map(|(n, _)| n).collect();
        (near.len() == 1).then(|| near[0])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn marks_in_front_of_a_choice_go() {
        for (wrote, is) in [("A) Lisbon", "Lisbon"), ("2. Porto", "Porto"), ("Lisbon", "Lisbon"), ("1.5 metres", "1.5 metres"), ("A", "A"), ("I. Newton", "Newton"), ("3: ", "3:"), ("é", "é")] {
            assert_eq!(bare(wrote), is);
        }
    }

    #[test]
    fn the_choice_meant_is_found() {
        let c = all(&["The Ming dynasty", "The Han dynasty", "1949", "Xi’an", "+", "-"]);
        for (wanted, n) in [("Ming", Some(0)), ("the han dynasty.", Some(1)), ("C) 1949", Some(2)), ("dynasty", None), ("Tang", None), ("", None), ("Xi’an, then Chang’an", Some(3)), ("-", Some(5)), ("*", None)] {
            assert_eq!(which(&c, wanted), n, "{wanted}");
        }
    }
}

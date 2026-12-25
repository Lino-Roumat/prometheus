//! What the pretend models say when they work with Max: they try again, compare, look for mistakes, repair, and look
//! over their work. See core/src/chat/max/words.rs.
//!
//! In a question, "Tries: a | b | c" gives another answer each time. Whoever compares takes the first one that holds
//! "right". Whoever checks finds something wrong in each one that holds "flaw", and repairing makes it "right".
//! Told what its program prints, a model says that and "right". "Badly" makes it "worse" instead. "hello" is small talk.

use super::script::last_question;
use super::Shared;
use serde_json::Value;

pub const ASIDES: [&str; 5] = ["Now look at your work", "Now test your work", "Now think of the person", "All of the work is done", "Your JavaScript was run now"];

fn text(m: &Value) -> &str {
    m["content"].as_str().unwrap_or("")
}

pub fn is_review(m: &Value) -> bool {
    ASIDES[..3].iter().any(|a| text(m).starts_with(a))
}

/// What the question asks for now: at first what stands before "Review:", and then what follows each of them.
pub fn part<'a>(b: &Value, q: &'a str) -> &'a str {
    let looks = b["messages"].as_array().into_iter().flatten().filter(|m| is_review(m)).count();
    q.split("Review:").nth(looks).unwrap_or("")
}

fn between<'a>(q: &'a str, from: &str, to: &str) -> Option<&'a str> {
    q.split_once(from)?.1.split(to).next().map(str::trim)
}

pub fn said(b: &Value, q: &str, state: &Shared) -> Option<String> {
    if q.starts_with("Somebody writes this in a chat") {
        return Some(if q.contains("hello") { "Yes." } else { "No." }.into());
    }
    if q.contains("Don't answer this yourself now.") {
        let all: Vec<&str> = q.split("=== Answer ").skip(1).collect();
        let best = all.iter().position(|a| a.contains("right")).unwrap_or(0);
        return Some(format!("I compared them.\nBest: {}", (b'A' + best as u8) as char));
    }
    if let (true, Some(answer)) = (q.contains("This answer is about to be given:"), between(q, "=== Answer ===", "=== End ===")) {
        return Some(if answer.contains("flaw") { "There is a flaw in it.\nVerdict: repair" } else { "I found nothing.\nVerdict: fine" }.into());
    }
    if let (true, Some(answer)) = (q.contains("This is the best answer so far:"), between(q, "=== Answer ===", "=== End ===")) {
        return Some(answer.replace("flaw", if q.contains("Badly") { "worse" } else { "right" }));
    }
    let last = b["messages"].as_array()?.last()?;
    if let Some(prints) = text(last).strip_prefix("Your JavaScript was run now, and this is what it really prints:\n") {
        return Some(format!("It is {}, and that is right", prints.lines().next()?));
    }
    if text(last).starts_with(ASIDES[3]) {
        return Some("Everything is made, and this is how to try it.".into());
    }
    let tries = q.split_once("Tries:")?.1.split("\n\n[").next()?.split("\n\nUse calculate").next()?;
    let same = |b: &Value| { let one = last_question(b); one.contains("Tries:") && !one.contains("=== Answer") && !one.contains("Somebody writes") };
    // this one is among them already
    let before = state.asked.lock().unwrap().iter().filter(|(_, b)| same(b)).count() - 1;
    let tries: Vec<&str> = tries.split('|').map(str::trim).collect();
    Some(tries[before % tries.len()].into())
}

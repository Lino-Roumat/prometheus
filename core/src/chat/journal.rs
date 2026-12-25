//! What a model did earlier, in one line for each round, when there is no more room for all of it. Made from
//! the rounds themselves and not by a model, so that nothing in it is invented.

use super::fit::{cut, tokens};
use crate::cards::ASK;
use crate::wire::{ToolCall, Turn};
use serde_json::Value;

const BEGIN: &str = "\n\n[What you already did for this, in short. What you read is gone, so read again what you need:";
const END: &str = "\n]";
/// The input that says most about a call.
const TELLING: [&str; 5] = ["path", "command", "query", "url", "text"];

pub fn first_line(text: &str, letters: usize) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let short: String = line.chars().take(letters).collect();
    if short.len() < line.len() { short + "…" } else { short }
}

fn about(call: &ToolCall) -> String {
    let inputs = call.tidy_inputs();
    let words = TELLING.iter().find_map(|k| inputs[*k].as_str()).or_else(|| inputs.as_object()?.values().find_map(Value::as_str));
    format!("{} {}", call.name, first_line(words.unwrap_or(""), 120)).trim().into()
}

/// What the person said to a question is worth more than the first line.
fn found(call: &ToolCall, text: &str) -> String {
    if call.name == ASK { first_line(&text.split_whitespace().collect::<Vec<_>>().join(" "), 600) } else { first_line(text, 120) }
}

/// Notes one round with the question it was for. The oldest lines go when they cost more than `most`.
pub fn add(question: &mut String, round: &[Turn], most: u64) {
    let did: Vec<String> = round.iter().filter_map(|t| t.of.as_ref().map(|c| format!("{}: {}", about(c), found(c, &t.text)))).collect();
    let said = first_line(&round[0].text, 160);
    let line = format!("\n- {said}{}{}", if said.is_empty() { "" } else { " " }, did.join("; "));
    let from = question.rfind(BEGIN).filter(|_| question.ends_with(END));
    let mut lines = match from {
        Some(at) => question.split_off(at)[BEGIN.len()..].trim_end_matches(END).to_string(),
        None => String::new(),
    };
    lines.push_str(&line);
    let mut all: Vec<&str> = lines.split("\n- ").skip(1).collect();
    // the first line says how many went before
    let mut gone = all[0].strip_prefix('(').and_then(|l| l.strip_suffix(" more before this)")).and_then(|n| n.parse().ok()).unwrap_or(0);
    if gone > 0 {
        all.remove(0);
    }
    let mut cost: u64 = all.iter().map(|l| tokens(l)).sum();
    while cost > most && all.len() > 1 {
        cost -= tokens(all.remove(0));
        gone += 1;
    }
    let first = if gone > 0 { format!("\n- ({gone} more before this)") } else { String::new() };
    let lines: String = all.iter().map(|l| format!("\n- {l}")).collect();
    question.push_str(&format!("{BEGIN}{first}{lines}{END}"));
}

/// The inputs of a call with its long texts shortened, still a whole object.
pub fn short_inputs(call: &ToolCall, letters: usize) -> String {
    if call.inputs.len() <= letters {
        return call.inputs.clone();
    }
    let mut inputs = call.tidy_inputs();
    for v in inputs.as_object_mut().into_iter().flat_map(|o| o.values_mut()) {
        if let Value::String(s) = v {
            *s = cut(s, letters);
        }
    }
    inputs.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round(said: &str, path: &str, found: &str) -> Vec<Turn> {
        let c = ToolCall { id: "1".into(), name: "read_file".into(), inputs: format!("{{\"a\":\"b\",\"path\":\"{path}\"}}") };
        vec![Turn { calls: vec![c.clone()], ..Turn::new("assistant", said) }, Turn { of: Some(c), ..Turn::new("tool", found) }]
    }

    #[test]
    fn rounds_become_lines_and_the_question_stays() {
        let mut q = String::from("Mend the sail");
        add(&mut q, &round("I look first.", "sail.js", "sail.js, 2 lines\nlet x"), 1000);
        add(&mut q, &round("", "mast.js", "There is no mast.js."), 1000);
        assert_eq!(q, "Mend the sail\n\n[What you already did for this, in short. What you read is gone, so read again what you need:\n- I look first. read_file sail.js: sail.js, 2 lines\n- read_file mast.js: There is no mast.js.\n]");
    }

    #[test]
    fn the_oldest_lines_go_first() {
        let mut q = String::from("Go");
        for n in 0..50 {
            add(&mut q, &round("", &format!("file{n}.js"), "fine"), 200);
        }
        assert!(q.starts_with("Go\n\n[What you already did for this, in short. What you read is gone, so read again what you need:\n- (3"), "{q}");
        assert!(q.contains("file49.js") && !q.contains("file9.js") && tokens(&q) < 230, "{q}");
        assert_eq!(q.matches("more before").count(), 1);
        let (said, _) = q.split_once("what you need:\n- (").unwrap().1.split_once(' ').unwrap();
        assert_eq!(said.parse::<usize>().unwrap() + q.matches("\n- read_file").count(), 50);
    }

    #[test]
    fn long_inputs_stay_an_object() {
        let c = ToolCall { inputs: serde_json::json!({ "path": "a", "text": "é\n".repeat(900) }).to_string(), ..ToolCall::default() };
        let short: Value = serde_json::from_str(&short_inputs(&c, 300)).unwrap();
        assert_eq!(short["path"], "a");
        assert!(short["text"].as_str().unwrap().contains("left out") && short_inputs(&c, 300).len() < 800);
    }
}

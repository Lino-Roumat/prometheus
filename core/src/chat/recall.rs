//! What Prometheus remembers, told to the model with each question. The one place that decides
//! whether a model may know it: a cloud model only when the person allowed that.

use super::fit::tokens;
use crate::models::{Model, Place};
use crate::problem::Result;
use crate::store::{Kind, Memory, Store};
use crate::tools::Tools;

const SAVES: &str = "\n\nLasting facts about the person are saved to memory by themselves after your answer. If the person asks you to remember or forget something, just confirm it in a few words.";
const CANNOT_SAVE: &str = "\n\nYou cannot save anything to memory in this chat. If the person asks you to remember something for other chats, say that Prometheus only saves it in chats with local models, or by hand on its Memory page.";

/// The same for a model that can do it with a tool, see `inside/add.rs`.
const ASK_TO_SAVE: &str = "\n\nNothing is saved to memory by itself in this chat. Only when the person asks you to remember something for other chats, save it with add_to_prometheus.";

/// Adds the facts to the instructions. Returns how many did not fit.
pub fn add(system: &mut String, store: &Store, project_id: Option<&str>, model: &Model, memory: Option<u64>, tools: &Tools) -> Result<i64> {
    if !store.memory_on()? {
        return Ok(0);
    }
    let cloud = model.place == Place::Cloud;
    let mut left = 0;
    if !cloud || store.memory_in_cloud()? {
        // facts are short, so this holds a hundred or more, and the conversation keeps its room
        let room = memory.map_or(2000, |m| (m / 8).min(2000));
        let facts = store.facts_for(project_id)?;
        let all = facts.len();
        let kept = newest_that_fit(facts, room);
        left = (all - kept.len()) as i64;
        system.push_str(&list(&kept));
    }
    let can = tools.iter().any(|t| t.spec().name == crate::inside::ADD);
    system.push_str(if !cloud { SAVES } else if can { ASK_TO_SAVE } else { CANNOT_SAVE });
    Ok(left)
}

pub fn newest_that_fit(mut facts: Vec<Memory>, room: u64) -> Vec<Memory> {
    let mut used = 0;
    let fitting = facts.iter().take_while(|m| {
        used += tokens(&m.text);
        used <= room
    });
    let n = fitting.count();
    facts.truncate(n);
    facts
}

fn list(facts: &[Memory]) -> String {
    let mut out = String::new();
    for (kind, title) in [(Kind::You, "About the person"), (Kind::Answers, "How the person likes answers"), (Kind::Project, "About this project")] {
        // oldest first, so a new fact leaves the words before it as they were
        let lines: String = facts.iter().rev().filter(|m| m.kind == kind).map(|m| format!("\n- {}", m.text)).collect();
        if !lines.is_empty() {
            out.push_str(&format!("\n\n{title}:{lines}"));
        }
    }
    if out.is_empty() {
        return out;
    }
    format!("\n\nThis is what you remember from earlier chats. \"You\" in these lines means the person you are talking to, not yourself. Use it where it helps, and don't bring it up without a reason.{out}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fact(n: usize, kind: Kind) -> Memory {
        Memory { id: n.to_string(), kind, project_id: None, text: format!("Fact number {n} is here."), chat_id: None, by_person: true, learned_at: 0 }
    }

    #[test]
    fn the_newest_are_kept_and_listed_by_kind() {
        let facts = vec![fact(3, Kind::Answers), fact(2, Kind::You), fact(1, Kind::You)];
        assert_eq!(newest_that_fit(facts.clone(), 1000).len(), 3);
        assert_eq!(newest_that_fit(facts.clone(), 25), facts[..2]);
        let text = list(&facts);
        assert!(text.contains("About the person:\n- Fact number 1 is here.\n- Fact number 2 is here.\n\nHow the person likes answers:\n- Fact number 3"), "{text}");
        assert_eq!(list(&[]), "");
    }
}

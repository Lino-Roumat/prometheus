//! Making a conversation fit in the model's memory. Long results of tools are shortened first, then the
//! oldest messages go, and the person is told how many.

use crate::problem::{Problem, Result};
use crate::tools::Tools;
use crate::wire::Turn;

/// Pictures cost roughly this much, whatever their size.
pub const PICTURE: u64 = 1200;
/// What stays of a tool's result that had to be shortened, in letters.
const SHORT: usize = 300;

/// A careful guess: about 3.5 letters per token in Latin script, one token per letter elsewhere.
pub fn tokens(text: &str) -> u64 {
    let plain = text.chars().filter(|c| (*c as u32) < 0x250).count() as u64;
    let other = text.chars().count() as u64 - plain;
    plain * 2 / 7 + other + 4
}

pub fn cost(t: &Turn) -> u64 {
    let calls: u64 = t.calls.iter().map(|c| tokens(&c.name) + tokens(&c.inputs) + 10).sum();
    tokens(&t.text) + tokens(&t.thinking) + PICTURE * t.pictures.len() as u64 + calls
}

/// What a conversation may take, keeping room for the answer.
pub fn room(memory: u64) -> u64 {
    memory - (memory / 4).min(8192)
}

/// The memory that is left beside the descriptions of the tools.
pub fn beside(memory: Option<u64>, tools: &Tools) -> Option<u64> {
    let cost: u64 = tools.iter().map(|t| t.spec()).map(|s| tokens(&s.about) + tokens(&s.inputs.to_string()) + 20).sum();
    memory.map(|m| m.saturating_sub(cost).max(1))
}

/// Keeps the beginning and the end, where the most telling words usually are.
fn cut(text: &str, letters: usize) -> String {
    let all = text.chars().count();
    if all <= letters + 40 {
        return text.into();
    }
    let head: String = text.chars().take(letters * 2 / 3).collect();
    let tail: String = text.chars().skip(all - letters / 3).collect();
    format!("{head}\n[... {} letters left out to save space ...]\n{tail}", all - letters)
}

/// Makes everything fit, keeping room for the answer. `turns` starts with the instructions; those, the
/// last question and what followed it always stay. Returns how many messages were dropped.
pub fn fit(turns: &mut Vec<Turn>, memory: Option<u64>) -> Result<i64> {
    let Some(memory) = memory else { return Ok(0) };
    let mut costs: Vec<u64> = turns.iter().map(cost).collect();
    let mut total: u64 = costs.iter().sum();
    if total <= room(memory) {
        return Ok(0);
    }
    let question = turns.iter().rposition(|t| t.role == "user").unwrap_or(turns.len() - 1);
    let newest = turns.iter().rposition(|t| !t.calls.is_empty()).filter(|n| *n > question);
    // Each change makes a local model read everything after it again, so in the middle of an answer
    // more room is made than is needed now.
    let room = if newest.is_some() { room(memory) * 3 / 4 } else { room(memory) };
    let shorten = |turns: &mut [Turn], total: &mut u64, costs: &mut [u64], from: usize, to: usize| {
        for n in from..to {
            if *total > room && turns[n].of.is_some() {
                turns[n].text = cut(&turns[n].text, SHORT);
                *total -= costs[n];
                costs[n] = cost(&turns[n]);
                *total += costs[n];
            }
        }
    };
    shorten(turns, &mut total, &mut costs, 1, question);
    let mut from = 1;
    while total > room && from < question {
        total -= costs[from];
        from += 1;
    }
    // never begin with an answer whose question is gone
    while from < question && from > 1 && turns[from].role != "user" {
        total -= costs[from];
        from += 1;
    }
    // our guess is careful, so a question slightly over is still worth trying
    if costs[0] + costs[question] > memory {
        return Err(Problem::new("too_long"));
    }
    if let Some(newest) = newest {
        shorten(turns, &mut total, &mut costs, question, newest);
        // what was just found is worth the most, so it shares all the room that is left
        let results = turns.len() - newest - 1;
        let found: u64 = costs[newest + 1..].iter().sum();
        if total > room && results > 0 {
            let each = room.saturating_sub(total - found) as usize * 3 / results;
            turns[newest + 1..].iter_mut().for_each(|t| t.text = cut(&t.text, each.max(SHORT)));
        }
    }
    let dropped = turns.drain(1..from).filter(|t| t.of.is_none() && t.calls.is_empty()).count();
    Ok(dropped as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::ToolCall;

    fn turn(role: &'static str, letters: usize) -> Turn {
        Turn::new(role, "a".repeat(letters))
    }

    fn call(letters: usize) -> [Turn; 2] {
        let c = ToolCall { id: "1".into(), name: "read".into(), inputs: "{}".into() };
        [Turn { calls: vec![c.clone()], ..turn("assistant", 10) }, Turn { of: Some(c), ..turn("tool", letters) }]
    }

    #[test]
    fn old_results_are_shortened_before_messages_are_dropped() {
        let mut t = vec![turn("system", 70), turn("user", 70)];
        t.extend(call(10_000));
        t.extend([turn("assistant", 70), turn("user", 70)]);
        assert_eq!(fit(&mut t, Some(2000)).unwrap(), 0);
        assert_eq!(t.len(), 6);
        assert!(t[3].text.len() < 400 && t[3].text.contains("left out"));
    }

    #[test]
    fn in_the_middle_of_an_answer_the_newest_result_keeps_the_most() {
        let mut t = vec![turn("system", 70), turn("user", 700), turn("assistant", 700), turn("user", 70)];
        t.extend(call(9000));
        t.extend(call(9000));
        assert_eq!(fit(&mut t, Some(4000)).unwrap(), 2);
        assert_eq!(t[1].text.len(), 70, "the question stays");
        assert!(t[3].text.len() < 400 && t[5].text.len() > 4000, "{} {}", t[3].text.len(), t[5].text.len());
        assert!(t.iter().map(cost).sum::<u64>() <= room(4000));
    }

    fn chat() -> Vec<Turn> {
        let mut t = vec![turn("system", 70)];
        for _ in 0..5 {
            t.push(turn("user", 700));
            t.push(turn("assistant", 700));
        }
        t.push(turn("user", 70));
        t
    }

    #[test]
    fn everything_stays_when_it_fits() {
        let mut t = chat();
        assert_eq!(fit(&mut t, Some(100_000)).unwrap(), 0);
        assert_eq!(fit(&mut t, None).unwrap(), 0);
        assert_eq!(t.len(), 12);
    }

    #[test]
    fn the_oldest_go_first_in_whole_exchanges() {
        let mut t = chat();
        let gone = fit(&mut t, Some(1200)).unwrap();
        assert!(gone > 0 && gone % 2 == 0, "{gone}");
        assert_eq!(t.len() as i64, 12 - gone);
        assert_eq!((t[0].role, t[1].role), ("system", "user"));
        assert_eq!(t.last().unwrap().text.len(), 70);
    }

    #[test]
    fn a_question_that_can_never_fit_is_refused() {
        let mut t = vec![turn("system", 10), turn("user", 100_000)];
        assert_eq!(fit(&mut t, Some(4096)).unwrap_err().code, "too_long");
    }
}

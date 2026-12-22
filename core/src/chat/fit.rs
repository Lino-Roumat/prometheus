//! Making a conversation fit in the model's memory. The oldest messages go first, and the person is told how many.

use crate::problem::{Problem, Result};
use crate::wire::Turn;

/// Pictures cost roughly this much, whatever their size.
pub const PICTURE: u64 = 1200;

/// A careful guess: about 3.5 letters per token in Latin script, one token per letter elsewhere.
pub fn tokens(text: &str) -> u64 {
    let plain = text.chars().filter(|c| (*c as u32) < 0x250).count() as u64;
    let other = text.chars().count() as u64 - plain;
    plain * 2 / 7 + other + 4
}

pub fn cost(t: &Turn) -> u64 {
    tokens(&t.text) + PICTURE * t.pictures.len() as u64
}

/// What a conversation may take, keeping room for the answer.
pub fn room(memory: u64) -> u64 {
    memory - (memory / 4).min(8192)
}

/// Drops the oldest messages until the rest fits, keeping room for the answer.
/// `turns` starts with the instructions and ends with the question; both always stay.
/// Returns how many were dropped.
pub fn fit(turns: &mut Vec<Turn>, memory: Option<u64>) -> Result<i64> {
    let Some(memory) = memory else { return Ok(0) };
    let room = room(memory);
    let costs: Vec<u64> = turns.iter().map(cost).collect();
    let mut total: u64 = costs.iter().sum();
    let last = turns.len() - 1;
    let mut from = 1;
    while total > room && from < last {
        total -= costs[from];
        from += 1;
    }
    // never begin with an answer whose question is gone
    while from < last && turns[from].role == "assistant" {
        from += 1;
    }
    // our guess is careful, so a question slightly over is still worth trying
    if costs[0] + costs[last] > memory {
        return Err(Problem::new("too_long"));
    }
    turns.drain(1..from);
    Ok(from as i64 - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(role: &'static str, letters: usize) -> Turn {
        Turn { role, text: "a".repeat(letters), pictures: vec![] }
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

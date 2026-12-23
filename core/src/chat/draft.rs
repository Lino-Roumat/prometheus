//! What has arrived of an answer that is being written.

use crate::store::Usage;
use crate::wire::{Piece, ToolCall};
use serde_json::Value;
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

#[derive(Default)]
pub struct Draft {
    pub body: String,
    pub thinking: String,
    /// How much of each the screen already has, in bytes.
    pub shown: (usize, usize),
    /// Where this round began in each. A round is what a model writes before it uses tools or ends.
    round: (usize, usize),
    calls: Vec<ToolCall>,
    sealed: Vec<Value>,
    thinking_from: Option<Instant>,
    pub thinking_ms: Option<i64>,
    /// What the rounds that ended took.
    pub usage: Usage,
}

/// What a model wrote in one round.
pub struct Round {
    pub text: String,
    pub thinking: String,
    pub calls: Vec<ToolCall>,
    pub sealed: Vec<Value>,
}

impl Draft {
    pub fn add(&mut self, p: Piece) {
        match p {
            Piece::Thinking(t) => {
                self.thinking_from.get_or_insert_with(Instant::now);
                add_words(&mut self.thinking, &mut self.round.1, &t);
            }
            Piece::Text(t) => {
                self.stop_thinking();
                add_words(&mut self.body, &mut self.round.0, &t);
            }
            Piece::Call(c) => self.calls.push(c),
            Piece::Sealed(s) => self.sealed.extend(s),
        }
    }

    pub fn stop_thinking(&mut self) {
        if let Some(from) = self.thinking_from.take() {
            *self.thinking_ms.get_or_insert(0) += from.elapsed().as_millis() as i64;
        }
    }

    pub fn end_round(&mut self) -> Round {
        self.stop_thinking();
        let round = Round {
            text: self.body[self.round.0..].trim().into(),
            thinking: self.thinking[self.round.1..].trim().into(),
            calls: std::mem::take(&mut self.calls),
            sealed: std::mem::take(&mut self.sealed),
        };
        self.round = (self.body.len(), self.thinking.len());
        round
    }
}

/// Keeps a new round apart from the one before.
fn add_words(all: &mut String, round: &mut usize, new: &str) {
    if *round > 0 && all.len() == *round {
        if new.trim().is_empty() {
            return;
        }
        all.push_str("\n\n");
        *round = all.len();
        all.push_str(new.trim_start());
    } else {
        all.push_str(new);
    }
}

pub fn held(draft: &Mutex<Draft>) -> MutexGuard<'_, Draft> {
    draft.lock().unwrap_or_else(|e| e.into_inner())
}

/// The screen counts the way JavaScript does.
pub fn js_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// Where such a count is in a text.
pub fn from_js(s: &str, at: i64) -> usize {
    let mut units = 0;
    s.char_indices()
        .find(|(_, c)| {
            let here = units;
            units += c.len_utf16() as i64;
            here >= at
        })
        .map_or(s.len(), |(n, _)| n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_are_kept_apart() {
        let mut d = Draft::default();
        d.add(Piece::Text("I look. ".into()));
        d.add(Piece::Call(ToolCall::default()));
        let r = d.end_round();
        assert_eq!((r.text.as_str(), r.calls.len()), ("I look.", 1));
        d.add(Piece::Text("\n".into()));
        d.add(Piece::Text(" Found".into()));
        d.add(Piece::Text(" it.".into()));
        assert_eq!(d.body, "I look. \n\nFound it.");
        assert_eq!(d.end_round().text, "Found it.");
        assert!(d.end_round().text.is_empty());
    }

    #[test]
    fn places_are_counted_the_same_way_both_ways() {
        let s = "é😀 word";
        for (n, _) in s.char_indices() {
            assert_eq!(from_js(s, js_len(&s[..n]) as i64), n);
        }
        assert_eq!(from_js(s, 99), s.len());
    }
}

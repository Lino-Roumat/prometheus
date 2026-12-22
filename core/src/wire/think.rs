//! Some models write their thinking inside the answer, between <think> and </think>.
//! This separates the two, even when a tag arrives cut in half.

use super::Piece;

const OPEN: &str = "<think>";
const CLOSE: &str = "</think>";

#[derive(Default)]
pub struct Splitter {
    held: String,
    thinking: bool,
    /// Real answer text has begun, so a later "<think>" is just words.
    started: bool,
}

impl Splitter {
    pub fn push(&mut self, text: &str, on: &mut dyn FnMut(Piece)) {
        self.held.push_str(text);
        loop {
            let tag = if self.thinking { CLOSE } else { OPEN };
            if self.started {
                return self.release(self.held.len(), on);
            }
            if let Some(at) = self.held.find(tag) {
                if self.thinking || self.held[..at].trim().is_empty() {
                    if self.thinking {
                        self.release(at, on);
                    } else {
                        self.held.drain(..at);
                    }
                    self.held.drain(..tag.len());
                    self.started = self.thinking;
                    self.thinking = !self.thinking;
                    if self.started {
                        // the blank lines after the thinking belong to neither part
                        self.held = self.held.trim_start().to_string();
                    }
                    continue;
                }
            }
            // keep back only what could be the start of a tag
            let keep = (1..tag.len()).rev().find(|&n| self.held.ends_with(&tag[..n])).unwrap_or(0);
            let ready = self.held.len() - keep;
            if !self.thinking {
                if self.held.trim_start().is_empty() || (keep > 0 && self.held[..ready].trim().is_empty()) {
                    return;
                }
                self.started = true;
                continue;
            }
            return self.release(ready, on);
        }
    }

    pub fn end(&mut self, on: &mut dyn FnMut(Piece)) {
        self.release(self.held.len(), on);
    }

    fn release(&mut self, upto: usize, on: &mut dyn FnMut(Piece)) {
        let text: String = self.held.drain(..upto).collect();
        if !text.is_empty() {
            on(if self.thinking { Piece::Thinking(text) } else { Piece::Text(text) });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(parts: &[&str]) -> (String, String) {
        let (mut think, mut text) = (String::new(), String::new());
        let mut on = |p: Piece| match p {
            Piece::Thinking(t) => think.push_str(&t),
            Piece::Text(t) => text.push_str(&t),
            _ => unreachable!(),
        };
        let mut s = Splitter::default();
        for p in parts {
            s.push(p, &mut on);
        }
        s.end(&mut on);
        (think, text)
    }

    #[test]
    fn separates_thinking_from_the_answer() {
        assert_eq!(run(&["<think>hmm</think>\n\nHi"]), ("hmm".into(), "Hi".into()));
        assert_eq!(run(&["\n<th", "ink>a", " b</thi", "nk>", "Hi", " you"]), ("a b".into(), "Hi you".into()));
    }

    #[test]
    fn leaves_ordinary_answers_alone() {
        assert_eq!(run(&["Use the ", "<think> tag"]), ("".into(), "Use the <think> tag".into()));
        assert_eq!(run(&["<", "b>é</b>"]), ("".into(), "<b>é</b>".into()));
        assert_eq!(run(&["  code"]), ("".into(), "  code".into()));
    }

    #[test]
    fn keeps_thinking_that_never_ended() {
        assert_eq!(run(&["<think>still going </th"]), ("still going </th".into(), "".into()));
    }
}

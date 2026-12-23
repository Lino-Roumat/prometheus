//! What an answer took: how much was read and written, and how fast.

use super::draft::Round;
use super::fit::tokens;
use crate::store::Usage;
use crate::wire::Ended;

/// Adds up the rounds of one answer.
#[derive(Default)]
pub struct Count {
    all: Usage,
    /// What was written while the time was known, and that time. The speed comes from these two.
    timed: u64,
    ms: u64,
}

fn length(words: &str) -> u64 {
    if words.is_empty() { 0 } else { (tokens(words) - 4).max(1) }
}

impl Count {
    /// `guess` says how much was read when the model app does not.
    pub fn add(&mut self, end: &Ended, wrote: &Round, limit: Option<u64>, guess: impl FnOnce() -> u64) -> Usage {
        let read = end.read.unwrap_or_else(guess);
        let written = end.written.unwrap_or_else(|| length(&wrote.text) + length(&wrote.thinking) + wrote.calls.iter().map(|c| length(&c.name) + length(&c.inputs)).sum::<u64>());
        if let Some(ms) = end.writing_ms {
            self.timed += written.saturating_sub(end.unseen);
            self.ms += ms;
        }
        let all = &mut self.all;
        all.input += read;
        all.output += written;
        all.context = read + written;
        all.limit = limit;
        all.input_guessed |= end.read.is_none();
        all.output_guessed |= end.written.is_none();
        all.speed = (self.timed > 0 && self.ms > 0).then(|| self.timed as f64 * 1000.0 / self.ms as f64);
        all.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_are_added_up_and_only_writing_counts_for_the_speed() {
        let wrote = |text: &str| Round { text: text.into(), thinking: String::new(), calls: vec![], sealed: vec![] };
        let mut c = Count::default();
        c.add(&Ended { read: Some(1000), written: Some(100), writing_ms: Some(2000), ..Ended::default() }, &wrote("x"), Some(8192), || 0);
        // thinking that was only counted, never seen, is no part of the time either
        let all = c.add(&Ended { read: Some(1200), written: Some(400), unseen: 300, writing_ms: Some(3000), ..Ended::default() }, &wrote("x"), Some(8192), || 0);
        assert_eq!(all, Usage { input: 2200, output: 500, context: 1600, limit: Some(8192), speed: Some(40.0), input_guessed: false, output_guessed: false });
        // a round whose time is not known leaves the speed as it was
        let all = c.add(&Ended::default(), &wrote("Seven letters"), None, || 50);
        assert_eq!((all.input, all.output, all.speed, all.input_guessed, all.output_guessed), (2250, 503, Some(40.0), true, true));
    }
}

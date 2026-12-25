//! Opening what was made. Whether a page or a game works can't be seen from reading it, so a screen opens each one
//! where nobody sees it, presses its buttons and keys, and says what went wrong. See src/panel/tryOut.ts.

use super::{ran, words, Max};
use crate::events::Event;
use crate::problem::Result;
use serde_json::json;
use std::collections::BTreeSet;
use std::time::Duration;

/// It takes some seconds, or longer while the window is not in view.
const PATIENCE: Duration = Duration::from_secs(120);
const PAGES: [&str; 6] = ["html", "svg", "jsx", "tsx", "mermaid", "xml"];

/// It holds something that can be opened, or a change to that.
fn holds(answer: &str) -> bool {
    answer.contains("<<<<<<< SEARCH") || answer.lines().filter_map(|l| l.trim_start().strip_prefix("```")).any(|l| PAGES.iter().any(|p| l.to_lowercase().starts_with(p)))
}

impl Max<'_> {
    /// Opens those of these answers that were not opened before, and runs the programs in them.
    pub(super) async fn open(&mut self, answers: &[String]) -> Result<()> {
        for a in answers {
            if !self.ran.contains_key(a) {
                let one = a.clone();
                let said = tokio::task::spawn_blocking(move || ran::ran(&one)).await.unwrap_or(None);
                self.ran.insert(a.clone(), said);
            }
        }
        let new: BTreeSet<&String> = answers.iter().filter(|a| holds(a) && !self.opened.contains_key(*a)).collect();
        if new.is_empty() || self.no_screen {
            return Ok(());
        }
        let mut step = self.begin(json!({ "what": "open", "of": new.len() }))?;
        let (all, mut broken) = (&self.job.all, 0);
        for a in new {
            let event = |ask| Event::TryOut { ask, chat_id: self.job.chat.clone(), message_id: self.job.answer.clone(), body: a.clone() };
            let Some(trouble) = all.opened.ask(&all.tell, PATIENCE, event).await else {
                self.no_screen = true;
                break;
            };
            broken += trouble.as_ref().is_some_and(|t| !t.is_empty()) as usize;
            self.opened.insert(a.clone(), trouble);
        }
        step.0.shown["broken"] = json!(broken);
        self.end(step, (!self.no_screen).then_some(""))
    }

    /// What went wrong when it was opened. None when all was well, or nothing is known.
    pub(super) fn trouble(&self, answer: &str) -> Option<&[String]> {
        self.opened.get(answer)?.as_deref().filter(|t| !t.is_empty())
    }

    /// It was opened, and all was well.
    pub(super) fn works(&self, answer: &str) -> bool {
        matches!(self.opened.get(answer), Some(Some(t)) if t.is_empty())
    }

    /// What is known about it, for whoever judges it.
    pub(super) fn known(&self, answer: &str) -> Option<String> {
        let opened = self.opened.get(answer).and_then(|o| o.as_deref()).map(words::opened);
        let ran = self.ran.get(answer).cloned().flatten();
        Some(opened.into_iter().chain(ran).collect::<Vec<_>>().join("\n")).filter(|k| !k.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_can_be_opened_is_opened() {
        assert!(holds("Here:\n```html game.html\n<p>"));
        assert!(holds("```JSX\nexport"));
        assert!(!holds("Use ```html in your text.\n```python\nprint(1)\n```"));
    }
}

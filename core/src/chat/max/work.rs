//! Max for work in a project's folder. Files can't be written eight times over and compared, so the model goes over
//! its work again and again, each time looking for something else, and repairs what it finds. It ends when nothing
//! had to be changed twice in a row.

use super::{words, Max, PATIENCE};
use crate::chat::draft::held;
use crate::chat::fit::{fit, Hold};
use crate::chat::rounds::{aside, Said};
use crate::problem::Result;
use crate::tools::{Deed, Tools};
use crate::wire::Turn;
use serde_json::json;

/// How often it goes over its work at most.
const LOOKS: usize = 6;
/// It is good when nothing had to be changed this often in a row.
const CLEAN: usize = 2;

impl Max<'_> {
    pub(super) async fn look_over(&mut self, first: Said, mut tools: Tools) -> Result<String> {
        // nothing is sent out or shared out twice, and nobody sits there to answer questions
        tools.retain(|t| t.deed() != Deed::Acted && t.spec().name != crate::cards::ASK);
        let text = first.whole();
        let mut turns = first.turns;
        turns.push(Turn::new("assistant", first.text.as_str()));
        let (mut clean, mut changed) = (0, false);
        for n in 0..LOOKS {
            let before = self.job.all.store.message(&self.job.answer)?.steps.len();
            turns.push(aside(format!("{}{}", words::REVIEWS[n % words::REVIEWS.len()], words::REVIEWED)));
            let step = self.begin(json!({ "what": "review", "n": n + 1, "of": LOOKS }))?;
            let said = self.go_on(&turns, &tools, PATIENCE).await;
            self.end(step, said.as_ref().ok().map(|s| s.text.as_str()))?;
            let said = said?;
            turns = said.turns;
            turns.push(Turn::new("assistant", if said.text.is_empty() { "Done." } else { &said.text }));
            if self.did(&tools, before)? == Some(Deed::Made) {
                (clean, changed) = (0, true);
            } else {
                clean += 1;
            }
            if clean == CLEAN {
                break;
            }
        }
        if !changed {
            return Ok(text);
        }
        // its first message tells about work that is different by now
        turns.push(aside(words::TELL));
        let told = self.go_on(&turns, &tools, 0).await?.text;
        Ok(if told.is_empty() { text } else { told })
    }

    /// The same conversation goes on. With no patience it only gets to speak.
    pub(super) async fn go_on(&mut self, turns: &[Turn], tools: &Tools, patience: usize) -> Result<Said> {
        let read = |hold: &Hold, _: &Tools| {
            let mut all = turns.to_vec();
            fit(&mut all, hold.memory())?;
            Ok(all)
        };
        let said = self.job.rounds(self.draft, &mut self.bench, tools.clone(), patience, &read).await;
        held(self.draft).end_round();
        said
    }
}

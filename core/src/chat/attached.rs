//! The files added to the questions of a chat. While everything fits, each goes with its own question. When it no
//! longer does, they come with the last question instead, so they are not forgotten together with old messages,
//! and of those that are too long only the parts closest to that question.

use super::fit::{cost, room, tokens};
use super::parts::{choose, named, whole};
use crate::problem::Result;
use crate::store::{Message, Store, StoredFile};
use crate::wire::Turn;
use std::collections::HashMap;

pub struct Attached {
    /// Every file by its id, pictures too.
    pub files: HashMap<String, StoredFile>,
    /// Those with words, oldest first.
    order: Vec<String>,
    /// The last question has files of words itself.
    own: bool,
}

impl Attached {
    pub fn read(store: &Store, history: &[Message]) -> Result<Attached> {
        let mut out = Attached { files: HashMap::new(), order: vec![], own: false };
        // what an answer opened stands in its steps
        for m in history.iter().filter(|m| m.role == "user") {
            out.own = false;
            for f in &m.files {
                let file = store.file(&f.id)?;
                if file.data.is_none() {
                    out.own = true;
                    out.order.push(f.id.clone());
                }
                out.files.insert(f.id.clone(), file);
            }
        }
        Ok(out)
    }

    /// Whether they can stay with their questions. `taken` is what the files of the project need.
    pub fn stay(&self, turns: &[Turn], memory: u64, taken: u64) -> bool {
        self.order.is_empty() || turns.iter().map(cost).sum::<u64>() + taken <= room(memory)
    }

    /// Puts them with the last question. Returns how many are not complete.
    pub fn with_last(mut self, turns: &mut [Turn], memory: u64, taken: u64, asked: &str) -> i64 {
        let Some((last, before)) = turns.split_last_mut() else { return 0 };
        let all = room(memory).saturating_sub(taken);
        let talk: u64 = before[1..].iter().map(cost).sum();
        // the conversation keeps up to a quarter
        let mut left = all.saturating_sub(cost(&before[0]) + cost(last) + talk.min(all / 4));
        if !self.own {
            // the question may be about something else by now
            left = left.min(all / 2);
        }
        let mut files: Vec<StoredFile> = self.order.iter().filter_map(|id| self.files.remove(id)).collect();
        let mut text = whole(&files);
        let mut partial = 0;
        if tokens(&text) > left {
            // the newest that are short enough stay complete, as long as the others keep half
            let mut short = 0;
            let mut long = vec![];
            for n in (0..files.len()).rev() {
                let cost = tokens(&whole(&files[n..=n]));
                if short + cost <= left / 2 {
                    short += cost;
                } else {
                    long.insert(0, files.remove(n));
                }
            }
            let (names, inside) = named(&long);
            let about = format!("[Too long to read at once: {names}. Only the parts closest to this question are here. Say so when the answer may be in a part you were not given.{inside}]\n\n");
            let (chosen, cut) = choose(&long, asked, left.saturating_sub(short + tokens(&about)));
            text = format!("{about}{chosen}{}", whole(&files));
            partial = cut;
        }
        last.text.insert_str(0, &text);
        partial
    }
}

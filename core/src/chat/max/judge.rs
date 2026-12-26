//! Choosing between answers, looking for mistakes in the best one, and repairing it. A model is better at seeing
//! which of two answers is right than at being right, but it also sees mistakes where there are none. So no change
//! is taken before it won against the answer it changes, more than once and in another order each time.

use super::{words, Max, PASSES};
use crate::chat::draft::held;
use crate::chat::fit::{cut, tokens};
use crate::problem::Result;
use serde_json::json;

/// How many look at the last ones left, each in another order.
const JUDGES: usize = 3;
/// It is good when it was looked through this often in a row and nothing was found: once with each pair of eyes.
const CLEAN: usize = words::EYES.len();
/// Repairing costs the change and those who judge it.
const REPAIR: usize = 4;

impl Max<'_> {
    pub(super) async fn improve(&mut self, mut all: Vec<String>) -> Result<String> {
        self.open(&all).await?;
        // a page that works is better than one that doesn't, however good that one reads
        if all.iter().any(|a| self.works(a)) {
            all.retain(|a| self.trouble(a).is_none());
        }
        let (mut best, notes) = self.choose(all).await?;
        self.keep(&best);
        if !notes.is_empty() {
            self.repair(&mut best, &notes).await?;
        }
        let (mut clean, mut looks) = (0, 0);
        while clean < CLEAN && self.passes + 1 < PASSES {
            let said = if let Some(broken) = self.trouble(&best).map(words::opened).filter(|_| looks == 0) {
                Some(broken)
            } else {
                let eyes = words::EYES[looks % words::EYES.len()];
                let known = self.known(&best);
                let said = self.pass(json!({ "what": "check", "n": looks + 1 }), &words::check(&best, eyes, known.as_deref())).await?;
                said.as_deref().and_then(words::wrong_in).map(String::from)
            };
            looks += 1;
            let repaired = match &said {
                Some(w) if self.passes + REPAIR <= PASSES => self.repair(&mut best, w).await?,
                _ => false,
            };
            clean = if repaired { 0 } else { clean + 1 };
        }
        Ok(best)
    }

    fn keep(&self, best: &str) {
        held(self.draft).best = best.into();
    }

    /// The best of them, and what was said about it.
    async fn choose(&mut self, mut all: Vec<String>) -> Result<(String, String)> {
        loop {
            if all.len() == 1 || all.iter().all(|a| words::same(a, &all[0])) {
                return Ok((all.swap_remove(0), String::new()));
            }
            let groups = self.groups(&all);
            if groups.len() == 1 {
                return self.vote(all).await;
            }
            // too long to see all of them at once, so the best of each few meet again
            let mut left = vec![];
            for group in groups {
                let some: Vec<String> = group.into_iter().map(|n| all[n].clone()).collect();
                let at = if some.len() == 1 { 0 } else { self.judge(&some, 0).await?.map_or(0, |(at, _)| at) };
                left.push(some[at].clone());
            }
            all = left;
        }
    }

    async fn vote(&mut self, all: Vec<String>) -> Result<(String, String)> {
        let mut votes: Vec<(usize, String)> = vec![];
        for turn in 0..JUDGES {
            votes.extend(self.judge(&all, turn).await?);
            // the others can't change it any more
            if votes.len() == 2 && votes[0].0 == votes[1].0 && all.len() == 2 {
                break;
            }
        }
        let best = elected(&all, &votes.iter().map(|(v, _)| *v).collect::<Vec<_>>());
        let notes = votes.iter().find(|(v, _)| *v == best).map(|(_, said)| said.clone()).unwrap_or_default();
        Ok((all[best].clone(), notes))
    }

    /// One look at all of them, beginning with another one each time. None when it didn't choose.
    async fn judge(&mut self, all: &[String], turn: usize) -> Result<Option<(usize, String)>> {
        let order = order(all.len(), turn);
        let shown: Vec<(&str, Option<String>)> = order.iter().map(|n| (all[*n].as_str(), self.known(&all[*n]))).collect();
        let said = self.pass(json!({ "what": "compare", "n": turn + 1, "of": all.len() }), &words::compare(&shown)).await?;
        let results: Vec<_> = shown.iter().map(|(a, _)| words::result(a)).collect();
        Ok(said.and_then(|s| words::chosen(&s, &results).map(|n| (order[n], words::judged(n, &s)))))
    }

    /// Writes it again with these notes. It only counts when it wins against the one before.
    async fn repair(&mut self, best: &mut String, notes: &str) -> Result<bool> {
        let notes = cut(notes, self.room() * 3 / 4);
        let Some(new) = self.pass(json!({ "what": "improve" }), &words::better(best, &notes)).await? else { return Ok(false) };
        if words::same(&new, best) {
            return Ok(false);
        }
        self.open(std::slice::from_ref(&new)).await?;
        if self.works(best) && self.trouble(&new).is_some() {
            return Ok(false);
        }
        if self.trouble(best).is_some() && self.works(&new) && new.len() > best.len() / 2 {
            *best = new;
            self.keep(best);
            return Ok(true);
        }
        let two = [best.clone(), new];
        let mut won = 0;
        for turn in 0..2 {
            // both have to be for it
            match self.judge(&two, turn).await? {
                Some((1, _)) => won += 1,
                _ => break,
            }
        }
        if won == 2 {
            *best = two[1].clone();
            self.keep(best);
        }
        Ok(won == 2)
    }

    /// Letters there is room for beside a question, in half of the memory and at a careful three for each token.
    fn room(&self) -> usize {
        self.bench.hold.memory().map_or(200_000, |m| m as usize)
    }

    /// As many in each group as fit beside the question, and two at least.
    fn groups(&self, all: &[String]) -> Vec<Vec<usize>> {
        let room = self.bench.hold.memory().map_or(60_000, |m| m / 3);
        let mut out: Vec<Vec<usize>> = vec![vec![]];
        let mut cost = 0;
        for (n, a) in all.iter().enumerate() {
            let last = out.last_mut().unwrap();
            if last.len() >= 2 && cost + tokens(a) > room {
                out.push(vec![n]);
                cost = tokens(a);
            } else {
                last.push(n);
                cost += tokens(a);
            }
        }
        out
    }
}

/// The answer with the most votes. Whoever took another one with the same result agrees. When that is even, the
/// result that more of the answers have goes first.
fn elected(all: &[String], votes: &[usize]) -> usize {
    let results: Vec<_> = all.iter().map(|a| words::result(a)).collect();
    let count = |at: usize| votes.iter().filter(|v| **v == at).count();
    let worth = |at: usize| {
        let agree: Vec<usize> = (0..all.len()).filter(|n| *n == at || results[at].is_some() && results[*n] == results[at]).collect();
        (agree.iter().map(|n| count(*n)).sum::<usize>(), agree.len(), count(at))
    };
    (0..all.len()).rev().max_by_key(|at| worth(*at)).unwrap_or(0)
}

/// Models like the first one they read, so each time another one is the first, and the direction changes.
fn order(count: usize, turn: usize) -> Vec<usize> {
    let all = (0..count).map(|n| (n + turn / 2 * count.div_ceil(2)) % count);
    if turn % 2 == 1 { all.rev().collect() } else { all.collect() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn votes_for_the_same_result_count_together() {
        let all: Vec<String> = ["Answer: 14", "Answer: 16", "It is 16.\nAnswer: 16", "Answer: 7", "I counted.\nAnswer: 16"].map(String::from).into();
        let quantities = ["Answer: 10 minutes", "Answer: 5 hours", "Answer: 5 minutes"].map(String::from);
        assert_eq!(elected(&quantities, &[0, 1, 2]), 0);
        // three different ones, and two of them say 16
        assert_eq!(elected(&all, &[0, 2, 4]), 2);
        assert_eq!(elected(&all, &[2, 4, 4]), 4);
        assert_eq!(elected(&all, &[0, 0, 4]), 0);
        // nobody agrees with another, or nobody chose
        assert_eq!(elected(&all, &[0, 3, 4]), 4);
        assert_eq!(elected(&all, &[]), 1);
        let texts: Vec<String> = ["One poem", "Another poem", "A third poem"].map(String::from).into();
        assert_eq!(elected(&texts, &[2, 1, 2]), 2);
        assert_eq!(elected(&texts, &[2, 1]), 1);
        assert_eq!(elected(&texts, &[]), 0);
    }

    #[test]
    fn every_order_holds_all_and_begins_with_another() {
        for count in 2..=8 {
            let all: Vec<Vec<usize>> = (0..3).map(|t| order(count, t)).collect();
            for o in &all {
                let mut sorted = o.clone();
                sorted.sort();
                assert_eq!(sorted, (0..count).collect::<Vec<_>>());
            }
            assert_ne!(all[0][0], all[1][0], "{count}");
            assert_ne!(all[0][0], all[2][0], "{count}");
        }
    }
}

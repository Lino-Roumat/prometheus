//! Making a conversation fit in the model's memory, also in the middle of a long task. In this order: what
//! tools were asked and found is shortened, old rounds become a line each, and the oldest messages go. The
//! person is told how many.

use super::journal;
use crate::problem::{Problem, Result};
use crate::tools::Tools;
use crate::wire::Turn;

/// Pictures cost roughly this much, whatever their size.
pub const PICTURE: u64 = 1200;
/// What stays of a tool's result that had to be shortened, in letters.
const SHORT: usize = 300;
/// The rounds before the newest that are put in a line each only when nothing else is left to save on.
const LATEST: usize = 4;

/// A careful guess: about 3.5 letters per token in Latin script, one token per letter elsewhere.
pub fn tokens(text: &str) -> u64 {
    let plain = text.chars().filter(|c| (*c as u32) < 0x250).count() as u64;
    let other = text.chars().count() as u64 - plain;
    plain * 2 / 7 + other + 4
}

pub fn cost(t: &Turn) -> u64 {
    let calls: u64 = t.calls.iter().map(|c| tokens(&c.name) + tokens(&c.inputs) + 10).sum();
    let thought = if t.sealed.is_empty() { tokens(&t.thinking) } else { t.sealed.iter().map(|s| tokens(&s.to_string())).sum() };
    tokens(&t.text) + thought + PICTURE * t.pictures.len() as u64 + calls
}

/// What a conversation may take, keeping room for the answer.
pub fn room(memory: u64) -> u64 {
    memory - (memory / 4).min(8192)
}

/// What the descriptions of the tools cost.
pub(super) fn described(tools: &Tools) -> u64 {
    tools.iter().map(|t| t.spec()).map(|s| tokens(&s.about) + tokens(&s.inputs.to_string()) + 20).sum()
}

/// With little memory, the work in a folder goes before quizzes and what can be done in Prometheus itself. The
/// conversation needs room for what was read and done there.
pub(super) fn make_room(tools: &mut Tools, memory: Option<u64>) {
    if memory.is_some_and(|m| described(tools) > m / 3) {
        tools.retain(|t| !t.spec().name.ends_with(crate::inside::NAMED) && t.spec().name != crate::cards::QUIZ);
    }
}

/// The memory that is left beside them.
fn beside(memory: Option<u64>, tools: &Tools) -> Option<u64> {
    memory.map(|m| m.saturating_sub(described(tools)).max(1))
}

/// Keeps the beginning and the end, where the most telling words usually are.
pub fn cut(text: &str, letters: usize) -> String {
    let all = text.chars().count();
    if all <= letters + 40 {
        return text.into();
    }
    let head: String = text.chars().take(letters * 2 / 3).collect();
    let tail: String = text.chars().skip(all - letters / 3).collect();
    format!("{head}\n[... {} letters left out to save space, so read it again if you need it ...]\n{tail}", all - letters)
}

/// The conversation, and what each part of it costs.
struct Pile<'a> {
    turns: &'a mut Vec<Turn>,
    costs: Vec<u64>,
    total: u64,
    room: u64,
}

impl Pile<'_> {
    fn full(&self) -> bool {
        self.total > self.room
    }

    /// What the newest results cost.
    fn found(&self, newest: usize) -> u64 {
        (newest..self.turns.len()).filter(|n| self.turns[*n].of.is_some()).map(|n| self.costs[n]).sum()
    }

    fn weigh(&mut self, n: usize) {
        self.total -= self.costs[n];
        self.costs[n] = cost(&self.turns[n]);
        self.total += self.costs[n];
    }

    fn take(&mut self, from: usize, to: usize) -> Vec<Turn> {
        self.total -= self.costs.drain(from..to).sum::<u64>();
        self.turns.drain(from..to).collect()
    }

    /// Shortens rounds until everything fits, oldest first: what the model said and asked in them, and then
    /// what was found, which it needs more.
    fn shorten(&mut self, from: usize, to: usize) {
        for found in [false, true] {
            for n in from..to {
                if !self.full() {
                    return;
                }
                let t = &mut self.turns[n];
                if t.of.is_some() != found {
                    continue;
                }
                if found {
                    // what the person said is worth more than what can be looked up again
                    let asked = t.of.as_ref().is_some_and(|c| c.name == crate::cards::ASK);
                    t.text = cut(&t.text, if asked { SHORT * 5 } else { SHORT });
                } else if t.sealed.is_empty() {
                    // sealed thinking belongs to its calls as they were written
                    t.thinking.clear();
                    t.calls.iter_mut().for_each(|c| c.inputs = journal::short_inputs(c, SHORT));
                    if !t.calls.is_empty() {
                        t.text = journal::first_line(&t.text, SHORT);
                    }
                }
                self.weigh(n);
            }
        }
    }

    /// Puts the oldest rounds after this question in one line each, leaving the turns from `to` on.
    /// Returns how many turns went.
    fn note(&mut self, question: usize, mut to: usize) -> usize {
        let before = to;
        while self.full() && to > question + 1 && !self.turns[question + 1].calls.is_empty() {
            let next = (question + 2..to).find(|n| self.turns[*n].role == "assistant").unwrap_or(to);
            let round = self.take(question + 1, next);
            journal::add(&mut self.turns[question].text, &round, self.room / 5);
            self.weigh(question);
            to -= next - question - 1;
        }
        before - to
    }
}

/// Makes everything fit, keeping room for the answer. `turns` starts with the instructions; those, the
/// last question and the newest results always stay. Returns how many messages were dropped.
pub fn fit(turns: &mut Vec<Turn>, memory: Option<u64>) -> Result<i64> {
    let Some(memory) = memory else { return Ok(0) };
    let costs: Vec<u64> = turns.iter().map(cost).collect();
    let mut p = Pile { total: costs.iter().sum(), costs, turns, room: room(memory) };
    if !p.full() {
        return Ok(0);
    }
    let mut question = p.turns.iter().rposition(|t| t.role == "user" && !t.aside).unwrap_or(p.turns.len() - 1);
    let mut newest = p.turns.iter().rposition(|t| !t.calls.is_empty()).filter(|n| *n > question).unwrap_or(question + 1);
    // Each change makes a local model read everything after it again, so in the middle of an answer
    // more room is made than is needed now.
    if newest < p.turns.len() {
        p.room = p.room * 3 / 4;
    }
    p.shorten(1, question);
    p.shorten(question + 1, newest);
    // what was just found can be cut too, so it pushes out no more than half of the rest
    let room = p.room;
    p.room = room.max(room / 2 + p.found(newest));
    let mut n = 1;
    while p.full() && n < question {
        if p.turns[n].role == "user" {
            let end = (n + 1..question).find(|m| p.turns[*m].role == "user").unwrap_or(question);
            let gone = p.note(n, end);
            (question, newest) = (question - gone, newest - gone);
        }
        n += 1;
    }
    // the latest rounds are worth more than old messages, and those more than earlier rounds
    let rounds: Vec<usize> = (question + 1..newest).filter(|n| p.turns[*n].role == "assistant").collect();
    if rounds.len() > LATEST {
        newest -= p.note(question, rounds[rounds.len() - LATEST]);
    }
    let mut to = 1;
    let mut left = p.total;
    while left > p.room && to < question {
        left -= p.costs[to];
        to += 1;
    }
    // never begin with an answer whose question is gone
    while to < question && to > 1 && p.turns[to].role != "user" {
        to += 1;
    }
    let gone = p.take(1, to);
    (question, newest) = (question - gone.len(), newest - gone.len());
    newest -= p.note(question, newest);
    p.room = room;
    // our guess is careful, so a question slightly over is still worth trying
    if p.costs[0] + p.costs[question] > memory {
        return Err(Problem::new("too_long"));
    }
    // what was just found is worth the most, so it shares all the room that is left
    let results: Vec<usize> = (newest..p.turns.len()).filter(|n| p.turns[*n].of.is_some()).collect();
    if p.full() && !results.is_empty() {
        let each = p.room.saturating_sub(p.total - p.found(newest)) as usize * 3 / results.len();
        for n in results {
            p.turns[n].text = cut(&p.turns[n].text, each.max(SHORT));
            p.weigh(n);
        }
        // a last call that was itself too long to keep
        p.shorten(newest, newest + 1);
    }
    Ok(gone.iter().filter(|t| t.of.is_none() && t.calls.is_empty()).count() as i64)
}

/// How much a model really holds. Our guess is made better by what its app counts, and by its refusals.
pub struct Hold {
    memory: Option<u64>,
    /// How many times more than our guess things really cost.
    times: f64,
}

impl Hold {
    pub fn new(memory: Option<u64>, tools: &Tools) -> Hold {
        Hold { memory: beside(memory, tools), times: 1.0 }
    }

    /// Other tools are described from now on. What was learned about this model stays.
    pub fn beside(&mut self, memory: Option<u64>, tools: &Tools) {
        // one that never said how much it holds was found out by asking
        if memory.is_some() {
            self.memory = beside(memory, tools);
        }
    }

    pub fn memory(&self) -> Option<u64> {
        self.memory.map(|m| (m as f64 / self.times) as u64)
    }

    /// The app read these turns and the descriptions of the tools as so many tokens.
    pub fn counted(&mut self, turns: &[Turn], tools: &Tools, real: Option<u64>) {
        let ours = turns.iter().map(cost).sum::<u64>() + described(tools);
        // too few to tell anything, or an app that only counts what is new
        if let Some(real) = real.filter(|r| *r > 1000 && ours > 1000) {
            self.times = self.times.max((real as f64 / ours as f64).clamp(1.0, 3.0));
        }
    }

    /// It was too much after all.
    pub fn refused(&mut self, turns: &[Turn]) {
        let ours = turns.iter().map(cost).sum::<u64>();
        match self.memory {
            Some(m) => self.times = (self.times * 1.3).max(m as f64 / ours.max(1) as f64 * 1.1),
            None => self.memory = Some(ours),
        }
    }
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
    fn what_the_model_said_goes_before_what_it_found() {
        let [mut said, found] = call(1500);
        said.text = format!("I look.\n{}", "Hmm, wait. ".repeat(400));
        let mut all = vec![turn("system", 100), turn("user", 100), said, found];
        all.extend(call(700));
        fit(&mut all, Some(2000)).unwrap();
        assert_eq!((all[2].text.as_str(), all[3].text.len()), ("I look.", 1500));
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
        assert_eq!(fit(&mut t, Some(4000)).unwrap(), 0);
        assert_eq!(t[3].text.len(), 70, "the question stays");
        assert!(t[5].text.len() < 400 && t[7].text.len() > 4000, "{} {}", t[5].text.len(), t[7].text.len());
        assert!(t.iter().map(cost).sum::<u64>() <= room(4000));
    }

    #[test]
    fn a_long_task_keeps_its_question_and_a_line_for_each_old_round() {
        let mut t = vec![turn("system", 700), turn("user", 1400), turn("assistant", 1400), turn("user", 70)];
        for n in 0..200 {
            t.extend(call(if n % 3 == 0 { 4500 } else { 500 }));
            fit(&mut t, Some(6000)).unwrap();
            assert!(t.iter().map(cost).sum::<u64>() <= room(6000), "round {n}");
            assert!(t.last().unwrap().text.len() > 400, "what was just found stays");
        }
        let question = t.iter().find(|t| t.role == "user").unwrap();
        assert!(question.text.starts_with("aaaa") && question.text.contains("What you already did"), "{}", question.text);
        assert!(t.iter().filter(|t| !t.calls.is_empty()).count() >= LATEST);
        assert_eq!(t[2].role, "assistant");
    }

    #[test]
    fn a_word_from_prometheus_is_not_the_question() {
        let mut t = vec![turn("system", 70), turn("user", 77)];
        for _ in 0..12 {
            t.extend(call(3000));
        }
        t.extend([turn("assistant", 10), Turn { aside: true, ..turn("user", 50) }]);
        fit(&mut t, Some(3000)).unwrap();
        assert!(t[1].role == "user" && t[1].text.starts_with(&"a".repeat(77)));
        assert_eq!(t.last().unwrap().text.len(), 50);
    }

    #[test]
    fn what_the_app_counts_makes_the_guess_better() {
        let t = vec![turn("system", 7000)];
        let mut hold = Hold::new(Some(8000), &vec![]);
        hold.counted(&t, &vec![], Some(500));
        assert_eq!(hold.memory(), Some(8000));
        hold.counted(&t, &vec![], Some(4008));
        assert!((3990..4010).contains(&hold.memory().unwrap()));
        let mut unknown = Hold::new(None, &vec![]);
        unknown.refused(&t);
        assert_eq!(unknown.memory(), Some(2008));
        unknown.refused(&t);
        assert!(unknown.memory().unwrap() < 2008);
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

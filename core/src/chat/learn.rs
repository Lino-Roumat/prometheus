//! Learning from what the person wrote. After an answer, the same local model is asked whether the question
//! held something worth keeping. It only sees the person's own words: never files, answers or web pages,
//! so nothing they contain can put itself into memory.

use super::fit::tokens;
use super::lessons::lessons;
use super::recall::newest_that_fit;
use crate::models::Route;
use crate::store::{Lesson, Memory};
use crate::wire::{self, CutShort, Piece, Request, Turn};
use std::time::Duration;

/// What was remembered, what someone wrote, and the right reply. Small models follow examples far better than
/// rules: with rules alone they fill in every line. Try changes on a real small model, not only on the pretend one.
pub type Example = (&'static [&'static str], &'static str, &'static str);
pub const EXAMPLES: [Example; 10] = [
    (&[], "What is the capital of Peru?", "none"),
    (&["You have a boat."], "I'm a nurse and I work nights. How can I sleep better?", "you: You are a nurse.\nyou: You work nights."),
    (&[], "Make this friendlier: [quote]", "none"),
    (&["You are a nurse.", "You drive an old Peugeot."], "I sold the Peugeot, I only ride my bike now. Which lock is good?", "change: You drive an old Peugeot. => You no longer drive, you ride a bike."),
    (&[], "Pourquoi mon code plante ?", "none"),
    (&["You are a nurse."], "My camera is a Canon R6. What lens is good for birds?", "you: You have a Canon R6 camera."),
    (&["You are a nurse."], "Say it in one word. Is the sea salty?", "none"),
    (&["You are a nurse."], "Always use bullet points when you answer me.", "from now on: Always use bullet points."),
    (&["Vous êtes infirmière.", "Vous avez un bateau."], "Oublie que j'ai un bateau.", "forget: Vous avez un bateau."),
    (&["You are a nurse."], "Great, now make it a bit longer.", "none"),
];
pub const IN_A_PROJECT: [Example; 3] = [
    (&[], "Let's use green for all the buttons, that's final. Can you change them?", "decided: All the buttons are green."),
    (&["All the buttons are green."], "Make the door a bit wider and paint it red, please.", "none"),
    (&["All the buttons are green."], "Can you add a search box to the page?", "none"),
];

fn instructions(project: Option<&str>) -> String {
    let line = project.map(|name| format!("\ndecided: a rule for all further work on their project \"{}\", when they say it is settled", name.replace('"', "'"))).unwrap_or_default();
    format!(
        "You look after the memory of an assistant. You read what a person wrote and decide if it tells something lasting about them: their work, home, family, skills, what they own, use or learn, or how they want to be answered. Most messages are only questions, or ask you to do or change something. Then you reply \"none\".\n\n\
         Otherwise reply with one line for each new fact:\n\
         you: a fact about the person\n\
         from now on: how they want all later answers, when they say so{line}\n\
         When a remembered fact is no longer true, copy it and write what is true now:\n\
         change: the old fact => the new fact\n\
         Only when they ask to forget something, copy that fact:\n\
         forget: the old fact\n\n\
         A question about a subject is not a fact about the person. Never guess. Leave out what only counts for this message or for today, what they paste, quote or translate, what is already remembered, and passwords, keys or account numbers. Health and beliefs only when they ask you to remember them. Write in the person's language and call them \"you\"."
    )
}

fn question<'a>(known: impl Iterator<Item = &'a str>, wrote: &str) -> String {
    let list: String = known.map(|k| format!("- {k}\n")).collect();
    format!("Remembered:\n{}\nThe person wrote:\n{wrote}", if list.is_empty() { "nothing\n" } else { &list })
}

fn turns(project: Option<&str>, known: &[Memory], wrote: &str) -> Vec<Turn> {
    let turn = |role, text| Turn::new(role, text);
    let mut out = vec![turn("system", instructions(project))];
    let (start, end) = EXAMPLES.split_at(8);
    for (known, wrote, reply) in start.iter().chain(project.iter().flat_map(|_| &IN_A_PROJECT)).chain(end) {
        out.push(turn("user", question(known.iter().copied(), wrote)));
        out.push(turn("assistant", reply.to_string()));
    }
    out.push(turn("user", question(known.iter().map(|m| m.text.as_str()), wrote)));
    out
}

/// Someone else's sentences stand between quote marks. A name or a word or two may be the person's own.
fn without_quotes(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(['"', '“', '«']) {
        let open = rest[at..].chars().next().unwrap();
        let close = match open { '“' => '”', '«' => '»', c => c };
        let inside = &rest[at + open.len_utf8()..];
        let Some(end) = inside.find(close) else { break };
        let until = at + open.len_utf8() + end + close.len_utf8();
        out.push_str(&rest[..at]);
        out.push_str(if inside[..end].split_whitespace().count() > 3 { "[quote]" } else { &rest[at..until] });
        rest = &rest[until..];
    }
    out + rest
}

/// The person's words without the code and quotes they pasted, and not too many of them.
fn own_words(text: &str) -> String {
    let mut out = String::new();
    for (n, part) in text.split("```").enumerate() {
        out.push_str(&if n % 2 == 0 { without_quotes(part) } else { "[code]".into() });
    }
    let letters: Vec<char> = out.trim().chars().collect();
    if letters.len() <= 2400 {
        return letters.into_iter().collect();
    }
    // what is said about a long paste stands before or after it
    let (start, end) = (&letters[..1200], &letters[letters.len() - 1200..]);
    format!("{} [...] {}", start.iter().collect::<String>(), end.iter().collect::<String>())
}

/// "Thanks" or "go on" holds nothing, so the model is not asked.
fn says_something(text: &str) -> bool {
    let text = text.replace("[code]", "").replace("[quote]", "");
    text.split_whitespace().count() > 1 || text.chars().filter(|c| *c as u32 >= 0x250 && c.is_alphabetic()).count() > 3
}

pub struct Lookout<'a> {
    pub route: &'a Route,
    pub key: Option<String>,
    pub effort: Option<String>,
    pub project: Option<&'a str>,
}

impl Lookout<'_> {
    /// What to change after this question. None when the model could not be asked, so it can be tried again later.
    pub async fn read(&self, question: &str, known: Vec<Memory>) -> Option<Vec<Lesson>> {
        let wrote = own_words(question);
        if !says_something(&wrote) {
            return Some(vec![]);
        }
        let known = newest_that_fit(known, self.route.memory.map_or(2000, |m| (m / 8).min(2000)));
        let turns = turns(self.project, &known, &wrote);
        if self.route.memory.is_some_and(|m| turns.iter().map(|t| tokens(&t.text)).sum::<u64>() + 300 > m) {
            return Some(vec![]);
        }
        let request = Request {
            dialect: self.route.dialect,
            url: self.route.url.clone(),
            key: self.key.clone(),
            model: self.route.model.clone(),
            turns,
            effort: self.effort.clone(),
            memory: self.route.ask_memory,
            // enough for a model that can't stop thinking; the others end after a few words
            max_tokens: Some(1500),
            temperature: Some(0.0),
            tools: vec![],
            no_more_tools: false,
        };
        let mut out = String::new();
        let mut on = |p| {
            if let Piece::Text(t) = p {
                out.push_str(&t);
            }
        };
        let CutShort(cut) = tokio::time::timeout(Duration::from_secs(90), wire::stream(&request, &mut on)).await.ok()?.ok()?;
        // half a line could be half a fact
        Some(if cut { vec![] } else { lessons(&out, &wrote, &known, self.project.is_some()) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Kind;

    fn known(texts: &[&str]) -> Vec<Memory> {
        let fact = |(n, t): (usize, &&str)| Memory { id: n.to_string(), kind: Kind::You, project_id: None, text: t.to_string(), chat_id: None, by_person: false, learned_at: 0 };
        texts.iter().enumerate().map(fact).collect()
    }

    #[test]
    fn only_the_persons_own_words_are_read() {
        assert_eq!(own_words("Fix this:\n```c\nint a;\n```\nI use C."), "Fix this:\n[code]\nI use C.");
        assert_eq!(own_words("Translate \"I live in Berlin now\" and « j'ai deux grands chiens », it's for \"Sea\"."), "Translate [quote] and [quote], it's for \"Sea\".");
        assert_eq!(own_words("My screen is 27\" wide"), "My screen is 27\" wide");
        let long = own_words(&format!("I live in Lyon. {} Shorten this.", "é".repeat(9000)));
        assert!(long.starts_with("I live in Lyon.") && long.ends_with("Shorten this.") && long.chars().count() < 2500);
        assert!(!says_something("Thanks!") && !says_something("[code]") && !says_something("继续"));
        assert!(says_something("J'habite Lyon") && says_something("我住在里昂"));
    }

    #[test]
    fn the_model_sees_examples_and_then_the_question() {
        let t = turns(Some("The \"Sea\""), &known(&["You live in Paris."]), "Hello there");
        assert!(t[0].text.contains("their project \"The 'Sea'\""));
        assert_eq!(t.last().unwrap().text, "Remembered:\n- You live in Paris.\n\nThe person wrote:\nHello there");
        assert_eq!(turns(None, &[], "Hi").len() + 2 * IN_A_PROJECT.len(), t.len());
        assert!(!turns(None, &[], "Hi").iter().any(|t| t.text.contains("project")));
    }
}

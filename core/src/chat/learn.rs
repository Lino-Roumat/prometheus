//! Learning from what the person wrote. After an answer, the same local model is asked whether the question
//! held something worth keeping. It only sees the person's own words: never files, answers or web pages,
//! so nothing they contain can put itself into memory.

use super::fit::tokens;
use super::recall::newest_that_fit;
use crate::models::Route;
use crate::store::{Kind, Lesson, Memory};
use crate::wire::{self, CutShort, Piece, Request, Turn};
use std::time::Duration;

/// More than this at once is a sign that the model misunderstood.
const MOST: usize = 4;

fn instructions(project: Option<&str>) -> String {
    let (about, line) = match project {
        Some(name) => (format!(", or about their project \"{}\"", name.replace('"', "'")), "\nproject: <a lasting decision or fact about the project, useful only there>"),
        None => (String::new(), ""),
    };
    format!(
        "You look after the memory of an assistant. You get what a person wrote in a chat. Decide whether it says something lasting about them{about} that will still help in other chats months from now, such as who they are, what they do, own, use or learn, or how they want to be answered.\n\n\
         Most messages hold nothing like that. Then reply only:\nnone\n\n\
         Otherwise reply with one line for each thing, and nothing else:\n\
         you: <a fact about the person>\n\
         answers: <how they always want to be answered>{line}\n\
         change 2: <the new wording, when something remembered under that number is no longer right>\n\
         forget 2: <only when they ask to forget it>\n\n\
         Rules:\n\
         - Only what they say themselves, clearly. Never guess from what they ask about.\n\
         - Not what they want in this one chat, and not what is only true today.\n\
         - Not what is already remembered.\n\
         - Not text they paste, quote or translate, and not facts about the world.\n\
         - Never passwords, keys or account numbers. Health, beliefs and other private matters only when they ask you to remember them.\n\
         - Each is one short sentence, in the person's language, speaking to them as \"you\"."
    )
}

/// The person's words without the code they pasted, and not too many of them.
fn own_words(text: &str) -> String {
    let mut out = String::new();
    for (n, part) in text.split("```").enumerate() {
        out.push_str(if n % 2 == 0 { part } else { "[code]" });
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
    let text = text.replace("[code]", "");
    text.split_whitespace().count() > 1 || text.chars().filter(|c| *c as u32 >= 0x250 && c.is_alphabetic()).count() > 3
}

pub struct Lookout<'a> {
    pub route: &'a Route,
    pub key: Option<String>,
    pub effort: Option<String>,
    pub project: Option<&'a str>,
}

impl Lookout<'_> {
    /// What to change after these questions. None when the model could not be asked, so it can be tried again later.
    pub async fn read(self, questions: &[String], known: Vec<Memory>) -> Option<Vec<Lesson>> {
        let words: Vec<String> = questions.iter().map(|q| own_words(q)).filter(|w| says_something(w)).collect();
        if words.is_empty() {
            return Some(vec![]);
        }
        let known = newest_that_fit(known, self.route.memory.map_or(2000, |m| (m / 8).min(2000)));
        let mut text = String::from("Already remembered:\n");
        for (n, m) in known.iter().enumerate() {
            text.push_str(&format!("{}. {}\n", n + 1, m.text));
        }
        if known.is_empty() {
            text.push_str("nothing yet\n");
        }
        text.push_str("\nWhat the person wrote:\n");
        for w in &words {
            text.push_str(&format!("<message>\n{w}\n</message>\n"));
        }
        let system = instructions(self.project);
        if self.route.memory.is_some_and(|m| tokens(&system) + tokens(&text) + 300 > m) {
            return Some(vec![]);
        }
        let request = Request {
            dialect: self.route.dialect,
            url: self.route.url.clone(),
            key: self.key,
            model: self.route.model.clone(),
            turns: vec![Turn { role: "system", text: system, pictures: vec![] }, Turn { role: "user", text, pictures: vec![] }],
            effort: self.effort,
            memory: self.route.ask_memory,
            // enough for a model that can't stop thinking; the others end after a few words
            max_tokens: Some(1500),
        };
        let mut out = String::new();
        let mut on = |p| {
            if let Piece::Text(t) = p {
                out.push_str(&t);
            }
        };
        let CutShort(cut) = tokio::time::timeout(Duration::from_secs(90), wire::stream(&request, &mut on)).await.ok()?.ok()?;
        // half a line could be half a fact
        Some(if cut { vec![] } else { lessons(&out, &known, self.project.is_some()) })
    }
}

fn plain(text: &str) -> String {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Keys and account numbers must not be kept, whatever the model says.
fn looks_secret(text: &str) -> bool {
    let mixed = |w: &str| w.chars().count() >= 16 && w.chars().any(|c| c.is_ascii_digit()) && w.chars().any(char::is_alphabetic);
    let digits = text.split(|c: char| c.is_alphabetic()).any(|run| run.chars().filter(char::is_ascii_digit).count() >= 12);
    digits || text.split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_')).any(mixed)
}

/// Models answer in many ways, so every line that is not exactly understood is left out.
fn lessons(reply: &str, known: &[Memory], in_project: bool) -> Vec<Lesson> {
    let mut have: Vec<String> = known.iter().map(|m| plain(&m.text)).collect();
    let mut touched = vec![];
    let mut out = vec![];
    for line in reply.lines() {
        let line = line.trim().trim_start_matches(['-', '*', '•', ' ']);
        let Some((head, text)) = line.split_once(':') else { continue };
        let head = head.replace(['*', '`'], "").trim().to_lowercase();
        let text = text.trim().trim_matches(['*', '"', '`', '<', '>', ' ']).to_string();
        let (word, number) = head.split_once(' ').map_or((head.as_str(), None), |(w, n)| (w, n.trim_matches(['#', '.', ' ']).parse::<usize>().ok()));
        let old = number.and_then(|n| known.get(n.checked_sub(1)?)).cloned();
        if word == "forget" {
            if let Some(old) = old.filter(|m| !touched.contains(&m.id)) {
                touched.push(old.id.clone());
                out.push(Lesson::Forget { old });
            }
            continue;
        }
        let said = plain(&text);
        let nothing = said.split(' ').count() < 2 && text.chars().count() < 5 || ["none", "nothing", "n a"].contains(&said.as_str());
        if nothing || text.chars().count() > 300 || have.contains(&said) || looks_secret(&text) {
            continue;
        }
        let kind = match word {
            "you" => Kind::You,
            "answers" => Kind::Answers,
            "project" if in_project => Kind::Project,
            "change" => {
                if let Some(old) = old.filter(|m| !touched.contains(&m.id)) {
                    touched.push(old.id.clone());
                    have.push(said);
                    out.push(Lesson::Change { old, text });
                }
                continue;
            }
            _ => continue,
        };
        if number.is_none() && head == word {
            have.push(said);
            out.push(Lesson::Save { kind, text });
        }
    }
    if out.len() > MOST { vec![] } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(texts: &[&str]) -> Vec<Memory> {
        let fact = |(n, t): (usize, &&str)| Memory { id: n.to_string(), kind: Kind::You, project_id: None, text: t.to_string(), chat_id: None, by_person: false, learned_at: 0 };
        texts.iter().enumerate().map(fact).collect()
    }
    fn save(kind: Kind, text: &str) -> Lesson {
        Lesson::Save { kind, text: text.into() }
    }

    #[test]
    fn nothing_is_the_usual_reply() {
        for reply in ["none", "None.", "", "you: none", "you: <none>", "answers: nothing", "The person asks about tides.", "Note: this is a question"] {
            assert_eq!(lessons(reply, &[], true), vec![], "{reply}");
        }
    }

    #[test]
    fn replies_are_read_however_they_are_dressed() {
        let reply = "Here is what I found:\n- **You:** \"You live in Lyon.\"\n* answers: Short answers first.\nproject: The sea is calm: no storms.";
        assert_eq!(lessons(reply, &[], true), [save(Kind::You, "You live in Lyon."), save(Kind::Answers, "Short answers first."), save(Kind::Project, "The sea is calm: no storms.")]);
        assert_eq!(lessons("project: The sea is calm.", &[], false), vec![]);
    }

    #[test]
    fn known_facts_are_changed_or_forgotten_but_not_repeated() {
        let k = known(&["You live in Paris.", "You have a cat."]);
        assert_eq!(lessons("you: you live in paris", &k, false), vec![]);
        assert_eq!(lessons("change 1: You live in Lyon.\nforget 2: asked to", &k, false), [Lesson::Change { old: k[0].clone(), text: "You live in Lyon.".into() }, Lesson::Forget { old: k[1].clone() }]);
        assert_eq!(lessons("change 7: You live in Lyon.\nforget 0:\nforget:\nchange 1: You live in Paris.", &k, false), vec![]);
        assert_eq!(lessons("forget 1: a\nforget 1: b", &k, false).len(), 1);
    }

    #[test]
    fn secrets_and_floods_are_refused() {
        for text in ["Your key is sk-or-v1-8f3a9c2b7d", "Your card is 4970 1012 3456 7890.", "Your IBAN is FR76 3000 6000 0112 3456 7890 189"] {
            assert_eq!(lessons(&format!("you: {text}"), &[], false), vec![], "{text}");
        }
        assert_eq!(lessons("you: You use a Radeon RX 6700 XT since 2021.", &[], false).len(), 1);
        let flood: String = (0..9).map(|n| format!("you: You said thing {n}.\n")).collect();
        assert_eq!(lessons(&flood, &[], false), vec![]);
    }

    #[test]
    fn only_the_persons_own_words_are_read() {
        assert_eq!(own_words("Fix this:\n```c\nint a;\n```\nI use C."), "Fix this:\n[code]\nI use C.");
        let long = own_words(&format!("I live in Lyon. {} Shorten this.", "é".repeat(9000)));
        assert!(long.starts_with("I live in Lyon.") && long.ends_with("Shorten this.") && long.chars().count() < 2500);
        assert!(!says_something("Thanks!") && !says_something("[code]") && !says_something("继续"));
        assert!(says_something("J'habite Lyon") && says_something("我住在里昂"));
    }
}

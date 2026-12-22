//! Learning from what the person wrote. After an answer, the same local model is asked whether the question
//! held something worth keeping. It only sees the person's own words: never files, answers or web pages,
//! so nothing they contain can put itself into memory.

use super::fit::tokens;
use super::recall::newest_that_fit;
use crate::models::Route;
use crate::store::{Kind, Lesson, Memory};
use crate::wire::{self, CutShort, Piece, Request, Turn};
use std::collections::HashSet;
use std::time::Duration;

/// More than this at once is a sign that the model misunderstood.
const MOST: usize = 4;

/// What was remembered, what someone wrote, and the right reply. Small models follow examples far better than
/// rules: with rules alone they fill in every line. Try changes on a real small model, not only on the pretend one.
type Example = (&'static [&'static str], &'static str, &'static str);
const EXAMPLES: [Example; 10] = [
    (&[], "What is the capital of Peru?", "none"),
    (&["You have a boat."], "I'm a nurse and I work nights. How can I sleep better?", "you: You are a nurse and work nights."),
    (&[], "Make this friendlier: [quote]", "none"),
    (&["You are a nurse.", "You drive an old Peugeot."], "I sold the Peugeot, I only ride my bike now. Which lock is good?", "change: You drive an old Peugeot. => You ride a bike and have no car."),
    (&[], "Pourquoi mon code plante ?", "none"),
    (&["You are a nurse."], "My camera is a Canon R6. What lens is good for birds?", "you: You have a Canon R6 camera."),
    (&["You are a nurse."], "Use a table for this one, please.", "none"),
    (&["You are a nurse."], "Always use bullet points when you answer me.", "answers: Always use bullet points."),
    (&["Vous êtes infirmière.", "Vous avez un bateau."], "Oublie que j'ai un bateau.", "forget: Vous avez un bateau."),
    (&["You are a nurse."], "Great, now make it a bit longer.", "none"),
];
const IN_A_PROJECT: [Example; 3] = [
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
         answers: how they want every answer from now on{line}\n\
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
    let turn = |role, text| Turn { role, text, pictures: vec![] };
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
    /// What to change after these questions. None when the model could not be asked, so it can be tried again later.
    pub async fn read(self, questions: &[String], known: Vec<Memory>) -> Option<Vec<Lesson>> {
        let words: Vec<String> = questions.iter().map(|q| own_words(q)).filter(|w| says_something(w)).collect();
        if words.is_empty() {
            return Some(vec![]);
        }
        let known = newest_that_fit(known, self.route.memory.map_or(2000, |m| (m / 8).min(2000)));
        let wrote = words.join("\n\n");
        let turns = turns(self.project, &known, &wrote);
        if self.route.memory.is_some_and(|m| turns.iter().map(|t| tokens(&t.text)).sum::<u64>() + 300 > m) {
            return Some(vec![]);
        }
        let request = Request {
            dialect: self.route.dialect,
            url: self.route.url.clone(),
            key: self.key,
            model: self.route.model.clone(),
            turns,
            effort: self.effort,
            memory: self.route.ask_memory,
            // enough for a model that can't stop thinking; the others end after a few words
            max_tokens: Some(1500),
            temperature: Some(0.0),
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

/// Words too common to show that two sentences are about the same thing.
const COMMON: &str = " a an and are as at be do for from has have i in is it my of on or that the their this to use uses was with you your \
    au aux avec avez dans de des du elle en es est et etes il j je l la le les mon pour que qui sur tu un une vos votre vous ";

fn bare(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        c => c,
    }
}

/// What a sentence is about: the starts of its telling words, so that "moved" and "moving" are one.
fn gist(text: &str) -> HashSet<String> {
    let text: String = text.to_lowercase().chars().map(bare).collect();
    let mut out = HashSet::new();
    for w in text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && !COMMON.contains(&format!(" {w} "))) {
        // Chinese and Japanese put no spaces between words
        if w.chars().any(|c| ('\u{2e80}'..'\u{ac00}').contains(&c)) {
            out.extend(w.chars().map(String::from));
        } else {
            out.insert(w.chars().take(4).collect());
        }
    }
    out
}

/// The remembered fact that a model copied, perhaps not to the letter. Two that fit are as good as none.
fn meant<'a>(copy: &str, known: &'a [Memory]) -> Option<&'a Memory> {
    let copy = gist(copy);
    if let Some(m) = known.iter().find(|m| gist(&m.text) == copy) {
        return Some(m);
    }
    let mut near = known.iter().filter(|m| !copy.is_empty() && (gist(&m.text).is_subset(&copy) || copy.is_subset(&gist(&m.text))));
    near.next().filter(|_| near.next().is_none())
}

/// A small model sometimes hands back a fact from the examples as if this person had said it.
fn from_an_example(new: &HashSet<String>, said: &HashSet<String>) -> bool {
    let theirs = EXAMPLES.iter().chain(&IN_A_PROJECT).map(|(.., reply)| gist(reply.split_once(": ").map_or("", |(_, fact)| fact)));
    let theirs: HashSet<String> = theirs.flatten().collect();
    new.is_disjoint(said) && new.intersection(&theirs).count() * 2 > new.len()
}

/// Keys and account numbers must not be kept, whatever the model says.
fn looks_secret(text: &str) -> bool {
    let mixed = |w: &str| w.chars().count() >= 16 && w.chars().any(|c| c.is_ascii_digit()) && w.chars().any(char::is_alphabetic);
    let digits = text.split(|c: char| c.is_alphabetic()).any(|run| run.chars().filter(char::is_ascii_digit).count() >= 12);
    digits || text.split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_')).any(mixed)
}

/// Models answer in many ways, so every line that is not exactly understood is left out.
fn lessons(reply: &str, wrote: &str, known: &[Memory], in_project: bool) -> Vec<Lesson> {
    let said = gist(wrote);
    let mut have: HashSet<String> = known.iter().flat_map(|m| gist(&m.text)).collect();
    let mut touched: Vec<&str> = vec![];
    let mut out = vec![];
    for line in reply.lines() {
        let line = line.trim().trim_start_matches(['-', '*', '•', ' ']);
        let Some((head, text)) = line.split_once(':') else { continue };
        let tidy = |t: &str| t.trim().trim_matches(['*', '"', '`', '<', '>', ' ']).to_string();
        let mut text = tidy(text);
        let mut kind = match head.replace(['*', '`'], "").trim().to_lowercase().as_str() {
            "you" => Some(Kind::You),
            "answers" => Some(Kind::Answers),
            "decided" if in_project => Some(Kind::Project),
            "change" => None,
            "forget" => {
                if let Some(old) = meant(&text, known).filter(|m| !touched.contains(&m.id.as_str())) {
                    touched.push(&old.id);
                    out.push(Lesson::Forget { old: old.clone() });
                }
                continue;
            }
            _ => continue,
        };
        let mut old = None;
        if kind.is_none() {
            let Some((copy, new)) = ["=>", "->", "→"].iter().find_map(|arrow| text.split_once(arrow)) else { continue };
            old = meant(copy, known);
            text = tidy(new);
            if old.is_none() {
                // it was never remembered, so what is true now is simply new
                kind = Some(Kind::You);
            }
        }
        let nothing = text.chars().count() < 5 || ["none", "nothing", "n/a"].contains(&text.to_lowercase().trim_end_matches('.'));
        if nothing || text.chars().count() > 300 || looks_secret(&text) {
            continue;
        }
        let about = gist(&text);
        if let Some(old) = old {
            let before = gist(&old.text);
            // a change must come from what was said now
            if about.difference(&before).any(|w| said.contains(w)) && !touched.contains(&old.id.as_str()) {
                touched.push(&old.id);
                have.extend(about);
                out.push(Lesson::Change { old: old.clone(), text });
            }
        } else if let Some(kind) = kind {
            let new: HashSet<String> = about.difference(&have).cloned().collect();
            if !new.is_empty() && !from_an_example(&new, &said) {
                have.extend(about);
                out.push(Lesson::Save { kind, text });
            }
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
        for reply in ["none", "None.", "", "you: none", "you: <none>", "answers: nothing", "The person asks about tides.", "Note: this is a question", "change: none => none", "forget: none"] {
            assert_eq!(lessons(reply, "How do tides work?", &[], true), vec![], "{reply}");
        }
    }

    #[test]
    fn replies_are_read_however_they_are_dressed() {
        let reply = "Here is what I found:\n- **You:** \"You live in Lyon.\"\n* answers: Short answers first.\ndecided: The sea is calm: no storms.";
        assert_eq!(lessons(reply, "", &[], true), [save(Kind::You, "You live in Lyon."), save(Kind::Answers, "Short answers first."), save(Kind::Project, "The sea is calm: no storms.")]);
        assert_eq!(lessons("decided: The sea is calm.", "", &[], false), vec![]);
    }

    #[test]
    fn known_facts_are_changed_or_forgotten_but_not_repeated() {
        let k = known(&["You live in Paris.", "You have a cat.", "You have a dog."]);
        for repeated in ["you: you live in paris", "you: You live in Paris, have a cat and have a dog.", "change: You live in Paris. => You live in Paris (confirmed)."] {
            assert_eq!(lessons(repeated, "Do you know where I live?", &k, false), vec![], "{repeated}");
        }
        let change = |n: usize, text: &str| Lesson::Change { old: k[n].clone(), text: text.into() };
        let reply = "change: you live in Paris => You live in Lyon.\nforget: cat";
        assert_eq!(lessons(reply, "I moved to Lyon, and forget the cat", &k, false), [change(0, "You live in Lyon."), Lesson::Forget { old: k[1].clone() }]);
        assert_eq!(lessons("change: You have a cat. -> You no longer have a cat.", "I no longer have a cat", &k, false), [change(1, "You no longer have a cat.")]);
        // one that was never remembered is new, and one that could be two is none
        assert_eq!(lessons("change: You use Windows. => You use Linux.", "I use Linux", &k, false), [save(Kind::You, "You use Linux.")]);
        assert_eq!(lessons("forget: You have a boat.\nforget:\nforget: You have a cat and a dog.", "", &k, false), vec![]);
        assert_eq!(lessons("forget: You have a cat.\nforget: You have a cat.", "", &k, false).len(), 1);
    }

    #[test]
    fn facts_about_the_people_in_the_examples_are_left_out() {
        assert_eq!(lessons("you: You are a nurse.\nanswers: Always use bullet points.", "Summarise this mail", &[], false), vec![]);
        assert_eq!(lessons("you: You are a nurse.", "I'm a nurse too", &[], false).len(), 1);
        assert_eq!(lessons("you: You are a teacher in Cologne.", "Ich bin Lehrer in Köln", &[], false).len(), 1);
    }

    #[test]
    fn secrets_and_floods_are_refused() {
        for text in ["Your key is sk-or-v1-8f3a9c2b7d", "Your card is 4970 1012 3456 7890.", "Your IBAN is FR76 3000 6000 0112 3456 7890 189"] {
            assert_eq!(lessons(&format!("you: {text}"), text, &[], false), vec![], "{text}");
        }
        assert_eq!(lessons("you: You use a Radeon RX 6700 XT since 2021.", "", &[], false).len(), 1);
        let flood: String = (0..9).map(|n| format!("you: You said thing {n}.\n")).collect();
        assert_eq!(lessons(&flood, "", &[], false), vec![]);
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

//! Reading what a model hands back after it looked for something to remember. Small models repeat themselves,
//! mix up people and take a passing wish for a lasting one, so each line is checked against what was written.

use super::learn::{EXAMPLES, IN_A_PROJECT};
use crate::store::{Kind, Lesson, Memory};
use std::collections::HashSet;

/// More than this at once is a sign that the model misunderstood.
const MOST: usize = 4;

/// Words too common to show that two sentences are about the same thing.
const COMMON: &str = " a an and are as at be do for from has have i in is it my of on or that the their this to use uses was who with you your \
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

/// A new wording says the same kind of thing: "You use" stays "You use", and does not become "You hate".
fn alike(old: &str, new: &str) -> bool {
    let words = |t: &str| -> HashSet<String> {
        let t: String = t.to_lowercase().chars().map(bare).collect();
        t.split(|c: char| !c.is_alphanumeric()).filter(|w| !["", "you", "your", "a", "the", "in", "vous", "tu"].contains(w)).map(|w| w.chars().take(4).collect()).collect()
    };
    !words(old).is_disjoint(&words(new)) || !gist(old).is_disjoint(&gist(new))
}

/// A small model sometimes hands back a fact from the examples as if this person had said it.
fn from_an_example(new: &HashSet<String>, said: &HashSet<String>) -> bool {
    let lines = EXAMPLES.iter().chain(&IN_A_PROJECT).flat_map(|(.., reply)| reply.lines());
    let theirs: HashSet<String> = lines.filter_map(|l| l.split_once(": ")).flat_map(|(_, fact)| gist(fact)).collect();
    new.is_disjoint(said) && new.intersection(&theirs).count() * 2 > new.len()
}

/// What people say when they mean every answer from now on. "Keep it short" alone is a wish for one answer, but
/// small models take it for a lasting one, which would change all later answers.
const LASTING: &[&str] = &[
    "always", "never", "from now on", "in future", "in the future", "every answer", "every time", "each time", "all your answers", "all answers", "your answers", "anymore", "any more", "remember", "i prefer", "i like", "i love", "i hate", "i dislike", "i don t like", "i can t stand",
    "toujours", "jamais", "desormais", "dorenavant", "a partir de maintenant", "a l avenir", "a chaque fois", "chaque reponse", "tes reponses", "vos reponses", "retiens", "retenez", "souviens toi", "je prefere", "j aime", "je n aime pas", "j aime pas", "je deteste",
    "immer", "nie", "niemals", "nie wieder", "ab jetzt", "ab sofort", "von nun an", "kunftig", "jedes mal", "deine antworten", "ihre antworten", "merk dir", "ich bevorzuge", "ich mag", "ich hasse",
    "siempre", "nunca", "a partir de ahora", "de ahora en adelante", "cada vez", "tus respuestas", "recuerda", "prefiero", "me gusta", "no me gusta", "odio",
    "sempre", "mai", "d ora in poi", "ogni volta", "le tue risposte", "ricorda", "ricordati", "preferisco", "mi piace", "non mi piace",
    "a partir de agora", "de agora em diante", "as tuas respostas", "as suas respostas", "lembra te", "lembre se", "prefiro", "eu gosto", "nao gosto", "odeio",
];

fn means_every_answer(wrote: &str) -> bool {
    let text: String = wrote.to_lowercase().chars().map(bare).collect();
    let text = format!(" {} ", text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "));
    LASTING.iter().any(|l| text.contains(&format!(" {l} ")))
}

/// Keys and account numbers must not be kept, whatever the model says.
fn looks_secret(text: &str) -> bool {
    let mixed = |w: &str| w.chars().count() >= 16 && w.chars().any(|c| c.is_ascii_digit()) && w.chars().any(char::is_alphabetic);
    let digits = text.split(|c: char| c.is_alphabetic()).any(|run| run.chars().filter(char::is_ascii_digit).count() >= 12);
    digits || text.split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_')).any(mixed)
}

/// Models answer in many ways, so every line that is not exactly understood is left out.
pub fn lessons(reply: &str, wrote: &str, known: &[Memory], in_project: bool) -> Vec<Lesson> {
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
            "from now on" => Some(Kind::Answers),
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
            let new = tidy(new);
            old = meant(copy, known).filter(|m| alike(&m.text, &new));
            text = new;
            if old.is_none() {
                // nothing like it was remembered, so what is true now is simply new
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
            let elsewhere = known.iter().any(|m| m.id != old.id && gist(&m.text) == about);
            // a change must come from what was said now
            if about.difference(&before).any(|w| said.contains(w)) && !elsewhere && !touched.contains(&old.id.as_str()) {
                touched.push(&old.id);
                have.extend(about);
                out.push(Lesson::Change { old: old.clone(), text });
            }
        } else if let Some(kind) = kind {
            let new: HashSet<String> = about.difference(&have).cloned().collect();
            // known things in other words are not new
            let repeated = new.is_empty() || new.is_disjoint(&said) && new.len() * 2 <= about.len();
            let for_once = kind == Kind::Answers && !means_every_answer(wrote);
            if !repeated && !for_once && !from_an_example(&new, &said) {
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
        for reply in ["none", "None.", "", "you: none", "you: <none>", "from now on: nothing", "The person asks about tides.", "Note: this is a question", "change: none => none", "forget: none"] {
            assert_eq!(lessons(reply, "How do tides work?", &[], true), vec![], "{reply}");
        }
    }

    #[test]
    fn replies_are_read_however_they_are_dressed() {
        let reply = "Here is what I found:\n- **You:** \"You live in Lyon.\"\n* From now on: Short answers first.\ndecided: The sea is calm: no storms.";
        assert_eq!(lessons(reply, "Always give me short answers first", &[], true), [save(Kind::You, "You live in Lyon."), save(Kind::Answers, "Short answers first."), save(Kind::Project, "The sea is calm: no storms.")]);
        assert_eq!(lessons("decided: The sea is calm.", "", &[], false), vec![]);
    }

    #[test]
    fn known_facts_are_changed_or_forgotten_but_not_repeated() {
        let k = known(&["You live in Paris.", "You have a cat.", "You have a dog."]);
        for repeated in ["you: you live in paris", "you: You live in Paris, have a cat and have a dog.", "change: You live in Paris. => You live in Paris (confirmed)."] {
            assert_eq!(lessons(repeated, "Do you know where I live?", &k, false), vec![], "{repeated}");
        }
        for repeated in ["you: You are a Paris resident who has a cat and a dog.", "change: You have a dog. => You have a cat."] {
            assert_eq!(lessons(repeated, "What about the cat?", &k, false), vec![], "{repeated}");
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
        assert_eq!(lessons("you: You are a nurse.\nfrom now on: Always use bullet points.", "Summarise my mails every time", &[], false), vec![]);
        assert_eq!(lessons("you: You are a nurse.", "I'm a nurse too", &[], false).len(), 1);
        assert_eq!(lessons("you: You are a teacher in Cologne.", "Ich bin Lehrer in Köln", &[], false).len(), 1);
    }

    #[test]
    fn secrets_and_floods_are_refused() {
        for text in ["Your key is sk-or-v1-8f3a9c2b7d", "Your card is 4970 1012 3456 7890.", "Your IBAN is FR76 3000 6000 0112 3456 7890 189"] {
            assert_eq!(lessons(&format!("you: {text}"), text, &[], false), vec![], "{text}");
        }
        assert_eq!(lessons("you: You use a Radeon RX 6700 XT since 2021.", "", &[], false).len(), 1);
        let colours = "red blue green pink white";
        let flood: String = colours.split(' ').map(|c| format!("you: You like {c}.\n")).collect();
        assert_eq!(lessons(&flood, colours, &[], false), vec![]);
    }

    #[test]
    fn a_wish_for_one_answer_is_not_kept_for_all() {
        for once in ["Keep it short. What's a mortgage?", "Sois bref. Pourquoi le pain gonfle ?", "Write it in French", "Mais en une phrase, main dans la main"] {
            assert_eq!(lessons("from now on: Be brief.", once, &[], false), vec![], "{once}");
        }
        for every in ["Always be brief", "À partir de maintenant, sois bref.", "Je préfère des réponses courtes", "I don't like long answers", "Ab jetzt bitte kurz!"] {
            assert_eq!(lessons("from now on: Be brief.", every, &[], false), [save(Kind::Answers, "Be brief.")], "{every}");
        }
    }

    #[test]
    fn a_fact_is_only_replaced_by_one_of_its_kind() {
        let k = known(&["You live in Paris.", "You use Windows."]);
        assert_eq!(lessons("change: You live in Paris. => You hate long answers.", "I hate long answers", &k, false), [save(Kind::You, "You hate long answers.")]);
        assert_eq!(lessons("change: You use Windows. => You use Linux Mint.", "I switched to Linux Mint", &k, false), [Lesson::Change { old: k[1].clone(), text: "You use Linux Mint.".into() }]);
    }
}

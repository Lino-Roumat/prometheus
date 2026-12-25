//! A quiz the person answers with clicks. The screen knows what is right, so each click is answered at once, and no
//! model has to be there for it.

use super::{bare, choices, list, text, which, words, QUESTION};
use crate::store::new_id;
use crate::tools::{At, Next, Outcome, Tool, ToolSpec};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub(crate) const QUIZ: &str = "give_quiz";

const MOST: usize = 30;
const CHOICES: usize = 6;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Question {
    pub question: String,
    pub choices: Vec<String>,
    /// The place of the right one.
    pub right: usize,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
}

/// What the step shows.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Test {
    pub title: String,
    pub questions: Vec<Question>,
    /// What was chosen, in the order of the questions.
    #[serde(default)]
    pub answers: Vec<usize>,
}

/// A letter or a number instead of the words, as in "B".
fn by_mark(right: &str, count: usize) -> Option<usize> {
    let mark = right.trim().trim_end_matches([')', '.', ':']);
    let mut letters = mark.chars();
    let letter = letters.next().filter(|_| letters.next().is_none())?;
    letter.is_ascii_uppercase().then(|| (letter as u8 - b'A') as usize).filter(|n| *n < count)
}

/// Models put the right one in the same place again and again. With two choices, such as true and false, the order
/// is the usual one.
fn shuffle(q: &mut Question) {
    if q.choices.len() < 3 {
        return;
    }
    let right = q.choices[q.right].clone();
    let mut all: Vec<(String, String)> = q.choices.drain(..).map(|c| (new_id(), c)).collect();
    all.sort();
    q.choices = all.into_iter().map(|(_, c)| c).collect();
    q.right = q.choices.iter().position(|c| *c == right).unwrap_or(0);
}

fn read_one(v: &Value) -> Option<Question> {
    let question = words(v, &QUESTION);
    let written: Vec<String> = choices(v).iter().filter_map(text).collect();
    let mut all: Vec<String> = vec![];
    for c in &written {
        if !all.iter().any(|a| a == bare(c)) {
            all.push(bare(c).into());
        }
    }
    all.truncate(CHOICES);
    let right = words(v, &["right", "answer", "correct"]);
    let at = which(&all, &right).or_else(|| by_mark(&right, all.len()).filter(|_| all.len() == written.len())).or_else(|| {
        // only the wrong ones were listed, and the right one stands apart
        let apart = right.chars().count() > 1 && all.len() < CHOICES && right.parse::<u32>().is_err();
        apart.then(|| all.push(bare(&right).into())).map(|()| all.len() - 1)
    })?;
    Some(Question { question, choices: all, right: at, why: words(v, &["why", "explanation", "because"]) }).filter(|q| !q.question.is_empty() && q.choices.len() > 1)
}

/// The quiz, and how many of its questions could not be used.
fn read(inputs: &Value) -> (Test, usize) {
    let all = list(inputs, "questions");
    let questions: Vec<Question> = all.iter().filter_map(read_one).collect();
    let lost = all.len() - questions.len();
    (Test { title: words(inputs, &["title", "subject", "topic", "name"]), questions: questions.into_iter().take(MOST).collect(), answers: vec![] }, lost)
}

impl Test {
    /// Takes the answer to the next question. False when it is none.
    pub fn take(&mut self, choice: usize) -> bool {
        let is = self.questions.get(self.answers.len()).is_some_and(|q| choice < q.choices.len());
        if is {
            self.answers.push(choice);
        }
        is
    }

    /// How it went so far, for the model.
    pub fn told(&self) -> String {
        let (n, of) = (self.answers.len(), self.questions.len());
        if n == 0 {
            return "The quiz is on the screen. The person has not answered anything yet.".into();
        }
        let wrong: Vec<String> = self.questions.iter().zip(&self.answers).filter(|(q, a)| q.right != **a).map(|(q, a)| format!("\n- {} They chose \"{}\", right is \"{}\".", q.question, q.choices[*a], q.choices[q.right])).collect();
        let far = if n == of { "The person finished the quiz".to_string() } else { format!("So far the person answered {n} of the {of} questions of the quiz") };
        let list = if wrong.is_empty() { String::new() } else { format!(" Not right:{}", wrong.concat()) };
        format!("{far}: {} of {n} right.{list}", n - wrong.len())
    }

    pub fn page(&self) -> String {
        let mut out = format!("**{}**\n\n", self.title);
        for (n, q) in self.questions.iter().enumerate() {
            let chose = self.answers.get(n).map_or(String::new(), |a| format!(" You chose: {}.", q.choices[*a]));
            out.push_str(&format!("{}. {} ({})\n   Right: {}.{chose} {}\n", n + 1, q.question, q.choices.join(" / "), q.choices[q.right], q.why));
        }
        out + "\n"
    }
}

pub struct Quiz {
    /// The quiz ends the answer. A thread has to tell the chat it works for what it did.
    pub last: bool,
}

#[async_trait]
impl Tool for Quiz {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: QUIZ,
            about: "Puts a quiz on the screen that the person answers by clicking, and sees at once what was right. Use it whenever they want a quiz, a test, or to be asked about something they learn. Never write a quiz as text. It ends your answer, so do everything else that was asked before it.".into(),
            inputs: json!({ "type": "object", "properties": {
                "title": { "type": "string", "description": "The subject, in one to four words" },
                "questions": { "type": "array", "description": "Five, unless they want another number", "items": { "type": "object", "properties": {
                    "question": { "type": "string", "description": "In the language the person writes in" },
                    "choices": { "type": "array", "items": { "type": "string" }, "description": "Four short, different ones. One is right, the others are clearly wrong." },
                    "right": { "type": "string", "description": "The right choice, word for word" },
                    "why": { "type": "string", "description": "Why it is right, in one sentence. Name no letters or numbers of choices: they are mixed." }
                }, "required": ["question", "choices", "right", "why"] } }
            }, "required": ["title", "questions"] }),
        }
    }

    fn starting(&self, inputs: &Value) -> Value {
        json!({ "title": words(inputs, &["title"]) })
    }

    async fn run(&self, inputs: Value, _: &At<'_>) -> Outcome {
        let (mut quiz, lost) = read(&inputs);
        if quiz.questions.len() <= lost {
            return Outcome::failed("There is no quiz yet. Give a list of questions, each with its choices, and with the words of the right one in \"right\".", Value::Null);
        }
        quiz.questions.iter_mut().for_each(shuffle);
        let lost = if lost == 0 { String::new() } else { format!(" {lost} could not be used, because their right choice was not clear.") };
        let said = format!("The quiz is on the screen now, with {} questions.{lost} Say that in one short sentence, and nothing about the questions or what is right.", quiz.questions.len());
        Outcome::done(said, json!(quiz)).later(quiz.told()).next(if self.last { Next::Over } else { Next::GoOn })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quiz_is_read_however_it_was_written() {
        let q = |right: Value, choices: Value| read_one(&json!({ "question": "Which?", "choices": choices, "right": right, "why": "So." }));
        let four = json!(["A) Han", "B) Tang", "C) Ming", "D) Qing"]);
        for right in ["Ming", "C) Ming", "C", "C.", "The Ming"] {
            let q = q(json!(right), four.clone()).unwrap();
            assert_eq!((q.choices[q.right].as_str(), q.choices.len()), ("Ming", 4), "{right}");
        }
        assert_eq!(q(json!(1949), json!([1911, 1949])).unwrap().right, 1);
        assert_eq!(q(json!(true), json!(["true", "false"])).unwrap().right, 0);
        // the right one stands apart
        assert_eq!(q(json!("Ming"), json!(["Han", "Tang"])).unwrap().choices, ["Han", "Tang", "Ming"]);
        // nobody can know what this means
        assert!(q(json!(2), four).is_none() && q(json!("x"), json!(["Han"])).is_none());
        let (test, lost) = read(&json!({ "title": "China", "questions": [{ "question": "Which?", "options": { "A": "Han", "B": "Ming" }, "answer": "B" }, { "question": "Lost?" }] }));
        assert_eq!((test.questions.len(), test.questions[0].right, lost), (1, 1, 1));
        assert!(read(&json!({})).0.questions.is_empty());
    }

    #[test]
    fn the_right_one_is_not_always_in_the_same_place() {
        let mut places = [0; 4];
        for _ in 0..400 {
            let mut q = Question { question: "?".into(), choices: ["a", "b", "c", "d"].map(String::from).into(), right: 1, why: String::new() };
            shuffle(&mut q);
            assert_eq!(q.choices[q.right], "b");
            places[q.right] += 1;
        }
        assert!(places.iter().all(|n| *n > 40), "{places:?}");
    }

    #[test]
    fn the_model_hears_how_it_went() {
        let one = |right| Question { question: "Which?".into(), choices: vec!["Han".into(), "Ming".into()], right, why: "So.".into() };
        let mut t = Test { title: "China".into(), questions: vec![one(1), one(0)], answers: vec![] };
        assert!(t.told().contains("not answered") && !t.take(2) && t.take(1));
        assert_eq!(t.told(), "So far the person answered 1 of the 2 questions of the quiz: 1 of 1 right.");
        assert!(t.take(1) && !t.take(0));
        assert_eq!(t.told(), "The person finished the quiz: 1 of 2 right. Not right:\n- Which? They chose \"Ming\", right is \"Han\".");
        assert!(t.page().contains("2. Which? (Han / Ming)\n   Right: Han. You chose: Ming. So."), "{}", t.page());
    }
}

//! Asking the person something. They click a choice, write their own words, or leave it to the model. That ends the
//! answer with their words, and the model goes on in a new one.

use super::{bare, choices, list, shown, text, which, words, QUESTION};
use crate::store::{Step, StepState};
use crate::tools::{At, Deed, Next, Outcome, Tool, ToolSpec};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub(crate) const ASK: &str = "ask_person";

/// More at once is an interrogation. The model can ask again later.
const MOST: usize = 6;
const CHOICES: usize = 8;

/// When to ask. Try any change on a real small model, on plain questions too: it must not ask before every answer.
const HINT: &str = "Before you make a plan, a project, an app, a speech or another larger piece of work, think of what only the person can tell you: what they like, need, have or know. If that would change the result, call ask_person first, with all your questions in one call. When there are ideas or ways to choose from, offer them with ask_person as well, so that they can click one. Never write questions or a list of ideas as text. Answer small requests and plain questions right away, without asking.";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Choice {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub about: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Question {
    pub question: String,
    /// None when only their own words can answer it.
    pub choices: Vec<Choice>,
    #[serde(default)]
    pub several: bool,
    /// The one the model would take.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggest: Option<usize>,
}

/// What the person said to one question. With neither, it is left to the model.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Given {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picked: Vec<usize>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub words: String,
}

/// What the step shows.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Asked {
    pub questions: Vec<Question>,
    #[serde(default)]
    pub answers: Vec<Given>,
}

fn is_one_of(all: &[&str], name: &str) -> bool {
    let name = name.to_lowercase();
    all.iter().any(|o| name == *o || name.strip_prefix(o).is_some_and(|r| r.starts_with([' ', '.', ',', ':', '…', '('])))
}

/// The screen has a place for their own words under every question.
fn is_other(name: &str) -> bool {
    is_one_of(&["other", "something else", "none of these", "none of the above"], name)
}

/// Then more than one makes sense, and they can choose all of them by themselves.
fn is_all(name: &str) -> bool {
    is_one_of(&["all of these", "all of the above", "all of them"], name)
}

fn read_one(v: &Value) -> Option<Question> {
    let question = words(v, &QUESTION);
    let mut all: Vec<Choice> = vec![];
    let mut several = v["several"] == true || v["several"] == "true";
    for c in choices(v) {
        let name = text(&c).unwrap_or_else(|| words(&c, &["name", "label", "title", "choice", "value"]));
        let name = bare(&name).to_string();
        several |= is_all(&name);
        if !name.is_empty() && !is_other(&name) && !is_all(&name) && !all.iter().any(|a| a.name == name) {
            all.push(Choice { name, about: words(&c, &["about", "description", "detail"]) });
        }
    }
    all.truncate(CHOICES);
    let names: Vec<String> = all.iter().map(|c| c.name.clone()).collect();
    let suggest = text(&v["suggest"]).and_then(|s| which(&names, &s)).filter(|_| all.len() > 1);
    several &= all.len() > 1;
    Some(Question { question, choices: all, several, suggest: suggest.filter(|_| !several) }).filter(|q| !q.question.is_empty())
}

pub fn read(inputs: &Value) -> Vec<Question> {
    list(inputs, "questions").iter().filter_map(read_one).take(MOST).collect()
}

impl Asked {
    pub fn complete(&self) -> bool {
        self.answers.len() >= self.questions.len()
    }

    /// Takes the answer to the next question. False when it is none.
    pub fn take(&mut self, mut given: Given) -> bool {
        let Some(q) = self.questions.get(self.answers.len()) else { return false };
        given.picked.sort();
        given.picked.dedup();
        given.words = given.words.trim().into();
        if given.picked.iter().any(|n| *n >= q.choices.len()) || (!q.several && given.picked.len() > 1) {
            return false;
        }
        self.answers.push(given);
        true
    }

    fn line(q: &Question, a: &Given) -> String {
        let mut said: Vec<&str> = a.picked.iter().filter_map(|n| q.choices.get(*n)).map(|c| c.name.as_str()).collect();
        said.extend(Some(a.words.as_str()).filter(|w| !w.is_empty()));
        let said = if said.is_empty() { "(they leave this to you)".into() } else { said.join(", ") };
        format!("{} {said}", q.question)
    }

    /// The questions that were answered, each with what the person said, one in each line.
    pub fn lines(&self) -> String {
        self.questions.iter().zip(&self.answers).map(|(q, a)| Self::line(q, a)).collect::<Vec<_>>().join("\n")
    }

    /// What the model is told. The answers come first, because a long result is shortened at its end.
    pub fn told(&self) -> String {
        let left = if self.answers.contains(&Given::default()) { " Where they leave it to you, choose what fits best and say in a few words what you chose." } else { "" };
        match (self.answers.len(), self.complete()) {
            (0, _) => "They have not answered yet.".into(),
            (_, true) => format!("The person answered:\n{}\n\nNow do what they asked for, with this.{left}", self.lines()),
            _ => format!("So far the person answered:\n{}\n\nThe other questions are still open.{left}", self.lines()),
        }
    }
}

/// What the person answered in these steps, for those who were not there, such as a thread that gets a job.
pub(crate) fn said(steps: &[Step]) -> Vec<String> {
    steps.iter().filter(|s| s.tool == ASK).filter_map(|s| shown::<Asked>(&s.shown)).map(|a| a.lines()).filter(|l| !l.is_empty()).collect()
}

pub struct Ask;

#[async_trait]
impl Tool for Ask {
    fn deed(&self) -> Deed {
        Deed::Looked
    }
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: ASK,
            about: "Shows the person one to four short questions, or ideas to choose from, as buttons. Use it whenever you would ask them something or give them ideas or options to pick from: they click, instead of reading a list and typing. They can always write their own answer or leave it to you, so don't offer \"other\". You get their answers right here and go on.".into(),
            inputs: json!({ "type": "object", "properties": { "questions": { "type": "array", "items": { "type": "object", "properties": {
                "question": { "type": "string", "description": "Short and plain" },
                "choices": { "type": "array", "description": "Two to five different answers to click, not things to fill in. Empty when only they know the answer, such as a name.", "items": { "type": "object", "properties": {
                    "name": { "type": "string", "description": "One to five words" },
                    "about": { "type": "string", "description": "What it means for them, in one short sentence, when the name doesn't say it" }
                }, "required": ["name"] } },
                "several": { "type": "boolean", "description": "true for things that go together, such as interests. Not when they have to decide for one." },
                "suggest": { "type": "string", "description": "The name of the choice you would take, when you have a good reason" }
            }, "required": ["question", "choices"] } } }, "required": ["questions"] }),
        }
    }

    fn hint(&self) -> String {
        HINT.into()
    }

    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let questions = read(&inputs);
        if questions.is_empty() {
            return Outcome::failed("Nothing was asked. Give a list of questions, each with its choices.", Value::Null);
        }
        let mut asked = Asked { questions, answers: vec![] };
        let reply = at.ask(json!(asked)).await;
        if let Some(now) = reply.shown.as_ref().and_then(shown) {
            asked = now;
        }
        let (state, next) = if reply.yes { (StepState::Done, Next::Anew) } else { (StepState::Refused, Next::GoOn) };
        Outcome { state, ..Outcome::done(asked.told(), json!(asked)) }.next(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn questions_are_read_however_they_were_written() {
        let good = json!([{ "question": "Where to?", "choices": [{ "name": "Lisbon", "about": "By the sea" }, { "name": "Porto" }], "suggest": "Porto" }]);
        let one = Question { question: "Where to?".into(), choices: vec![Choice { name: "Lisbon".into(), about: "By the sea".into() }, Choice { name: "Porto".into(), about: String::new() }], several: false, suggest: Some(1) };
        for inputs in [json!({ "questions": good }), json!({ "questions": good.to_string() }), json!({ "questions": good[0] }), good[0].clone()] {
            assert_eq!(read(&inputs), [one.clone()], "{inputs}");
        }
        let odd = read(&json!({ "questions": [
            { "text": "Which?", "options": ["A) Red", "B) Blue", "Other (please say)", "B) Blue"], "several": "true", "suggest": "Red" },
            { "question": "What is it called?", "choices": [] },
            { "choices": ["lost"] },
        ] }));
        assert_eq!(odd[0].choices.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Red", "Blue"]);
        assert!(odd[0].several && odd[0].suggest.is_none() && odd[1].choices.is_empty() && odd.len() == 2);
        let both = read(&json!({ "question": "What do you like?", "choices": ["Food", "Art", "All of the above"], "suggest": "Art" }));
        assert!(both[0].several && both[0].choices.len() == 2 && both[0].suggest.is_none(), "{both:?}");
        assert!(read(&json!({})).is_empty() && read(&json!({ "questions": "soon" })).is_empty());
        assert!(is_other("Other…") && is_other("Something else") && !is_other("Otherworldly"));
    }

    #[test]
    fn the_model_is_told_what_was_said() {
        let questions = read(&json!({ "questions": [{ "question": "Who?", "choices": ["Me", "Us"] }, { "question": "What?", "choices": ["Food", "Art", "Sea"], "several": true }, { "question": "When?", "choices": ["May", "June"] }] }));
        let mut a = Asked { questions, answers: vec![] };
        assert!(!a.take(Given { picked: vec![2], ..Given::default() }) && !a.take(Given { picked: vec![0, 1], ..Given::default() }));
        assert!(a.take(Given { picked: vec![1], ..Given::default() }) && a.take(Given { picked: vec![2, 0, 2], words: " old boats ".into() }));
        assert!(a.told().starts_with("So far the person answered:\nWho? Us\nWhat? Food, Sea, old boats\n\nThe other"), "{}", a.told());
        assert!(!a.complete() && a.take(Given::default()) && a.complete() && !a.take(Given::default()));
        assert!(a.told().contains("When? (they leave this to you)\n\nNow do") && a.told().ends_with("what you chose."));
    }
}

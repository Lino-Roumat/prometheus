//! What happens when the person clicks on a card.

use super::ask::{Asked, Given};
use super::quiz::Test;
use super::{shown, ASK, QUIZ};
use crate::calls::answer;
use crate::events::Event;
use crate::problem::{Problem, Result};
use crate::store::{NewAnswer, NewQuestion, State, Step, StepState, ANSWERS};
use crate::tools::Reply;
use crate::App;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub(crate) struct Answered {
    /// The step with the card.
    id: String,
    /// How many questions were answered before this, as the screen saw it. A click that comes twice, or from a screen
    /// that is behind, changes nothing.
    at: usize,
    /// None goes back to the question before.
    given: Option<Given>,
    /// What goes on with the answers, when nothing waits for them any more.
    model: String,
    effort: String,
    #[serde(default)]
    web: bool,
}

impl App {
    /// Returns the chat when it goes on by itself now, and nothing when the click was only noted.
    pub(crate) fn answer_card(&self, a: Answered) -> Result<Value> {
        let _one = self.answers.one.lock().unwrap_or_else(|e| e.into_inner());
        let (message, step) = self.store.step(&a.id)?;
        match step.tool.as_str() {
            QUIZ => self.quiz(a, &message, step),
            ASK => self.asked(a, &message, step),
            _ => Err(Problem::new("bad_request")),
        }
    }

    fn note(&self, message: &str, step: &Step, told: &str) -> Result<()> {
        self.store.save_shown(step, told)?;
        let chat_id = self.store.message(message)?.chat_id;
        (self.answers.tell)(Event::Step { chat_id, message_id: message.into(), step: step.clone() });
        Ok(())
    }

    fn quiz(&self, a: Answered, message: &str, mut step: Step) -> Result<Value> {
        let mut quiz: Test = shown(&step.shown).ok_or_else(|| Problem::new("bad_request"))?;
        let Some(choice) = a.given.and_then(|g| g.picked.first().copied()) else { return Err(Problem::new("bad_request")) };
        if a.at == quiz.answers.len() && quiz.take(choice) {
            step.shown = json!(quiz);
            self.note(message, &step, &quiz.told())?;
        }
        Ok(Value::Null)
    }

    fn asked(&self, a: Answered, message: &str, mut step: Step) -> Result<Value> {
        let mut asked: Asked = shown(&step.shown).ok_or_else(|| Problem::new("not_asking"))?;
        if a.at != asked.answers.len() || asked.complete() {
            return Ok(Value::Null);
        }
        match a.given {
            None => drop(asked.answers.pop()),
            Some(given) => {
                if !asked.take(given) {
                    return Err(Problem::new("bad_request"));
                }
            }
        }
        step.shown = json!(asked);
        if step.state == StepState::Asking {
            if asked.complete() {
                self.answers.reply(&step.id, Reply { yes: true, shown: Some(step.shown), ..Reply::default() })?;
            } else {
                self.note(message, &step, &asked.told())?;
            }
            return Ok(Value::Null);
        }
        // Prometheus was closed while it asked. Whoever pressed Stop wants no more questions.
        let chat = self.store.message(message)?.chat_id;
        self.answers.check_free(&chat)?;
        let last = self.store.last_message(&chat)?.is_some_and(|m| m.id == message && m.state == State::Interrupted);
        if step.state != StepState::Stopped || !last {
            return Err(Problem::new("not_asking"));
        }
        if !asked.complete() {
            return self.note(message, &step, &asked.told()).map(|()| Value::Null);
        }
        let model = self.hub.model(&a.model)?;
        step.state = StepState::Done;
        self.store.save_step(&step, Some(&asked.told()))?;
        let new = NewAnswer { model: &model, effort: &a.effort, web: a.web };
        let id = self.store.ask(&chat, &NewQuestion { written_by: Some(ANSWERS), ..NewQuestion::default() }, &new)?;
        self.answers.begin(chat.clone(), id, model, a.effort);
        answer(self.show(&chat)?)
    }
}

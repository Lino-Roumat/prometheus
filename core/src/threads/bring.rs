//! Results on their way back to the main chat. It hears of them once nothing it gave out is still being
//! worked on, or with the next thing the person asks there, whichever comes first.

use crate::chat::Answers;
use crate::events::Event;
use crate::problem::Result;
use crate::store::{Brought, NewAnswer, NewQuestion, State, RESULTS};

impl Answers {
    /// The finished threads the main chat has not heard of. With `all`, nothing before every one has ended,
    /// and then also the ones that did not finish.
    pub(crate) fn brings(&self, main: &str, all: bool) -> Result<Vec<Brought>> {
        let jobs = self.store.open_jobs(main)?;
        if all && jobs.iter().any(|c| self.busy(&c.id)) {
            return Ok(vec![]);
        }
        let mut out = vec![];
        for c in jobs {
            let done = c.last == Some(State::Done) && !self.busy(&c.id);
            if done || all {
                let answer = if done { self.store.last_message(&c.id)?.map(|m| m.id) } else { None };
                out.push(Brought { thread: c.id, name: c.title, answer });
            }
        }
        if out.iter().all(|b| b.answer.is_none()) {
            out.clear();
        }
        Ok(out)
    }

    /// An answer ended in this chat. When that was the last one a main chat waited for, it goes on there.
    pub(crate) fn share(&self, chat: &str) {
        match self.try_share(chat) {
            // it was deleted meanwhile
            Err(p) if p.code == "not_found" => {}
            Err(problem) => (self.tell)(Event::Problem { problem }),
            Ok(()) => {}
        }
    }

    fn try_share(&self, chat: &str) -> Result<()> {
        let c = self.store.chat(chat)?;
        // whoever pressed Stop wants quiet: what is there comes with their next question
        if c.last == Some(State::Stopped) {
            return Ok(());
        }
        let mains = if c.main { vec![c.id] } else { self.store.mains_of(chat)? };
        for main in mains {
            let _one = self.one.lock().unwrap_or_else(|e| e.into_inner());
            if self.busy(&main) {
                // it is looked at again when that answer ends
                continue;
            }
            let brings = self.brings(&main, true)?;
            let c = self.store.chat(&main)?;
            let model = c.model.as_deref().and_then(|m| self.hub.model(m).ok());
            let (false, Some(model)) = (brings.is_empty(), model) else { continue };
            let new = NewAnswer { model: &model, effort: &c.effort, web: c.web };
            let id = self.store.ask(&main, &NewQuestion { written_by: Some(RESULTS), brings: &brings, ..NewQuestion::default() }, &new)?;
            self.begin(main.clone(), id, model, c.effort);
            (self.tell)(Event::Begun { chat_id: main });
        }
        Ok(())
    }

    /// Stops everything the main chat gave out.
    pub(crate) fn stop_jobs(&self, main: &str) -> Result<()> {
        self.store.open_jobs(main)?.iter().for_each(|c| self.stop(&c.id));
        Ok(())
    }

    /// Goes on with the jobs that were stopped, failed, or were cut off when Prometheus closed.
    pub(crate) fn resume_jobs(&self, main: &str) -> Result<()> {
        let _one = self.one.lock().unwrap_or_else(|e| e.into_inner());
        for c in self.store.open_jobs(main)? {
            if self.busy(&c.id) || c.last == Some(State::Done) {
                continue;
            }
            let (Some(last), Some(model)) = (self.store.last_message(&c.id)?, &c.model) else { continue };
            let model = self.hub.model(model)?;
            let id = self.store.answer_again(&last.id, &NewAnswer { model: &model, effort: &c.effort, web: c.web })?;
            self.begin(c.id.clone(), id, model, c.effort);
            (self.tell)(Event::Begun { chat_id: c.id });
        }
        Ok(())
    }
}

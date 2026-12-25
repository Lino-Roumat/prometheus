//! The small things a local model does after an answer: naming the chat, and looking for something to remember.

use super::job::Job;
use super::{learn, title};
use crate::events::Event;
use crate::models::Route;
use crate::problem::Result;
use crate::store::ANSWERS;

impl Job {
    /// After the first answer, or the first one in a branch, the model is asked for a better name.
    pub async fn name(&self, route: &Route, key: Option<String>, body: &str) {
        let store = &self.all.store;
        let Ok(messages) = store.messages(&self.chat) else { return };
        // questions the person answered with a click only divide the first answer
        let mut own = messages.iter().filter(|m| !m.copied);
        let mut later = own.clone().skip(1).filter(|m| m.role == "user");
        let (Some(question), Some(answer), true) = (own.next(), own.next_back(), later.all(|m| m.written_by.as_deref() == Some(ANSWERS))) else { return };
        let named = store.chat(&self.chat).map_or(true, |c| c.named);
        let can_be_quick = self.model.efforts.is_empty() || self.model.efforts[0] == "off";
        if answer.id != self.answer || named || !can_be_quick {
            return;
        }
        if let Some(t) = title::suggest(route, key, self.model.effort("off"), &question.body, body).await {
            if let Ok(chat) = store.suggest_title(&self.chat, &t) {
                (self.all.tell)(Event::Chat { chat });
            }
        }
    }

    /// Looks for something worth remembering in what was asked. When a new question stops this, the next
    /// answer makes up for it.
    pub async fn learn(&self, route: &Route, key: Option<String>) {
        let store = &self.all.store;
        let learned = async {
            if !store.memory_on()? {
                return Ok(());
            }
            let mut asked = store.unlearned(&self.answer)?;
            let recent = asked.split_off(asked.len().saturating_sub(3));
            store.learn(&self.answer, &asked.into_iter().map(|(id, _)| id).collect::<Vec<_>>(), &[])?;
            let project = store.chat(&self.chat)?.project_id.map(|id| store.project(&id)).transpose()?;
            let look = learn::Lookout { route, key, effort: self.model.effort("off"), project: project.as_ref().map(|p| p.name.as_str()) };
            // one at a time, because small models mix up what stands in two questions
            for (id, words) in recent {
                let known = store.facts_for(project.as_ref().map(|p| p.id.as_str()))?;
                let Some(lessons) = look.read(&words, known).await else { break };
                if store.learn(&self.answer, &[id], &lessons)? {
                    (self.all.tell)(Event::Memory { chat_id: self.chat.clone(), message_id: self.answer.clone() });
                }
            }
            Result::Ok(())
        };
        match learned.await {
            Ok(()) => {}
            // the chat was deleted meanwhile
            Err(p) if p.code == "not_found" => {}
            Err(problem) => (self.all.tell)(Event::Problem { problem }),
        }
    }
}

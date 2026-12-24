//! Turns at a model app. Most graphics cards can hold one model, writing one answer, so a second
//! answer waits for the first. First come, first served, but work in threads lets what the person asked go first.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;

#[derive(Default)]
struct Line {
    /// Each with whether it lets others go first.
    waiting: VecDeque<(u64, bool)>,
    active: usize,
    /// The model the active answers use. Another model has to wait until they are done.
    model: String,
}

#[derive(Default)]
struct Inner {
    lines: Mutex<(u64, HashMap<String, Line>)>,
    moved: Notify,
}

#[derive(Default, Clone)]
pub struct Gate(Arc<Inner>);

/// Held while an answer is written. Letting go gives the turn to the next one.
pub struct Turn {
    gate: Gate,
    app: String,
}

/// Leaves the line if the person stops waiting.
struct Place<'a> {
    gate: &'a Gate,
    app: &'a str,
    ticket: u64,
}

impl Drop for Place<'_> {
    fn drop(&mut self) {
        let mut l = self.gate.0.lines.lock().unwrap();
        if let Some(line) = l.1.get_mut(self.app) {
            line.waiting.retain(|(t, _)| *t != self.ticket);
        }
        drop(l);
        self.gate.0.moved.notify_waiters();
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        if let Some(line) = self.gate.0.lines.lock().unwrap().1.get_mut(&self.app) {
            line.active -= 1;
        }
        self.gate.0.moved.notify_waiters();
    }
}

impl Gate {
    pub fn someone_waits(&self, app: &str) -> bool {
        self.0.lines.lock().unwrap().1.get(app).is_some_and(|l| !l.waiting.is_empty())
    }

    /// `waiting` is called once if the turn does not come at once.
    pub async fn enter(&self, app: &str, model: &str, at_once: usize, later: bool, waiting: impl FnOnce()) -> Turn {
        let ticket = {
            let mut l = self.0.lines.lock().unwrap();
            l.0 += 1;
            let t = l.0;
            let line = &mut l.1.entry(app.into()).or_default().waiting;
            let place = if later { line.len() } else { line.iter().position(|(_, later)| *later).unwrap_or(line.len()) };
            line.insert(place, (t, later));
            t
        };
        let _place = Place { gate: self, app, ticket };
        let mut waiting = Some(waiting);
        loop {
            // listen before looking, so a turn given up in between is not missed
            let moved = self.0.moved.notified();
            tokio::pin!(moved);
            moved.as_mut().enable();
            {
                let mut l = self.0.lines.lock().unwrap();
                let line = l.1.entry(app.into()).or_default();
                let room = line.active == 0 || (line.active < at_once && line.model == model);
                if room && line.waiting.front().is_some_and(|(t, _)| *t == ticket) {
                    line.active += 1;
                    line.model = model.into();
                    return Turn { gate: self.clone(), app: app.into() };
                }
            }
            if let Some(tell) = waiting.take() {
                tell();
            }
            moved.await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use tokio::time::timeout;

    const SOON: Duration = Duration::from_millis(50);

    #[tokio::test]
    async fn one_at_a_time_in_order() {
        let g = Gate::default();
        let first = g.enter("a", "m", 1, false, || panic!("no need to wait")).await;
        let (g2, g3) = (g.clone(), g.clone());
        let second = tokio::spawn(async move { g2.enter("a", "m", 1, false, || {}).await });
        tokio::time::sleep(SOON).await;
        let third = tokio::spawn(async move { g3.enter("a", "m", 1, false, || {}).await });
        tokio::time::sleep(SOON).await;
        assert!(!second.is_finished());
        drop(first);
        let second = timeout(SOON, second).await.unwrap().unwrap();
        assert!(!third.is_finished());
        drop(second);
        timeout(SOON, third).await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn threads_let_the_person_go_first() {
        let g = Gate::default();
        let first = g.enter("a", "m", 1, true, || {}).await;
        let line = |later| {
            let g = g.clone();
            tokio::spawn(async move { g.enter("a", "m", 1, later, || {}).await })
        };
        let thread = line(true);
        tokio::time::sleep(SOON).await;
        let person = line(false);
        tokio::time::sleep(SOON).await;
        drop(first);
        let person = timeout(SOON, person).await.unwrap().unwrap();
        assert!(!thread.is_finished());
        drop(person);
        timeout(SOON, thread).await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn apps_do_not_block_each_other_but_models_do() {
        let g = Gate::default();
        let _a = g.enter("a", "m", 4, false, || {}).await;
        timeout(SOON, g.enter("b", "m", 1, false, || {})).await.unwrap();
        timeout(SOON, g.enter("a", "m", 4, false, || {})).await.unwrap();
        assert!(timeout(SOON, g.enter("a", "other", 4, false, || {})).await.is_err());
        // giving up must not leave a ghost at the front of the line
        timeout(SOON, g.enter("a", "m", 4, false, || {})).await.unwrap();
    }
}

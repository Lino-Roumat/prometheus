//! Turns at a model app. Most graphics cards can hold one model, writing one answer, so a second
//! answer waits for the first. First come, first served, but work in threads lets what the person asked go first,
//! and keeps the order it was given out in.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;

#[derive(Default)]
struct Line {
    /// Each with its number when it is work in a thread.
    waiting: VecDeque<(u64, Option<i64>)>,
    active: usize,
    /// Chats that gave out work and are about to come back, each with its own number when it is a thread. Work
    /// that was given later waits for them.
    held: Vec<Option<i64>>,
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

/// Keeps work in threads from starting, so that the chat it came from can end its answer first.
pub struct Hold {
    gate: Gate,
    app: String,
    job: Option<i64>,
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

impl Drop for Hold {
    fn drop(&mut self) {
        if let Some(line) = self.gate.0.lines.lock().unwrap().1.get_mut(&self.app) {
            if let Some(at) = line.held.iter().position(|h| *h == self.job) {
                line.held.remove(at);
            }
        }
        self.gate.0.moved.notify_waiters();
    }
}

impl Gate {
    /// `job` is the number of the chat that holds, when it is a thread at work.
    pub fn hold(&self, app: &str, job: Option<i64>) -> Hold {
        self.0.lines.lock().unwrap().1.entry(app.into()).or_default().held.push(job);
        Hold { gate: self.clone(), app: app.into(), job }
    }

    pub fn someone_waits(&self, app: &str) -> bool {
        self.0.lines.lock().unwrap().1.get(app).is_some_and(|l| !l.waiting.is_empty())
    }

    /// `job` is the number of work in a thread. `waiting` is called once if the turn does not come at once.
    pub async fn enter(&self, app: &str, model: &str, at_once: usize, job: Option<i64>, waiting: impl FnOnce()) -> Turn {
        let ticket = {
            let mut l = self.0.lines.lock().unwrap();
            l.0 += 1;
            let t = l.0;
            let line = &mut l.1.entry(app.into()).or_default().waiting;
            let place = line.iter().position(|(_, other)| other.is_some_and(|o| job.is_none_or(|j| j < o))).unwrap_or(line.len());
            line.insert(place, (t, job));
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
                let held = job.is_some_and(|j| line.held.iter().any(|h| h.is_none_or(|h| j > h)));
                if room && !held && line.waiting.front().is_some_and(|(t, _)| *t == ticket) {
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
        let first = g.enter("a", "m", 1, None, || panic!("no need to wait")).await;
        let (g2, g3) = (g.clone(), g.clone());
        let second = tokio::spawn(async move { g2.enter("a", "m", 1, None, || {}).await });
        tokio::time::sleep(SOON).await;
        let third = tokio::spawn(async move { g3.enter("a", "m", 1, None, || {}).await });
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
        let first = g.enter("a", "m", 1, Some(1), || {}).await;
        let line = |job| {
            let g = g.clone();
            tokio::spawn(async move { g.enter("a", "m", 1, job, || {}).await })
        };
        let third = line(Some(3));
        tokio::time::sleep(SOON).await;
        let second = line(Some(2));
        let person = line(None);
        tokio::time::sleep(SOON).await;
        drop(first);
        let person = timeout(SOON, person).await.unwrap().unwrap();
        assert!(!second.is_finished());
        drop(person);
        let second = timeout(SOON, second).await.unwrap().unwrap();
        assert!(!third.is_finished());
        drop(second);
        timeout(SOON, third).await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn threads_wait_for_the_chat_they_come_from() {
        let g = Gate::default();
        let hold = g.hold("a", None);
        let line = |job| {
            let g = g.clone();
            tokio::spawn(async move { g.enter("a", "m", 1, job, || {}).await })
        };
        let thread = line(Some(1));
        tokio::time::sleep(SOON).await;
        assert!(!thread.is_finished());
        let main = timeout(SOON, line(None)).await.unwrap().unwrap();
        drop(hold);
        tokio::time::sleep(SOON).await;
        assert!(!thread.is_finished());
        drop(main);
        timeout(SOON, thread).await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn a_thread_that_gives_out_work_is_not_held_by_itself() {
        let g = Gate::default();
        let hold = g.hold("a", Some(2));
        let line = |job| {
            let g = g.clone();
            tokio::spawn(async move { g.enter("a", "m", 1, job, || {}).await })
        };
        let below = line(Some(3));
        tokio::time::sleep(SOON).await;
        assert!(!below.is_finished());
        drop(timeout(SOON, line(Some(2))).await.unwrap().unwrap());
        drop(hold);
        timeout(SOON, below).await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn apps_do_not_block_each_other_but_models_do() {
        let g = Gate::default();
        let _a = g.enter("a", "m", 4, None, || {}).await;
        timeout(SOON, g.enter("b", "m", 1, None, || {})).await.unwrap();
        timeout(SOON, g.enter("a", "m", 4, None, || {})).await.unwrap();
        assert!(timeout(SOON, g.enter("a", "other", 4, None, || {})).await.is_err());
        // giving up must not leave a ghost at the front of the line
        timeout(SOON, g.enter("a", "m", 4, None, || {})).await.unwrap();
    }
}

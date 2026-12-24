//! What models are told about threads. Try any change to these words on a real small model as well.

use super::stays_here;
use crate::chat::cut;
use crate::problem::Result;
use crate::store::{Chat, Message, State, Store};
use crate::web;
use regex::Regex;
use std::sync::LazyLock;

/// For a thread that was given a job.
const JOB: &str = "This chat is a thread: it does one job of a larger piece of work in the project. The job was written by another chat of the project, and your last answer goes back there as the result, so it must hold everything on its own, in about one page unless the job needs more. Nobody is there to answer questions: when something is left open, choose what fits best and say in one line what you chose. Do only this job. Other threads do the other parts.";

const TOGETHER: &str = "Now answer what I asked for before, with these results brought together. Don't repeat all of it, because I can open each thread: give me the whole picture, the decisions that matter, and where the parts don't fit each other. End with what you suggest to do next.";

/// The same for a thread that shared out the job it was given itself.
const ON: &str = "Now finish the job this thread was given, with these results brought together. Only this answer goes back to the chat that gave you the job, and nobody there reads your threads, so it must hold everything that matters from them, in about one page unless the job needs more. Where the parts don't fit each other, choose what fits best and say so in one line.";

/// How much of a result stays in the conversation once it was dealt with, in letters.
pub const OLDER: usize = 1000;

/// The threads a model is told of, newest last. More would cost every question too much.
pub const LISTED: usize = 30;

static CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?ms)^(```|~~~)([^\n]*)\n(.*?)^(?:```|~~~)[ \t]*$").unwrap());
static MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\[【](\d{1,3}(?:\s*,\s*\d{1,3})*)[\]】]").unwrap());

/// The last answer of a chat, for another chat: the numbers of its sources mean nothing there, so they become
/// links. When it is too long, the files in it go first.
pub fn result(chat: &[Message], letters: usize) -> String {
    let mut known = vec![];
    for m in chat {
        web::under(&m.steps, &m.body, &mut known);
    }
    let body = chat.last().map(|m| m.body.trim()).unwrap_or_default();
    let linked = MARK.replace_all(body, |c: &regex::Captures| {
        let found: Option<Vec<String>> = c[1].split(',').map(|n| known.iter().find(|s| s.n.to_string() == n.trim()).map(|s| format!("([{}]({}))", s.title, s.url))).collect();
        found.map_or_else(|| c[0].to_string(), |f| f.join(" "))
    });
    if linked.chars().count() <= letters {
        return linked.into();
    }
    let folded = CODE.replace_all(&linked, |c: &regex::Captures| match c[3].lines().count() {
        0..=8 => c[0].to_string(),
        n => format!("[{} of {n} lines, to be seen in the thread]", if c[2].trim().is_empty() { "a file" } else { c[2].trim() }),
    });
    cut(&folded, letters)
}

/// What comes before a job. Small models write a job as a story now and then, and not as something to do, so the
/// thread also hears it from the person. Or they give every thread the whole of it, so it also hears its name.
pub fn job(name: &str, said: &[String]) -> String {
    let said: String = said.iter().map(|s| format!("<said>\n{s}\n</said>\n")).collect();
    let said = if said.is_empty() { said } else { format!("[What the person said before, so that you know what your job is a part of:]\n{said}\n") };
    format!("[{JOB}]\n\n{said}Your part of it is \"{name}\", and only this one:\n")
}

/// How far each thread is, for the main chat. Another chat only hears of its own.
pub fn list(store: &Store, chat: &Chat, cloud: bool) -> Result<String> {
    let mut all = store.threads(chat.project_id.as_deref().unwrap_or_default(), &chat.id, cloud)?;
    if !chat.main {
        let own = store.given(&chat.id, false)?;
        all.retain(|c| own.iter().any(|o| o.id == c.id));
    }
    if all.is_empty() {
        return Ok(String::new());
    }
    let lines: Vec<String> = all[all.len().saturating_sub(LISTED)..]
        .iter()
        .map(|c| {
            let now = match c.last {
                _ if c.waits => "working",
                Some(State::Waiting | State::Running) => "working",
                Some(State::Done) => "done",
                _ => "not finished",
            };
            format!("\"{}\" ({now})", c.title)
        })
        .collect();
    let whose = if chat.main { "of this project" } else { "you started" };
    Ok(format!("[The threads {whose} now: {}]\n\n", lines.join(", ")))
}

/// The results that come with a question. `room` is for all of them together, in letters, and `job` is set when
/// they are for a job the chat was given itself.
pub fn brought(store: &Store, m: &Message, cloud: bool, room: usize, job: bool) -> Result<String> {
    let done = m.brings.iter().filter(|b| b.answer.is_some()).count().max(1);
    let mut out = String::from("[What the threads you started came back with:]\n\n");
    for b in &m.brings {
        // none when the thread was deleted since
        let answer = b.answer.as_ref().and_then(|id| store.message(id).ok());
        let said = match answer {
            None if b.answer.is_some() => "(This thread was deleted.)".into(),
            None => "(This one did not finish. The person can go on with it.)".into(),
            Some(a) if stays_here(&a, cloud) => "(This was written by a model on the person's PC, and you run online, so you may not read it.)".into(),
            Some(a) => {
                let mut chat = store.messages_before(&a.id)?;
                chat.push(a);
                result(&chat, (room / done).max(600))
            }
        };
        out.push_str(&format!("<thread name=\"{}\">\n{said}\n</thread>\n\n", b.name));
    }
    if m.body.trim().is_empty() {
        out.push_str(if job { ON } else { TOGETHER });
    }
    Ok(out)
}

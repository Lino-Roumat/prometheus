//! Work that is shared out inside a project. Its main chat gives jobs to threads, each a chat of its own with
//! a memory of its own, and what they find comes back to it. The person sees the list before anything starts.
//! - `give.rs`: the tool that shares work out.
//! - `read.rs`: the tool that reads another thread.
//! - `bring.rs`: results on their way back, and stopping or going on.
//! - `told.rs`: what models are told of all this.

mod bring;
mod give;
mod read;
pub(crate) mod told;

use crate::chat::Answers;
use crate::models::{Model, Place};
use crate::problem::Result;
use crate::store::{Chat, Message, Store};
use crate::tools::Tools;
use std::sync::Arc;

/// What a model may use of the other chats in the project.
pub(crate) fn offered(all: &Answers, chat: &Chat, model: &Model, effort: &str) -> Result<Tools> {
    let Some(project) = chat.project_id.as_ref().filter(|_| model.tools) else { return Ok(vec![]) };
    let cloud = model.place == Place::Cloud;
    let mut out: Tools = vec![];
    if chat.main {
        out.push(Arc::new(give::Give { all: all.clone(), chat: chat.clone(), model: model.clone(), effort: effort.into() }));
    } else if all.store.main_chat(project)?.is_none() {
        return Ok(out);
    }
    let others = all.store.threads(project, &chat.id, cloud)?;
    if !others.is_empty() {
        out.push(Arc::new(read::Read { all: all.clone(), project: project.clone(), chat: chat.id.clone(), cloud, names: others.into_iter().map(|c| c.title).collect() }));
    }
    Ok(out)
}

/// What a local model wrote goes to a cloud model only when the person takes it there.
fn stays_here(m: &Message, cloud: bool) -> bool {
    cloud && m.place == Some(Place::Local)
}

/// The thread a model means by a name, which it may have shortened.
fn by_name(store: &Store, project: &str, but: &str, cloud: bool, name: &str) -> Result<Option<Chat>> {
    let plain = |t: &str| t.trim().trim_matches(['"', '“', '”', '…']).to_lowercase();
    let wanted = plain(name);
    if wanted.is_empty() {
        return Ok(None);
    }
    // the newest one, when two have the same name
    let all = store.threads(project, but, cloud)?;
    let exact = all.iter().rev().find(|c| plain(&c.title) == wanted);
    let near = || Some(all.iter().filter(|c| plain(&c.title).contains(&wanted) || wanted.contains(&plain(&c.title))).collect::<Vec<_>>()).filter(|n| n.len() == 1).map(|n| n[0]);
    Ok(exact.or_else(near).cloned())
}

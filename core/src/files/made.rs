//! What models made in the other conversations of a project. For a model these are files like the others, so it
//! opens and changes them with the same tools. A change is a new version of the same creation, wherever it was made.
//! Only a screen can find creations in answers (`src/panel/find.ts`), so it is asked for them.

use super::{Changed, Shelf};
use crate::agent::look::number;
use crate::agent::text::part;
use crate::chat::{parts::file_block, tokens, Answers};
use crate::events::Event;
use crate::inside::creations::{Creation, PATIENCE, SHORT};
use crate::inside::Back;
use crate::models::{Model, Place};
use crate::problem::Result;
use crate::store::{Act, Chat, Copy, Store};
use crate::tools::{At, Outcome};
use serde_json::{json, Value};

/// The newest ones, by name. More would cost every question too much.
const LISTED: usize = 40;

pub(super) const MADE: &str = "What was made in the other conversations of this project is among these files. When the work is about one of them, such as a page, open it with show_project_file first and change it there. Never make it again from memory.";

/// Those the model may know of. The creations of this chat stand in its own words, unless another chat changed them.
pub(super) async fn in_others(all: &Answers, chat: &Chat, project: &str, cloud: bool) -> Result<Vec<Creation>> {
    if !all.store.others_made(project, &chat.id)? {
        return Ok(vec![]);
    }
    let ask = |ask| Event::Creations { ask, project_id: Some(project.into()), whole: None };
    let mut out = vec![];
    for c in all.creations.ask(&all.tell, SHORT, ask).await.unwrap_or_default() {
        if out.len() < LISTED && !c.archived && (c.chat_id != chat.id || c.shared) && !(cloud && all.store.made_locally(&c.id)?) {
            out.push(c);
        }
    }
    Ok(out)
}

/// What a model has to know before it goes on with something of this chat that was changed in another one.
/// `room` is for all of it together, in tokens.
pub(crate) fn news(store: &Store, chat: &str, model: &Model, tools: bool, room: u64) -> Result<String> {
    let mut all = store.changed_elsewhere(chat)?;
    all.retain(|(_, local)| model.place == Place::Local || !local);
    if all.is_empty() {
        return Ok(String::new());
    }
    let names = all.iter().map(|(v, _)| format!("\"{}\"", v.name)).collect::<Vec<_>>().join(", ");
    if tools {
        return Ok(format!("[Changed in another conversation of this project since you wrote it: {names}. What you wrote above is old. Before you change it, open it with show_project_file, and then use change_project_file.]\n\n"));
    }
    let now: String = all.iter().map(|(v, _)| file_block(&v.name, &v.content)).collect();
    let now = if tokens(&now) > room { String::new() } else { format!(" This is what it says now:\n\n{}", now.trim_end()) };
    Ok(format!("[Changed in another conversation of this project since you wrote it: {names}.{now}]\n\n"))
}

impl Shelf {
    /// What it says now. `Err` is for the model.
    async fn whole(&self, c: &Creation) -> std::result::Result<Copy, String> {
        let ask = |ask| Event::Creations { ask, project_id: Some(self.project.clone()), whole: Some(c.id.clone()) };
        let all = self.all.creations.ask(&self.all.tell, PATIENCE, ask).await.ok_or_else(|| format!("{} could not be read just now. Say so.", c.name))?;
        let gone = || format!("{} is not there any more.", c.name);
        let now = all.into_iter().find(|o| o.id == c.id).ok_or_else(gone)?;
        // a model on this PC may have changed it since the answer began
        if !self.local && self.all.store.made_locally(&c.id).unwrap_or(true) {
            return Err(gone());
        }
        Ok(Copy { id: now.id, name: now.name, kind: now.what, language: now.language, content: now.content.ok_or_else(gone)?.replace("\r\n", "\n") })
    }

    /// Keeps a version with the answer, and lets the screens know.
    fn keep(&self, c: &Copy, act: Act, at: &At<'_>) -> std::result::Result<String, String> {
        let broke = |p: crate::problem::Problem| format!("This did not work ({}). Tell the person.", p.code);
        let file = self.all.store.bring(at.message_id, c, act, self.local).map_err(broke)?;
        let home = self.all.store.home_of(&c.id).map_err(broke)?;
        (self.all.tell)(Event::Versions { chats: [Some(at.chat_id.to_string()), home].into_iter().flatten().collect() });
        Ok(file)
    }

    pub(super) async fn show_made(&self, c: &Creation, inputs: &Value, at: &At<'_>) -> std::result::Result<Outcome, String> {
        let now = self.whole(c).await?;
        let file = self.keep(&now, Act::Brought, at)?;
        let name = &now.name;
        let read = part(name, &now.content, number(inputs, "from_line"), number(inputs, "from_char"), None, at.room).map_or(format!("{name} is empty."), |p| p.said);
        let said = format!("The person sees {name} now. This is what it says, for you. Don't repeat it. To change it, call change_project_file or add_to_project_file.\n\n{read}");
        Ok(Outcome::done(said, shown(name, "show", &file)).later(format!("You opened {name}. Open it again before you change it.")))
    }

    pub(super) async fn rewrite_made(&self, c: &Creation, at: &At<'_>, how: impl FnOnce(&str) -> std::result::Result<(String, usize), String> + Send) -> std::result::Result<Outcome, String> {
        let _one = self.all.making.lock().await;
        let before = self.whole(c).await?;
        let name = before.name.clone();
        let (now, times) = how(&before.content)?;
        if now == before.content {
            let mut shown = shown(&name, "change", &self.keep(&before, Act::Brought, at)?);
            shown["same"] = json!(true);
            return Ok(Outcome::done(format!("{name} already says exactly this."), shown));
        }
        let changed = Changed::new(&before.content, &now, times);
        let version = self.keep(&Copy { content: now, ..before }, Act::Changed, at)?;
        let mut shown = shown(&name, "change", &version);
        let said = changed.said(&name, &mut shown);
        Ok(Outcome::done(said, Back::Version { version }.into(shown)))
    }
}

/// What the screen needs for its card.
fn shown(name: &str, did: &str, version: &str) -> Value {
    json!({ "did": did, "version": version, "name": name })
}

//! What a model can do with the files of a project, which are kept in Prometheus and not in the project's folder:
//! - `show.rs`: puts one in front of the person, and reads it.
//! - `add.rs` and `change.rs`: add to one, or change it. It is saved at once, and the person can take it back.
//! - `made.rs`: the same for what models made in other conversations of the project. For a model that is a file too.
//!
//! What a file said before is in `store/versions.rs`. New ones are made with `inside/add.rs`.

mod add;
mod change;
mod made;
mod show;

pub(crate) use made::news;

use crate::agent::text::difference;
use crate::chat::Answers;
use crate::events::Event;
use crate::inside::creations::Creation;
use crate::inside::names::{fitting, listed};
use crate::inside::Back;
use crate::models::{Model, Place};
use crate::problem::Result;
use crate::store::{Chat, FileInfo, StoredFile, ZIP};
use crate::tools::{At, Outcome, Tools};
use serde_json::{json, Value};
use std::sync::Arc;

/// Said once for all of them. Try any change on a real small model, on plain questions too.
const HINT: &str = "The person can't see the project's files in this conversation until you show one. When they want to see one, call show_project_file instead of writing out what is in it. When they want one changed, call add_to_project_file for something new in it, or change_project_file: that saves it, and they see it. Change only the file they mean, and leave the rest of it as it is. Don't write the changed file, or the changes, into your answer. Say in one short sentence what you did.";

/// Said when another answer changed the same file at the same moment.
const AGAIN: &str = "The file was changed by somebody else just now, so nothing was done. Look at it with show_project_file, and try again.";

struct Shelf {
    all: Answers,
    project: String,
    /// What models made in the other conversations, when the answer began.
    made: Vec<Creation>,
    /// The model runs on this PC.
    local: bool,
}

/// What a model means by a name.
enum Found {
    File(Box<StoredFile>),
    Made(Creation),
}

/// Also for work in a thread: every change has a way back.
pub(crate) async fn offered(all: &Answers, chat: &Chat, model: &Model) -> Result<Tools> {
    let Some(project) = chat.project_id.as_ref().filter(|_| model.tools).map(|id| all.store.project(id)).transpose()? else { return Ok(vec![]) };
    let made = made::in_others(all, chat, &project.id, model.place == Place::Cloud).await?;
    if project.files.is_empty() && made.is_empty() {
        return Ok(vec![]);
    }
    let me = Arc::new(Shelf { all: all.clone(), project: project.id, made, local: model.place == Place::Local });
    Ok(vec![Arc::new(show::Show(me.clone())), Arc::new(add::Add(me.clone())), Arc::new(change::Change(me))])
}

impl Shelf {
    /// The id and the name of everything there is, the files first.
    fn there(&self) -> Vec<(String, String)> {
        let files = self.all.store.project(&self.project).map(|p| p.files).unwrap_or_default();
        files.into_iter().map(|f| (f.id, f.name)).chain(self.made.iter().map(|c| (c.id.clone(), c.name.clone()))).collect()
    }

    fn names(&self) -> Vec<String> {
        listed(&self.there(), |(id, name)| (id, name))
    }

    /// How the model is told which file it can say.
    fn which(&self) -> Value {
        json!({ "type": "string", "enum": self.names() })
    }

    /// The file a model means. `Err` is what it is told.
    fn find(&self, inputs: &Value) -> std::result::Result<Found, String> {
        let said = ["name", "file", "path"].iter().find_map(|n| inputs[*n].as_str()).unwrap_or("").trim();
        let all = self.there();
        let names = || self.names().join(", ");
        let mut fits = fitting(&all, said, |(id, name)| (id, name));
        if fits.is_empty() {
            // "the roadmap" is roadmap.html
            let stems: Vec<_> = all.iter().map(|(id, name)| (id.clone(), name.rsplit_once('.').map_or(name.clone(), |(stem, _)| stem.into()))).collect();
            fits = fitting(&stems, said, |(id, stem)| (id, stem));
        }
        let (id, _) = match fits[..] {
            _ if said.is_empty() && all.len() != 1 => return Err(format!("Give the name of the file. There are: {}.", names())),
            _ if all.len() == 1 && said.is_empty() => &all[0],
            [n] => &all[n],
            [] => return Err(format!("The project has no file called \"{said}\". There are: {}.", names())),
            _ => return Err(format!("Several files fit \"{said}\". Give one of these names exactly: {}.", names())),
        };
        if let Some(c) = self.made.iter().find(|c| c.id == *id) {
            return Ok(Found::Made(c.clone()));
        }
        self.all.store.file(id).map(|f| Found::File(Box::new(f))).map_err(|_| format!("{said} is not there any more."))
    }

    /// Saves a file as `how` makes it from its words, with a way back. `how` says in how many places it changed something.
    async fn rewrite(&self, inputs: &Value, at: &At<'_>, how: impl FnOnce(&str) -> std::result::Result<(String, usize), String> + Send) -> std::result::Result<Outcome, String> {
        match self.find(inputs)? {
            Found::File(file) => self.rewrite_file(&file, at, how),
            Found::Made(c) => self.rewrite_made(&c, at, how).await,
        }
    }

    fn rewrite_file(&self, file: &StoredFile, at: &At<'_>, how: impl FnOnce(&str) -> std::result::Result<(String, usize), String>) -> std::result::Result<Outcome, String> {
        let before = words(file)?;
        let name = &file.info.name;
        let (now, times) = how(&before)?;
        let mut shown = shown(&file.info, "change");
        if now == before {
            shown["same"] = json!(true);
            return Ok(Outcome::done(format!("{name} already says exactly this."), shown));
        }
        let how = Changed::new(&before, &now, times);
        // what came with Windows line ends keeps them
        let was = file.text.as_deref().unwrap_or_default();
        let new = if was.contains("\r\n") { now.replace('\n', "\r\n") } else { now };
        let version = self.all.store.rewrite_file(&file.info.id, was, &new, at.message_id).map_err(|p| format!("This did not work ({}). Tell the person.", p.code))?.ok_or(AGAIN)?;
        self.tell();
        let said = how.said(name, &mut shown);
        Ok(Outcome::done(said, Back::File { file: file.info.id.clone(), version }.into(shown)))
    }

    /// The screens hear that a file says something else now.
    fn tell(&self) {
        if let Ok(project) = self.all.store.project(&self.project) {
            (self.all.tell)(Event::Project { project });
        }
    }

    /// Whether the model was given all the words of the files with the question, and this one still says the same.
    fn known(&self, answer: &str, file: &FileInfo) -> bool {
        self.all.store.message(answer).is_ok_and(|m| m.files_left.is_none_or(|l| l.partial == 0) && file.changed_at.is_none_or(|at| at < m.created_at))
    }
}

/// What became different in a file.
struct Changed {
    diff: String,
    added: usize,
    removed: usize,
    times: usize,
}

impl Changed {
    fn new(before: &str, now: &str, times: usize) -> Changed {
        // or the last line counts as changed when another one comes after it
        let ended = |t: &str| format!("{}\n", t.trim_end_matches('\n'));
        let (diff, added, removed) = difference(&ended(before), &ended(now));
        Changed { diff, added, removed, times }
    }

    /// Puts it into what the step shows, and tells the model.
    fn said(&self, name: &str, shown: &mut Value) -> String {
        let Changed { diff, added, removed, times } = self;
        (shown["added"], shown["removed"], shown["diff"]) = (json!(added), json!(removed), json!(diff));
        let there = if *times > 1 { format!(" It was there {times} times.") } else { String::new() };
        format!("{name} is changed and saved: {added} lines added, {removed} removed.{there} The person sees it now.")
    }
}

/// What the screen needs for the card of a file.
fn shown(file: &FileInfo, did: &str) -> Value {
    json!({ "did": did, "file": file.id, "name": file.name })
}

/// Its words, with "\n" at the line ends. `Err` says why there are none to change.
fn words(file: &StoredFile) -> std::result::Result<String, String> {
    let name = &file.info.name;
    match &file.text {
        _ if file.mime == ZIP => Err(format!("{name} is a zip with files in it, so it can't be changed.")),
        Some(_) if file.mime == "application/pdf" => Err(format!("{name} is a PDF, so it can't be changed. You can make a new file with the changed words instead, if the person wants that.")),
        Some(words) => Ok(words.replace("\r\n", "\n")),
        None => Err(format!("{name} is a picture, so it can't be changed.")),
    }
}

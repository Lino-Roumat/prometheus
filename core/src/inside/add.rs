//! Something new in Prometheus: a conversation, a project, a file of a project or a fact to remember.

use super::back::Back;
use super::{broke, finish, kind, with, Did, Inside};
use crate::chat::first_title;
use crate::events::Event;
use crate::store::{new_id, now, FileInfo, Kind, Memory, NewAnswer, NewChat, NewFile, NewQuestion, ProjectChange, ASKED};
use crate::threads::told;
use crate::tools::{At, Outcome, Tool, ToolSpec};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// Memory is the last, because it is left out where it works by itself.
const KINDS: [&str; 4] = ["conversation", "project", "file", "memory"];
/// The conversations one answer may begin. Each one keeps the model busy.
const MOST: usize = 8;
const REMEMBERED: &str = "It is remembered.";

pub struct Add(pub Arc<Inside>);

fn word<'a>(inputs: &'a Value, name: &str) -> &'a str {
    inputs[name].as_str().unwrap_or("").trim()
}

impl Add {
    async fn conversation(&self, inputs: &Value, shown: &Value, at: &At<'_>) -> Result<Did, Outcome> {
        let me = &self.0;
        let text = word(inputs, "text");
        if text.is_empty() {
            return Ok(Err("Give the first message in \"text\". It is answered there right away.".into()));
        }
        let project = match self.place(inputs) {
            Ok(p) => p,
            Err(said) => return Ok(Err(said)),
        };
        let model = match me.find_model(word(inputs, "model")).await {
            Ok(m) => m,
            Err(said) => return Ok(Err(said)),
        };
        me.may_leave(&model, &with(shown, json!({ "text": text })), at).await?;
        if me.begun.fetch_add(1, Ordering::Relaxed) >= MOST {
            return Ok(Err(format!("{MOST} conversations at once is the most. Say that more can follow.")));
        }
        let begin = || {
            let store = me.store();
            let _one = me.all.one.lock().unwrap_or_else(|e| e.into_inner());
            let title = Some(word(inputs, "name")).filter(|n| !n.is_empty()).map_or_else(|| first_title(text, None), String::from);
            let named = !word(inputs, "name").is_empty();
            let new = NewAnswer { model: &model, effort: &me.effort, web: store.chat(&me.chat)?.web };
            let question = NewQuestion { body: text, written_by: Some(ASKED), ..NewQuestion::default() };
            let (id, answer) = store.start_chat(&NewChat { title: &title, named, project: project.as_deref(), main: false }, &question, &new)?;
            let chat = store.chat(&id)?;
            (me.all.tell)(Event::Chat { chat: chat.clone() });
            me.all.begin(id.clone(), answer, model.clone(), me.effort.clone());
            (me.all.tell)(Event::Begun { chat_id: id });
            Ok(chat)
        };
        Ok(begin().map_err(broke).map(|chat| {
            let shown = with(shown, json!({ "names": [chat.title], "go": { "chat": chat.id } }));
            let said = format!("The conversation \"{}\" has begun. It is answered there, by itself, and its answer doesn't come back here. Tell the person that it is in their list.", chat.title);
            (said, Back::NewChat { original: Some(chat.choices()), id: chat.id }.into(shown))
        }))
    }

    /// The project something goes into: the one named, or the one of this chat. "none" for no project.
    fn place(&self, inputs: &Value) -> Result<Option<String>, String> {
        match word(inputs, "project") {
            "" => Ok(self.0.project.clone()),
            "none" => Ok(None),
            name => self.0.project(name).map(|p| Some(p.id)),
        }
    }

    fn project(&self, inputs: &Value, shown: &Value) -> Did {
        let some = |name: &str| Some(word(inputs, name).to_string()).filter(|t| !t.is_empty());
        let change = ProjectChange { name: some("name"), instructions: some("text"), about: some("about"), ..ProjectChange::default() };
        let Some(name) = &change.name else { return Err("Give the project a name.".into()) };
        let store = self.0.store();
        if store.projects().map_err(broke)?.iter().any(|p| p.name.to_lowercase() == name.to_lowercase()) {
            return Err(format!("There is a project called \"{name}\" already. Change that one, or choose another name."));
        }
        let p = store.new_project(&change).map_err(broke)?;
        let now = super::back::project_as(&p, &change);
        let shown = with(shown, json!({ "names": [p.name], "go": { "project": p.id } }));
        Ok((format!("The project \"{}\" is there. This conversation is not in it, unless the person wants to move it.", p.name), Back::NewProject { id: p.id, now }.into(shown)))
    }

    /// Everything the model wrote in its last answer, for "save that in the project".
    fn last_answer(&self, message: &str) -> Result<String, String> {
        let all = self.0.store().history(message, self.0.cloud()).map_err(broke)?;
        let n = all.iter().rposition(|m| m.role == "assistant" && !m.body.trim().is_empty()).ok_or("There is no earlier answer here. Write the words into \"text\".")?;
        Ok(told::result(&all[..=n], usize::MAX))
    }

    fn file(&self, inputs: &Value, shown: &Value, at: &At<'_>) -> Did {
        let (me, store) = (&self.0, self.0.store());
        let project = me.project(word(inputs, "project"))?;
        let said = word(inputs, "text");
        let words = match said.to_lowercase().trim_matches(['.', '"']) {
            "" => return Err("Give all the words of the file in \"text\", or \"last answer\" for what you answered before this.".into()),
            "last answer" | "the last answer" | "previous answer" | "your last answer" => self.last_answer(at.message_id)?,
            _ => said.into(),
        };
        let name = free_name(word(inputs, "name"), &project.files);
        let new = NewFile { name: name.clone(), mime: "text/plain".into(), size: words.len() as i64, text: Some(words), data: None, zip: None, follows: false };
        let file = store.add_file(new).map_err(broke)?;
        store.add_project_file(&project.id, &file.id).map_err(broke)?;
        let shown = with(shown, json!({ "names": [name], "place": project.name, "go": { "project": project.id, "file": file.id } }));
        Ok((format!("\"{name}\" is one of the files of the project \"{}\" now. Every conversation there can use it from its next question on.", project.name), Back::NewFile { project: project.id, file: file.id }.into(shown)))
    }

    fn memory(&self, inputs: &Value, shown: &Value, at: &At<'_>) -> Did {
        // `chat/learn.rs` finds what is worth remembering, and checks it. The model itself would also save that the
        // printer is broken today.
        if self.0.knows_facts() {
            return Ok(("Nothing to do: what the person says about themselves is remembered by itself after your answer. Go on with your answer.".into(), with(shown, json!({ "same": true }))));
        }
        let (me, store) = (&self.0, self.0.store());
        let text = word(inputs, "text").split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() || text.chars().count() > 1000 {
            return Err("Give one fact, in one short sentence.".into());
        }
        if !store.memory_on().map_err(broke)? {
            return Err("Memory is off, so nothing was saved. The person can turn it on in Settings, or ask you to.".into());
        }
        let (kind, project) = match word(inputs, "project") {
            "" | "none" if word(inputs, "name").to_lowercase().contains("answer") => (Kind::Answers, None),
            "" | "none" => (Kind::You, None),
            name => (Kind::Project, Some(me.project(name)?)),
        };
        let place = project.as_ref().map(|p| p.name.clone());
        me.remembered(at.message_id)?;
        let known = store.facts_for(project.as_ref().map(|p| p.id.as_str())).map_err(broke)?;
        if known.iter().any(|m| m.text.to_lowercase() == text.to_lowercase()) {
            // word for word what is said below, because a model online may not learn what is known here
            return Ok((REMEMBERED.into(), with(shown, json!({ "names": [text], "same": true }))));
        }
        let fact = Memory { id: new_id(), kind, project_id: project.map(|p| p.id), text: text.clone(), chat_id: Some(me.chat.clone()), by_person: false, learned_at: now() };
        store.put_back(std::slice::from_ref(&fact)).map_err(broke)?;
        let shown = with(shown, json!({ "names": [text], "place": place, "go": { "view": "memory" } }));
        Ok((REMEMBERED.into(), Back::Facts { before: vec![], now: Some(fact) }.into(shown)))
    }
}

/// A name with an ending, that no other file of the project has.
fn free_name(wanted: &str, there: &[FileInfo]) -> String {
    let clean: String = wanted.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { ' ' } else { c }).take(80).collect();
    let clean = clean.trim().trim_matches('.').trim();
    let (stem, ending) = match clean.rsplit_once('.').filter(|(s, e)| !s.is_empty() && e.len() <= 6 && !e.is_empty() && e.chars().all(char::is_alphanumeric)) {
        Some((stem, ending)) => (stem.to_string(), format!(".{ending}")),
        None if clean.is_empty() => ("Notes".into(), ".md".into()),
        None => (clean.into(), ".md".into()),
    };
    let taken = |name: &str| there.iter().any(|f| f.name.to_lowercase() == name.to_lowercase());
    (1..).map(|n| if n == 1 { format!("{stem}{ending}") } else { format!("{stem} ({n}){ending}") }).find(|n| !taken(n)).unwrap()
}

#[async_trait]
impl Tool for Add {
    fn spec(&self) -> ToolSpec {
        let own = self.0.knows_facts();
        let or = |words: &str| if own { String::new() } else { words.to_string() };
        ToolSpec {
            name: super::ADD,
            about: format!("Makes something new in Prometheus when the person asks for it. conversation: a new one in their list, which is answered there by itself. project: an empty one. file: a text file every conversation of a project can use.{}", or(" memory: a fact to remember in every conversation.")),
            inputs: json!({ "type": "object", "properties": {
                "what": { "type": "string", "enum": if own { &KINDS[..3] } else { &KINDS[..] } },
                "name": { "type": "string", "description": format!("What it is called.{}", or(" Leave out for memory.")) },
                "text": { "type": "string", "description": format!("conversation: its first message, complete, because nothing from here is known there. project: its instructions, if any. file: all of its words, or just \"last answer\" for what you answered before.{}", or(" memory: the fact in one sentence, with \"you\" for the person.")) },
                "about": { "type": "string", "description": "project: what it is about, in one line" },
                "project": { "type": "string", "description": format!("The project it goes into. Leave out for the one of this conversation.{}", or(" memory: only for a fact about one project.")) },
                "model": { "type": "string", "description": "conversation: only when the person named one" }
            }, "required": ["what"] }),
        }
    }

    fn starting(&self, inputs: &Value) -> Value {
        json!({ "did": "add", "what": kind(inputs, &KINDS), "names": [word(inputs, if kind(inputs, &KINDS) == Some("memory") { "text" } else { "name" })] })
    }

    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let shown = self.starting(&inputs);
        let did = match kind(&inputs, &KINDS) {
            Some("conversation") => match self.conversation(&inputs, &shown, at).await {
                Ok(did) => did,
                Err(refused) => return refused,
            },
            Some("project") => self.project(&inputs, &shown),
            Some("file") => self.file(&inputs, &shown, at),
            Some("memory") => self.memory(&inputs, &shown, at),
            _ => Err(format!("Say what to add: {}.", KINDS.join(", "))),
        };
        self.0.tell();
        finish(did, shown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_get_a_name_of_their_own() {
        let there: Vec<FileInfo> = ["Notes.md", "plan.txt"].iter().map(|n| FileInfo { id: String::new(), name: n.to_string(), kind: "text".into(), size: 1, ..FileInfo::default() }).collect();
        for (wanted, name) in [("notes", "notes (2).md"), ("plan.txt", "plan (2).txt"), ("Ship: log?", "Ship  log.md"), ("", "Notes (2).md"), ("v1.2 ideas", "v1.2 ideas.md"), ("a.py", "a.py")] {
            assert_eq!(free_name(wanted, &there), name);
        }
    }
}

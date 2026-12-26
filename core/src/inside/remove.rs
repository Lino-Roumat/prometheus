//! Archiving and deleting. The person sees what it is about and decides, and can leave some of it out.

use super::back::{bring, Back};
use super::names::{all_of, mark, one_of, plain};
use super::{broke, finish, kind, with, Inside};
use crate::events::Event;
use crate::problem::Result;
use crate::store::{Chat, ChatChange, CreationMark, Memory, Project, ProjectChange};
use crate::tools::{At, Outcome, Tool, ToolSpec};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

const KINDS: [&str; 6] = ["conversation", "project", "creation", "file", "memory", "connector"];
/// The most in one list. More than this and nobody reads it.
const MOST: usize = 50;

pub struct Remove(pub Arc<Inside>);

#[derive(Clone, Copy, PartialEq)]
enum How {
    Archive,
    Delete,
    BringBack,
}

impl How {
    fn read(inputs: &Value) -> Option<How> {
        Some(match plain(inputs["how"].as_str().unwrap_or("")).replace(' ', "_").as_str() {
            "archive" => How::Archive,
            "delete" | "remove" | "disconnect" | "forget" => How::Delete,
            "bring_back" | "unarchive" | "restore" => How::BringBack,
            _ => return None,
        })
    }
    fn word(self) -> &'static str {
        match self {
            How::Archive => "archive",
            How::Delete => "delete",
            How::BringBack => "bring_back",
        }
    }
}

/// One line of the list the person sees.
struct Line {
    id: String,
    name: String,
    /// What helps to tell what it is.
    about: Value,
}

/// Small models write one name, a list, or a list as words.
fn names(inputs: &Value) -> Vec<String> {
    let said = if inputs["names"].is_null() { &inputs["name"] } else { &inputs["names"] };
    let read = said.as_str().and_then(|t| serde_json::from_str::<Value>(t).ok()).filter(Value::is_array);
    let all: Vec<String> = match read.as_ref().unwrap_or(said) {
        Value::Array(all) => all.iter().filter_map(|n| n.as_str().map(String::from)).collect(),
        Value::String(one) => vec![one.clone()],
        _ => vec![],
    };
    all.into_iter().filter(|n| !n.trim().is_empty()).collect()
}

impl Remove {
    /// Finds everything that was named. What isn't there is told to the model, and the rest goes on.
    async fn find(&self, what: &str, how: How, inputs: &Value) -> std::result::Result<(Vec<Line>, Vec<String>), String> {
        let me = &self.0;
        let wanted = names(inputs);
        let (mut found, mut wrong): (Vec<Line>, Vec<String>) = (vec![], vec![]);
        let mut add = |line: std::result::Result<Line, String>| match line {
            Ok(l) if found.iter().any(|f| f.id == l.id) => {}
            Ok(l) => found.push(l),
            Err(e) if wrong.contains(&e) => {}
            Err(e) => wrong.push(e),
        };
        match what {
            "conversation" => {
                let say = |c: Chat| {
                    if c.main { Err(format!("\"{}\" is the main conversation of a project, which stays with it.", c.title)) } else { Ok(Line { about: json!({ "at": c.updated_at }), id: c.id, name: c.title }) }
                };
                for n in &wanted {
                    match me.chat(n) {
                        Ok(c) => add(say(c)),
                        // the person chooses from the list, so all that fit go in
                        Err(e) => match all_of("conversation", &me.but_this(me.chats().map_err(broke)?.0, n), n, |c| (&c.id, &c.title)) {
                            Ok(several) => several.into_iter().filter(|c| how == How::Delete || c.archived == (how == How::BringBack)).for_each(|c| add(say(c.clone()))),
                            Err(_) => add(Err(e)),
                        },
                    }
                }
                if wanted.is_empty() {
                    return Err("Say which conversations. Look for their names first.".into());
                }
            }
            "project" => {
                let chats = me.store().chats().map_err(broke)?;
                let say = |p: Project| Line { about: json!({ "chats": chats.iter().filter(|c| c.project_id.as_ref() == Some(&p.id)).count(), "files": p.files.len() }), id: p.id, name: p.name };
                wanted.iter().for_each(|n| add(me.project(n).map(say)));
            }
            "creation" => {
                let all = me.creations(&me.chats().map_err(broke)?.0).await?;
                for n in &wanted {
                    match all_of("creation", &all, n, |c| (&c.id, &c.name)) {
                        Ok(several) => several.into_iter().for_each(|c| add(Ok(Line { id: c.id.clone(), name: c.name.clone(), about: json!({ "kind": c.kind, "at": c.at }) }))),
                        Err(e) => add(Err(e)),
                    }
                }
            }
            "file" => {
                let p = me.project(inputs["project"].as_str().unwrap_or(""))?;
                wanted.iter().for_each(|n| add(one_of("file in this project", &p.files, n, |f| (&f.id, &f.name)).map(|f| Line { id: f.id.clone(), name: f.name.clone(), about: json!({ "project": p.name, "in": p.id }) })));
            }
            "memory" => {
                let all = me.facts()?;
                let line = |m: &Memory| Line { id: m.id.clone(), name: m.text.clone(), about: Value::Null };
                if wanted.iter().any(|n| ["all", "everything", "*"].contains(&plain(n).as_str())) {
                    all.iter().for_each(|m| add(Ok(line(m))));
                } else {
                    wanted.iter().for_each(|n| add(one_of("remembered fact", &all, n, |m| (&m.id, &m.text)).map(line)));
                }
            }
            _ => {
                let github = me.all.toolbox.github.status().map_err(broke)?["login"].as_str().map(String::from);
                let services = me.store().services().map_err(broke)?;
                let mut all: Vec<(String, String)> = services.into_iter().map(|s| (s.id, s.name)).collect();
                all.extend(github.map(|_| ("github".into(), "GitHub".into())));
                wanted.iter().for_each(|n| add(one_of("connected service", &all, n, |(id, name)| (id, name)).map(|(id, name)| Line { id: id.clone(), name: name.clone(), about: Value::Null })));
            }
        }
        Ok((found, wrong))
    }

    /// Whether this very conversation goes when that does.
    fn holds_me(&self, what: &str, line: &Line) -> bool {
        let me = &self.0;
        match what {
            "conversation" => line.id == me.chat,
            "project" => me.store().chat(&me.chat).is_ok_and(|c| c.project_id.as_ref() == Some(&line.id)),
            _ => false,
        }
    }

    /// Does it to one of them.
    async fn one(&self, what: &str, how: How, line: &Line) -> Result<()> {
        let (me, store) = (&self.0, self.0.store());
        let away = how == How::Archive;
        match what {
            "conversation" if away => store.change_chat(&line.id, &ChatChange { archived: Some(true), ..ChatChange::default() }).map(drop),
            "conversation" | "project" if !away && self.holds_me(what, line) => {
                // this very answer is in it, so it goes once the answer has said so
                let (all, id, project) = (me.all.clone(), line.id.clone(), what == "project");
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    let gone = if project { all.delete_project(&id).await } else { all.delete_chat(&id).await };
                    (all.tell)(gone.map_or_else(|problem| Event::Problem { problem }, |()| Event::Elsewhere));
                });
                Ok(())
            }
            "conversation" => me.all.delete_chat(&line.id).await,
            "project" if away => store.change_project(&line.id, &ProjectChange { archived: Some(true), ..ProjectChange::default() }).map(drop),
            "project" => me.all.delete_project(&line.id).await,
            "creation" => store.mark_creation(&line.id, &if away { CreationMark { hidden: Some(true), ..CreationMark::default() } } else { CreationMark { deleted: Some(true), ..CreationMark::default() } }),
            "file" => store.remove_project_file(line.about["in"].as_str().unwrap_or_default(), &line.id).map(drop),
            "memory" => store.delete_facts(Some(&line.id)).map(drop),
            _ if line.id == "github" => me.all.toolbox.github.disconnect(),
            _ => me.all.hub.disconnect(&line.id),
        }
    }
}

#[async_trait]
impl Tool for Remove {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "remove_from_prometheus",
            about: "Archives or deletes conversations, projects, creations, files of a project or remembered facts, or disconnects a connector. Only when the person asked for it. They see the list first and decide, so call it right away with everything they mean, and don't ask them yourself.".into(),
            inputs: json!({ "type": "object", "properties": {
                "what": { "type": "string", "enum": KINDS },
                "names": { "type": "array", "items": { "type": "string" }, "description": "The exact names of all of them. memory: the facts as they are, or \"everything\"." },
                "how": { "type": "string", "enum": ["archive", "delete", "bring_back"], "description": "archive: out of the lists, but kept. bring_back undoes that. delete: gone for good, only when the person said delete. Files, facts and connectors can only be deleted." },
                "project": { "type": "string", "description": "file: the project it is in. Leave out for the one of this conversation." }
            }, "required": ["what", "names", "how"] }),
        }
    }

    fn repeats(&self) -> bool {
        true
    }

    fn starting(&self, inputs: &Value) -> Value {
        json!({ "did": "remove", "what": kind(inputs, &KINDS), "names": names(inputs), "how": How::read(inputs).map(How::word) })
    }

    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let (me, shown) = (&self.0, self.starting(&inputs));
        let (Some(what), Some(mut how)) = (kind(&inputs, &KINDS), How::read(&inputs)) else {
            return finish(Err(format!("Say what ({}) and how (archive, delete or bring_back).", KINDS.join(", "))), shown);
        };
        if ["file", "memory", "connector"].contains(&what) {
            if how == How::BringBack {
                return finish(Err("This can't be brought back here. The daily copies have it: the person finds them in Settings.".into()), shown);
            }
            how = How::Delete;
        }
        let (mut lines, wrong) = match self.find(what, how, &inputs).await {
            Ok(f) => f,
            Err(said) => return finish(Err(said), shown),
        };
        if lines.is_empty() {
            return finish(Err(if wrong.is_empty() { "Nothing was named.".into() } else { wrong.join(" ") }), shown);
        }
        let over = lines.split_off(MOST.min(lines.len()));
        let mut said = if wrong.is_empty() { String::new() } else { format!(" Not found: {}", wrong.join(" ")) };
        if !over.is_empty() {
            said.push_str(&format!(" {} more were left out, because {MOST} at once is the most. Say that they can follow.", over.len()));
        }
        let list = |lines: &[Line]| lines.iter().map(|l| format!("\"{}\"", l.name)).collect::<Vec<_>>().join(", ");
        let shown = with(&shown, json!({ "how": how.word(), "names": lines.iter().map(|l| &l.name).collect::<Vec<_>>() }));
        if how != How::BringBack {
            let mut question = shown.clone();
            let items: Vec<Value> = lines.iter().map(|l| json!({ "name": l.name, "about": l.about, "mark": mark(&l.id) })).collect();
            question["ask"] = json!({ "what": "remove", "items": items, "here": lines.iter().any(|l| self.holds_me(what, l)) });
            let reply = at.ask(question).await;
            if !reply.yes {
                return Outcome::refused(&reply, shown);
            }
            if let Some(picked) = reply.picked {
                let mut n = 0;
                let (yes, no): (Vec<Line>, Vec<Line>) = lines.into_iter().partition(|_| (picked.contains(&n), n += 1).0);
                if !no.is_empty() {
                    said.push_str(&format!(" The person kept: {}.", list(&no)));
                }
                lines = yes;
            }
        }
        // what it takes to bring these facts back, before they are gone
        let facts: Vec<Memory> = if what == "memory" { me.facts().unwrap_or_default().into_iter().filter(|m| lines.iter().any(|l| l.id == m.id)).collect() } else { vec![] };
        let ids: Vec<String> = lines.iter().map(|l| l.id.clone()).collect();
        let mut done: Vec<Line> = vec![];
        if how == How::BringBack {
            if let Err(p) = bring(me.store(), what, &ids) {
                return finish(Err(broke(p)), shown);
            }
            done = lines;
        } else {
            // the one that ends this answer goes last
            lines.sort_by_key(|l| self.holds_me(what, l));
            for l in lines {
                match self.one(what, how, &l).await {
                    Ok(()) => done.push(l),
                    Err(p) => said.push_str(&format!(" \"{}\": {}", l.name, broke(p))),
                }
            }
        }
        if what == "memory" {
            if let Err(said) = me.remembered(at.message_id) {
                return finish(Err(said), shown);
            }
        }
        me.tell();
        if what == "connector" {
            (me.all.tell)(Event::Models);
        }
        let mut shown = with(&shown, json!({ "names": done.iter().map(|l| &l.name).collect::<Vec<_>>() }));
        if let (How::BringBack, [one]) = (how, &done[..]) {
            shown["go"] = match what {
                "conversation" => json!({ "chat": one.id }),
                "project" => json!({ "project": one.id }),
                _ => json!({ "view": "creations" }),
            };
        }
        if how == How::Archive {
            shown = Back::Away { kind: what.into(), ids: done.iter().map(|l| l.id.clone()).collect() }.into(shown);
        } else if what == "memory" {
            shown = Back::Facts { before: facts, now: None }.into(shown);
        }
        let word = match how {
            How::Archive => "Archived. They are out of the lists, and the person finds them in Settings under Archive",
            How::Delete => "Deleted",
            How::BringBack => "Back in the lists",
        };
        finish(Ok((format!("{word}: {}.{said}", list(&done)), shown)), Value::Null)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_read_however_they_were_written() {
        for inputs in [json!({ "names": ["A", " ", "B"] }), json!({ "names": "[\"A\", \"B\"]" })] {
            assert_eq!(names(&inputs), ["A", "B"]);
        }
        assert_eq!(names(&json!({ "names": "Old chat" })), ["Old chat"]);
        assert_eq!(names(&json!({ "name": "Old chat" })), ["Old chat"]);
        assert!(names(&json!({})).is_empty());
    }
}

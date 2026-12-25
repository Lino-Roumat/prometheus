//! Changing what is there: names, instructions, settings, the model of a conversation.

use super::back::{as_fact, chat_as, project_as, set, Back};
use super::names::{one_of, plain};
use super::settings::{self, on};
use super::{broke, finish, kind, themselves, with, Did, Inside};
use crate::models::Place;
use crate::problem::Problem;
use crate::store::{ChatChange, CreationMark, ProjectChange};
use crate::tools::{At, Outcome, Tool, ToolSpec};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::sync::Arc;

const KINDS: [&str; 8] = ["conversation", "project", "creation", "memory", "setting", "model", "connector", "update"];
const FIELDS: [&str; 17] = ["name", "pinned", "project", "model", "effort", "web_search", "about", "instructions", "add_to_instructions", "icon", "colour", "main_conversation", "text", "favourite", "in_list", "connected", "running"];
const ICONS: [&str; 16] = ["cube", "code", "speech", "case", "star", "heart", "leaf", "music", "rocket", "pad", "chart", "camera", "bulb", "cup", "flask", "globe"];
const COLOURS: [&str; 6] = ["red", "amber", "green", "blue", "violet", "grey"];
const EFFORTS: [&str; 6] = ["off", "on", "low", "medium", "high", "max"];

pub struct Change(pub Arc<Inside>);

/// What the model wrote as the new value, as words.
fn words(to: &Value) -> String {
    match to {
        Value::String(s) => s.trim().into(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// What a small model meant when it left something out or took the wrong word: a new name, a new version, the setting
/// that can be this, or this conversation and not all the new ones.
fn meant(inputs: &Value) -> Value {
    let mut out = inputs.clone();
    let (what, name, field) = (kind(inputs, &KINDS), plain(inputs["name"].as_str().unwrap_or("")).replace(' ', "_"), inputs["field"].as_str().unwrap_or("").trim());
    if what == Some("setting") && ["web_search", "model", "effort"].contains(&name.as_str()) {
        (out["what"], out["field"], out["name"]) = (json!("conversation"), json!(name), json!(""));
    } else if what == Some("setting") && on(&inputs["to"]).is_none() && ["update", "updates", "version", "prometheus", "app_version", "prometheus_version"].contains(&name.as_str()) {
        out["what"] = json!("update");
    } else if what == Some("setting") && name.is_empty() && field.is_empty() {
        out["name"] = json!(settings::only(&inputs["to"]).map_or("", |s| s.name));
    } else if field.is_empty() && what == Some("conversation") && on(&inputs["to"]).is_none() && !words(&inputs["to"]).is_empty() {
        out["field"] = json!("name");
    }
    out
}

fn switch(to: &Value) -> Result<bool, String> {
    on(to).ok_or_else(|| "\"to\" has to be true or false here.".into())
}

fn choice(to: &Value, known: &[&str]) -> Result<String, String> {
    let said = words(to).to_lowercase();
    known.iter().find(|k| **k == said).map(|k| k.to_string()).ok_or_else(|| format!("It can be {}.", known.join(", ")))
}

fn wrong_field(what: &str, fields: &str) -> String {
    format!("Say in \"field\" what to change of the {what}: {fields}.")
}

/// One change that was asked for.
struct Asked<'a> {
    name: &'a str,
    field: &'a str,
    to: &'a Value,
    shown: &'a Value,
}

impl Change {
    async fn conversation(&self, a: &Asked<'_>, at: &At<'_>) -> Result<Did, Outcome> {
        let me = &self.0;
        let chat = match me.chat(a.name) {
            Ok(c) => c,
            Err(said) => return Ok(Err(said)),
        };
        let mut change = ChatChange::default();
        let mut readable = words(a.to);
        let read = async {
            match a.field {
                "name" if readable.is_empty() => return Err("Give the new name in \"to\".".to_string()),
                "name" if chat.main => return Err("The main conversation has the name of its project. Change that one.".into()),
                "name" => change.title = Some(readable.clone()),
                "pinned" => change.pinned = Some(switch(a.to)?),
                "web_search" => change.web = Some(switch(a.to)?),
                "effort" => change.effort = Some(choice(a.to, &EFFORTS)?),
                "project" if chat.main => return Err("The main conversation stays in its project.".into()),
                "project" => {
                    let none = ["", "none", "no project"].contains(&plain(&readable).as_str());
                    let p = if none { None } else { Some(me.project(&readable)?) };
                    readable = p.as_ref().map_or("none".into(), |p| p.name.clone());
                    change.project_id = Some(p.map(|p| p.id).unwrap_or_default());
                }
                "model" => {
                    let model = me.find_model(&readable).await?;
                    readable = model.name.clone();
                    change.model = Some(model.key.clone());
                    return Ok(Some(model));
                }
                _ => return Err(wrong_field("conversation", "name, pinned, project, model, effort or web_search")),
            }
            Ok(None)
        };
        let model = match read.await {
            Ok(m) => m,
            Err(said) => return Ok(Err(said)),
        };
        let shown = with(a.shown, json!({ "names": [chat.title], "to": readable, "go": { "chat": chat.id } }));
        if let Some(m) = &model {
            me.may_leave(m, &shown, at).await?;
        }
        let save = || {
            let before = chat_as(&chat, &change);
            if before == change {
                return Ok(("It is so already.".into(), with(&shown, json!({ "same": true }))));
            }
            let now = chat_as(&me.store().change_chat(&chat.id, &change)?, &change);
            // which one answers, and how, is asked for with each question
            let next = if ["model", "effort", "web_search", "project"].contains(&a.field) { " It counts from the next question on." } else { "" };
            Ok::<_, Problem>((format!("Done: {} of the conversation \"{}\" is \"{readable}\" now.{next}", a.field, chat.title), Back::Chat { id: chat.id.clone(), before, now }.into(shown.clone())))
        };
        Ok(save().map_err(broke))
    }

    fn project(&self, a: &Asked<'_>) -> Did {
        let (me, store) = (&self.0, self.0.store());
        let p = me.project(a.name)?;
        let to = words(a.to);
        let mut change = ProjectChange::default();
        match a.field {
            "name" if to.is_empty() => return Err("Give the new name in \"to\".".into()),
            "name" => change.name = Some(to.clone()),
            "about" => change.about = Some(to.clone()),
            "instructions" => change.instructions = Some(to.clone()),
            "add_to_instructions" => change.instructions = Some(format!("{}\n{to}", p.instructions).trim().into()),
            "pinned" => change.pinned = Some(switch(a.to)?),
            "icon" => change.icon = Some(choice(a.to, &ICONS)?),
            "colour" => change.colour = Some(choice(a.to, &COLOURS)?),
            "main_conversation" => {
                let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
                store.end_main(&p.id, &format!("Main chat until {} {}", now.day(), now.month())).map_err(broke)?;
                let shown = with(a.shown, json!({ "names": [p.name], "go": { "project": p.id } }));
                return Ok(("The next question on the project's page begins a new main conversation. The old one stays in the project.".into(), shown));
            }
            _ => return Err(wrong_field("project", "name, about, instructions, add_to_instructions, pinned, icon, colour or main_conversation")),
        }
        let shown = with(a.shown, json!({ "names": [p.name], "to": to, "go": { "project": p.id } }));
        let before = project_as(&p, &change);
        let now = project_as(&store.change_project(&p.id, &change).map_err(broke)?, &change);
        if before == now {
            return Ok(("It is so already.".into(), with(&shown, json!({ "same": true }))));
        }
        let next = if a.field.ends_with("instructions") { " They count from the next question on." } else { "" };
        Ok((format!("Done: {} of the project \"{}\" is \"{}\" now.{next}", a.field, p.name, crate::chat::cut(&to, 200)), Back::Project { id: p.id, before, now }.into(shown)))
    }

    async fn creation(&self, a: &Asked<'_>) -> Did {
        let me = &self.0;
        let all = me.creations(&me.chats().map_err(broke)?.0).await?;
        let c = one_of("creation", &all, a.name, |c| (&c.id, &c.name))?;
        if a.field != "pinned" {
            return Err("Only \"pinned\" can be changed of a creation here. What is in it changes in the conversation it was made in.".into());
        }
        let now = CreationMark { pinned: Some(switch(a.to)?), ..CreationMark::default() };
        me.store().mark_creation(&c.id, &now).map_err(broke)?;
        let shown = with(a.shown, json!({ "names": [c.name], "go": { "view": "creations" } }));
        Ok(("Done.".into(), Back::Creation { id: c.id.clone(), before: CreationMark { pinned: Some(c.pinned), ..CreationMark::default() }, now }.into(shown)))
    }

    fn memory(&self, a: &Asked<'_>, at: &At<'_>) -> Did {
        let (me, store) = (&self.0, self.0.store());
        let all = me.facts()?;
        let old = one_of("remembered fact", &all, a.name, |m| (&m.id, &m.text))?;
        let to = words(a.to);
        if to.is_empty() {
            return Err("Give the new sentence in \"to\". To forget something, use remove_from_prometheus.".into());
        }
        me.remembered(at.message_id)?;
        let now = store.write_fact(Some(&old.id), &as_fact(old, to)).map_err(broke)?;
        let shown = with(a.shown, json!({ "names": [now.text], "go": { "view": "memory" } }));
        Ok(("Done.".into(), Back::Facts { before: vec![old.clone()], now: Some(now) }.into(shown)))
    }

    async fn setting(&self, a: &Asked<'_>, at: &At<'_>) -> Outcome {
        let (me, store) = (&self.0, self.0.store());
        // a small model puts the setting into either of the two now and then
        let asked = if a.name.is_empty() { a.field } else { a.name };
        let bare = plain(asked).replace(' ', "_");
        if let Some((_, part)) = settings::THEIRS.iter().find(|(name, _)| bare.contains(name)) {
            return themselves(a.shown, part, "It is a switch or a button in Settings.");
        }
        let mut refused = None;
        let did = async {
            if bare == settings::MODEL || bare == "model" || bare == "default_model" {
                let model = me.find_model(&words(a.to)).await?;
                let shown = with(a.shown, json!({ "names": [settings::MODEL], "to": model.name, "go": { "view": "settings", "part": "models" } }));
                return Ok((format!("New conversations use {} from now on.", model.name), set(store, "model", json!(model.key))?.into(shown)));
            }
            let Some(s) = settings::find(&bare) else {
                let names: Vec<&str> = settings::ALL.iter().map(|s| s.name).chain([settings::MODEL]).collect();
                return Err(format!("There is no setting \"{asked}\". There are: {}.", names.join(", ")));
            };
            let (value, readable) = s.read(a.to).map_err(|can| format!("{} can be: {can}.", s.name))?;
            let shown = with(a.shown, json!({ "names": [s.name], "to": readable, "go": { "view": "settings", "part": s.part } }));
            if s.now(store).map_err(broke)? == readable {
                return Ok((format!("{} is {readable} already.", s.name), with(&shown, json!({ "same": true }))));
            }
            if (s.name == settings::CLOUD || s.key == "updates") && value == json!(true) {
                let mut question = shown.clone();
                question["ask"] = json!({ "what": if s.key == "updates" { "automatic_updates" } else { "memory_cloud" } });
                let reply = at.ask(question).await;
                if !reply.yes {
                    refused = Some(Outcome::refused(&reply, shown));
                    return Err(String::new());
                }
            }
            let back = set(store, s.key, value)?;
            Ok((format!("{} is {readable} now.", s.name), back.into(shown)))
        };
        let did = did.await;
        refused.unwrap_or_else(|| finish(did, a.shown.clone()))
    }

    async fn model(&self, a: &Asked<'_>) -> Did {
        let (me, store) = (&self.0, self.0.store());
        let go = json!({ "view": "settings", "part": "models" });
        if a.field == "in_list" && switch(a.to)? {
            let mut offered = vec![];
            for s in me.sources().await.map_err(broke)?.into_iter().filter(|s| s.added) {
                offered.extend(me.all.hub.offered(&s.id).await.map_err(broke)?);
            }
            let m = one_of("model in your connected services", &offered, a.name, |m| (&m.key, &m.name))?;
            store.choose_model(&m.source, m, true).map_err(broke)?;
            let shown = with(a.shown, json!({ "names": [m.name], "go": go }));
            return Ok((format!("{} is in the person's list of models now.", m.name), Back::Listed { service: m.source.clone(), model: Box::new(m.clone()), before: false }.into(shown)));
        }
        let m = me.find_model(a.name).await?;
        let shown = with(a.shown, json!({ "names": [m.name], "to": words(a.to), "go": go }));
        match a.field {
            "in_list" if store.services().map_err(broke)?.iter().any(|s| s.id == m.source) => {
                store.choose_model(&m.source, &m, false).map_err(broke)?;
                Ok(("Done.".into(), Back::Listed { service: m.source.clone(), model: Box::new(m), before: true }.into(shown)))
            }
            "in_list" => Err(format!("{} is listed because {} has it. The person removes it there.", m.name, m.source_name)),
            "favourite" => {
                let before = store.favourites().map_err(broke)?.contains(&m.key);
                store.set_favourite(&m.key, switch(a.to)?).map_err(broke)?;
                Ok(("Done.".into(), Back::Favourite { key: m.key, before }.into(shown)))
            }
            "name" => {
                let mut names = store.setting("aliases").map_err(broke)?.filter(Value::is_object).unwrap_or_else(|| json!({}));
                // without a name it goes by its own again
                names[&m.key] = json!(words(a.to));
                Ok(("Done.".into(), set(store, "aliases", names)?.into(shown)))
            }
            _ => Err(wrong_field("model", "favourite, name or in_list. To use it, change the model of a conversation")),
        }
    }

    async fn connector(&self, a: &Asked<'_>) -> Outcome {
        let me = &self.0;
        let wanted = plain(a.name);
        let work = async {
            let all = me.sources().await.map_err(broke)?;
            let app = all.iter().find(|s| !s.added && s.place == Place::Local && plain(&s.name) == wanted);
            let Some(app) = app.filter(|_| a.field == "running" || a.field.is_empty()) else { return Ok(None) };
            let shown = with(a.shown, json!({ "names": [app.name], "go": { "view": "settings", "part": "models" } }));
            if switch(a.to)? {
                me.all.hub.start(&app.id).await.map_err(broke)?;
                return Ok(Some((format!("{} is running.", app.name), shown)));
            }
            if app.id == me.model.source {
                return Err(format!("You run in {}, so it is needed for this answer. The person can press Stop in Settings afterwards.", app.name));
            }
            me.all.hub.free(&app.id).await.map_err(broke)?;
            Ok(Some((format!("{} has let go of its model, so the graphics card is free.", app.name), shown)))
        };
        match work.await {
            Ok(Some(did)) => finish(Ok(did), a.shown.clone()),
            Err(said) => finish(Err(said), a.shown.clone()),
            Ok(None) if wanted.contains("web") => finish(Err("Web search is \"web_search\" of a conversation, or the setting web_search_in_new_conversations.".into()), a.shown.clone()),
            Ok(None) if on(a.to) == Some(false) => finish(Err("To disconnect something, use remove_from_prometheus with what: connector.".into()), a.shown.clone()),
            Ok(None) => themselves(a.shown, if wanted.contains("github") { "connectors" } else { "models" }, "They sign in or enter their key in Settings."),
        }
    }
}

impl Inside {
    /// What is remembered, for a model that may read it.
    pub fn facts(&self) -> Result<Vec<crate::store::Memory>, String> {
        if !self.store().memory_on().map_err(broke)? {
            return Err("Memory is off. No facts were read.".into());
        }
        if self.cloud() && !self.store().memory_in_cloud().map_err(broke)? {
            return Err("You run online, and the person keeps what Prometheus remembers on their PC. They can change it on the Memory page, or ask a local model.".into());
        }
        self.store().facts_for(self.project.as_deref()).map_err(broke)
    }
}

#[async_trait]
impl Tool for Change {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "change_in_prometheus",
            about: "Changes one thing that is there in Prometheus when the person asks for it: what it is called, a setting, the model, the project it is in, or the connection to an account such as GitHub. Also gets the newest version of Prometheus itself. The person can undo it.".into(),
            inputs: json!({ "type": "object", "properties": {
                "what": { "type": "string", "enum": KINDS },
                "name": { "type": "string", "description": "Which one. Leave out for this conversation or its project. setting: its name, such as theme, text_size or memory. memory: the fact as it is. update: leave out." },
                "field": { "type": "string", "enum": FIELDS, "description": "What to change of it. Leave out for a setting. conversation: name, pinned, project, model, effort, web_search. project: name, pinned, about, instructions, add_to_instructions, icon, colour, main_conversation. memory: text. model: favourite, name, in_list. connector, such as GitHub: connected, running." },
                "to": { "type": "string", "description": "The new value, such as dark, true or a name. project: \"none\" takes a conversation out of it. update: newest." }
            }, "required": ["what", "to"] }),
        }
    }

    // the same can be right again after the person took it back
    fn repeats(&self) -> bool {
        true
    }

    fn starting(&self, inputs: &Value) -> Value {
        let inputs = &meant(inputs);
        let word = |name: &str| inputs[name].as_str().unwrap_or("");
        json!({ "did": "change", "what": kind(inputs, &KINDS), "names": [word("name")], "field": word("field"), "to": words(&inputs["to"]) })
    }

    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let inputs = meant(&inputs);
        let shown = self.starting(&inputs);
        let field = plain(inputs["field"].as_str().unwrap_or("")).replace(' ', "_");
        let field = if field == "color" { "colour" } else if field == "title" { "name" } else { &field };
        let a = Asked { name: inputs["name"].as_str().unwrap_or("").trim(), field, to: &inputs["to"], shown: &shown };
        let out = match kind(&inputs, &KINDS) {
            Some("conversation") => match self.conversation(&a, at).await {
                Ok(did) => finish(did, shown.clone()),
                Err(refused) => refused,
            },
            Some("project") => finish(self.project(&a), shown.clone()),
            Some("creation") => finish(self.creation(&a).await, shown.clone()),
            Some("memory") => finish(self.memory(&a, at), shown.clone()),
            Some("setting") => self.setting(&a, at).await,
            Some("model") => finish(self.model(&a).await, shown.clone()),
            Some("connector") => self.connector(&a).await,
            Some("update") => finish(self.0.newest(&shown).await, shown.clone()),
            _ => finish(Err(format!("Say what to change: {}.", KINDS.join(", "))), shown.clone()),
        };
        self.0.tell();
        if out.shown["what"] == "model" || out.shown["what"] == "connector" {
            (self.0.all.tell)(crate::events::Event::Models);
        }
        out
    }
}

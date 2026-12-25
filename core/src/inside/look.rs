//! What there is in Prometheus, for a model that is asked about it or has to know a name.

use super::names::{holds, listed, plain};
use super::{broke, kind, settings, Did, Inside};
use crate::models::{Model, Place, Status};
use crate::store::{Chat, Kind, State};
use crate::threads::told;
use crate::tools::{At, Outcome, Tool, ToolSpec};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::sync::Arc;

const KINDS: [&str; 7] = ["conversations", "projects", "creations", "memory", "settings", "models", "connectors"];
/// The most conversations in one list.
const MOST: usize = 60;
/// What is longer than this is not repeated with every later question, in letters.
const SHORT: usize = 1500;

pub struct Look(pub Arc<Inside>);

/// The name the person gave a model, or its own.
pub fn shown_as(aliases: &Value, m: &Model) -> String {
    aliases[&m.key].as_str().filter(|a| !a.is_empty()).unwrap_or(&m.name).into()
}

pub fn hidden(n: usize) -> String {
    format!("({n} conversations were answered by models on the person's PC. You run online, so you are not told about them. A local model can work with them.)")
}

fn day(ms: i64) -> String {
    let at = time::OffsetDateTime::from_unix_timestamp(ms / 1000).unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
    let here = time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC);
    at.to_offset(here).date().to_string()
}

fn line(name: &str, notes: Vec<String>) -> String {
    let notes: Vec<String> = notes.into_iter().filter(|n| !n.is_empty()).collect();
    if notes.is_empty() { format!("- \"{name}\"") } else { format!("- \"{name}\" ({})", notes.join(", ")) }
}

fn when(is: bool, words: &str) -> String {
    if is { words.into() } else { String::new() }
}

/// "3 files", or nothing.
fn count(n: usize, one: &str) -> String {
    match n {
        0 => String::new(),
        1 => format!("1 {one}"),
        n => format!("{n} {one}s"),
    }
}

impl Look {
    fn conversations(&self, words: &str, room: usize) -> Did {
        let me = &self.0;
        let (all, unseen) = me.chats().map_err(broke)?;
        let names = listed(&all, |c| (&c.id, &c.title));
        let exact: Vec<usize> = (0..all.len()).filter(|n| !words.is_empty() && plain(&names[*n]) == plain(words)).collect();
        if let [n] = exact[..] {
            return self.one(&all[n], &names[n], room);
        }
        let projects = me.store().projects().map_err(broke)?;
        let found = if words.is_empty() { vec![] } else { me.store().search(words).map_err(broke)? };
        let shown: Vec<(usize, &str)> = match words {
            "" => (0..all.len()).map(|n| (n, "")).collect(),
            // the request itself holds the words, so this one would always be found
            _ => found.iter().filter(|f| f.chat_id != me.chat).filter_map(|f| Some((all.iter().position(|c| c.id == f.chat_id)?, f.excerpt.as_str()))).collect(),
        };
        let away = |c: &Chat| c.archived || projects.iter().any(|p| p.archived && Some(&p.id) == c.project_id.as_ref());
        let lines: Vec<String> = shown
            .iter()
            .take(MOST)
            .map(|(n, excerpt)| {
                let c = &all[*n];
                let project = projects.iter().find(|p| Some(&p.id) == c.project_id.as_ref());
                let place = project.map_or(String::new(), |p| if c.main { format!("main conversation of the project {}", p.name) } else { format!("project {}", p.name) });
                let notes = vec![place, day(c.updated_at), when(c.id == me.chat, "this one"), when(c.pinned, "pinned"), when(away(c), "archived")];
                line(&names[*n], notes) + &when(!excerpt.is_empty(), &format!(": {}", excerpt.replace('\n', " ")))
            })
            .collect();
        let mut out = if lines.is_empty() { format!("No other conversation has \"{words}\" in it.") } else { lines.join("\n") };
        if shown.len() > MOST {
            out.push_str(&format!("\nAnd {} older ones. Give words to find them.", shown.len() - MOST));
        }
        if unseen > 0 {
            out.push_str(&format!("\n{}", hidden(unseen)));
        }
        Ok((out, json!({ "count": shown.len() })))
    }

    /// What was last said in one conversation.
    fn one(&self, c: &Chat, name: &str, room: usize) -> Did {
        let all = self.0.store().messages(&c.id).map_err(broke)?;
        let shown = json!({ "names": [c.title], "go": { "chat": c.id } });
        let Some(n) = all.iter().rposition(|m| m.role == "assistant" && !m.body.trim().is_empty()) else {
            return Ok((format!("Nothing was answered in \"{name}\" yet."), shown));
        };
        let earlier = all[..n].iter().filter(|m| m.role == "user").map(|m| format!("- {}", crate::chat::cut(m.body.trim(), 200)));
        let asked = earlier.collect::<Vec<_>>();
        let asked = asked[asked.len().saturating_sub(12)..].join("\n");
        let said = told::result(&all[..=n], room.saturating_sub(asked.len() + 500).max(1000));
        let state = if c.last == Some(State::Done) { "" } else { " It is not finished." };
        Ok((format!("\"{name}\", last used {}.{state}\n\nWhat the person asked there:\n{asked}\n\nThe last answer:\n{said}", day(c.updated_at)), shown))
    }

    fn projects(&self, words: &str) -> Did {
        let me = &self.0;
        let all = me.store().projects().map_err(broke)?;
        let (chats, _) = me.chats().map_err(broke)?;
        let names = listed(&all, |p| (&p.id, &p.name));
        let inside = |id: &str| chats.iter().filter(|c| c.project_id.as_deref() == Some(id)).collect::<Vec<_>>();
        if let Some(n) = names.iter().position(|n| !words.is_empty() && plain(n) == plain(words)) {
            let p = &all[n];
            let own = me.project.as_deref() == Some(&p.id);
            let or_none = |t: String| if t.is_empty() { "none".into() } else { t };
            // its instructions go to the models used in it, and to no other service online
            let instructions = if own || !me.cloud() { or_none(p.instructions.clone()) } else { "(not shown to a model that runs online in another conversation)".into() };
            let said = format!(
                "Project \"{}\"\nAbout: {}\nInstructions: {instructions}\nFiles: {}\nFolder on this PC: {}\nGitHub: {}\nConversations: {}\nPicture: {} {}{}",
                names[n], or_none(p.about.clone()), or_none(p.files.iter().map(|f| f.name.clone()).collect::<Vec<_>>().join(", ")), or_none(p.folder.clone().unwrap_or_default()),
                or_none(p.repo.as_ref().map(|r| r.name.clone()).unwrap_or_default()), or_none(inside(&p.id).iter().map(|c| format!("\"{}\"", c.title)).collect::<Vec<_>>().join(", ")),
                p.colour, p.icon, when(p.archived, "\nIt is archived."),
            );
            return Ok((said, json!({ "names": [p.name], "go": { "project": p.id } })));
        }
        let lines: Vec<String> = all
            .iter()
            .zip(&names)
            .filter(|(p, _)| holds(&format!("{} {}", p.name, p.about), words))
            .map(|(p, name)| {
                let notes = vec![count(inside(&p.id).len(), "conversation"), count(p.files.len(), "file"), when(me.project.as_deref() == Some(&p.id), "this conversation is in it"), when(p.pinned, "pinned"), when(p.archived, "archived")];
                line(name, notes) + &when(!p.about.is_empty(), &format!(": {}", p.about))
            })
            .collect();
        let shown = json!({ "count": lines.len() });
        Ok((if lines.is_empty() { "There is no such project.".into() } else { lines.join("\n") }, shown))
    }

    async fn creations(&self, words: &str) -> Did {
        let me = &self.0;
        let (chats, _) = me.chats().map_err(broke)?;
        let all = me.creations(&chats).await?;
        let names = listed(&all, |c| (&c.id, &c.name));
        let title = |id: &str| chats.iter().find(|c| c.id == id).map(|c| c.title.as_str()).unwrap_or_default();
        let fits = |n: usize| holds(&format!("{} {} {}", names[n], all[n].kind, title(&all[n].chat_id)), words);
        let found: Vec<usize> = (0..all.len()).filter(|n| fits(*n)).collect();
        let lines: Vec<String> = found
            .iter()
            .take(MOST)
            .map(|n| line(&names[*n], vec![all[*n].kind.to_lowercase(), format!("made in \"{}\"", title(&all[*n].chat_id)), day(all[*n].at), when(all[*n].pinned, "pinned"), when(all[*n].archived, "archived")]))
            .collect();
        let shown = match found[..] {
            [n] => json!({ "names": [all[n].name], "go": { "chat": all[n].chat_id } }),
            _ => json!({ "count": found.len(), "go": { "view": "creations" } }),
        };
        Ok((if lines.is_empty() { "There is no such creation.".into() } else { lines.join("\n") }, shown))
    }

    fn memory(&self, words: &str) -> Did {
        let (me, store) = (&self.0, self.0.store());
        let go = json!({ "view": "memory" });
        if me.cloud() && !store.memory_in_cloud().map_err(broke)? {
            return Err("You run online, and the person keeps what Prometheus remembers on their PC. They can see it on the Memory page, or ask a local model.".into());
        }
        let projects = store.projects().map_err(broke)?;
        let all = store.memories().map_err(broke)?;
        let lines: Vec<String> = all
            .iter()
            .filter(|m| holds(&m.text, words))
            .map(|m| {
                let about = match m.kind {
                    Kind::You => "about the person",
                    Kind::Answers => "how they like answers",
                    Kind::Project => projects.iter().find(|p| Some(&p.id) == m.project_id.as_ref()).map_or("a project", |p| &p.name),
                };
                format!("- {} ({about})", m.text)
            })
            .collect();
        let shown = json!({ "count": lines.len(), "go": go });
        let off = if store.memory_on().map_err(broke)? { "" } else { "\nMemory is off, so no model uses this now." };
        Ok((if lines.is_empty() { format!("Nothing is remembered.{off}") } else { lines.join("\n") + off }, shown))
    }

    fn settings(&self) -> Did {
        let store = self.0.store();
        let mut lines = vec![];
        for s in &settings::ALL {
            lines.push(format!("- {}: {} (can be {})", s.name, s.now(store).map_err(broke)?, s.choices()));
        }
        let usual = store.setting("model").map_err(broke)?.and_then(|k| self.0.all.hub.model(k.as_str()?).ok()).map_or("the one used last".into(), |m| m.name);
        lines.push(format!("- {}: {usual} (the name of a model)", settings::MODEL));
        lines.push(format!("- version of Prometheus itself: {} (to look for a newer one, use change_in_prometheus with what: update)", crate::update::CURRENT));
        lines.push("Only the person can turn running programs on or off, add a phone, export everything or open the daily copies. They do that in Settings.".into());
        Ok((lines.join("\n"), json!({ "go": { "view": "settings" } })))
    }

    async fn models(&self, words: &str) -> Did {
        let (me, store) = (&self.0, self.0.store());
        let sources = me.sources().await.map_err(broke)?;
        let aliases = store.setting("aliases").map_err(broke)?.unwrap_or_default();
        let (liked, usual) = (store.favourites().map_err(broke)?, store.setting("model").map_err(broke)?.unwrap_or_default());
        let mut lines = vec![];
        for s in &sources {
            let place = if s.place == Place::Local { "on this PC" } else { "online" };
            for m in &s.models {
                let name = shown_as(&aliases, m);
                if !holds(&format!("{name} {} {}", m.name, s.name), words) {
                    continue;
                }
                let notes = vec![format!("{}, {place}", s.name), when(m.key == me.model.key, "answers here"), when(m.loaded, "loaded"), when(usual == json!(m.key), "for new conversations"), when(liked.contains(&m.key), "favourite")];
                lines.push(line(&name, notes));
            }
        }
        // what else a connected service has, for "add ... to my list"
        for s in sources.iter().filter(|s| s.added && !words.is_empty()) {
            let offered = me.all.hub.offered(&s.id).await.unwrap_or_default();
            let new = offered.iter().filter(|m| holds(&m.name, words) && !s.models.iter().any(|x| x.key == m.key));
            lines.extend(new.take(20).map(|m| line(&m.name, vec![s.name.clone(), "not in the person's list".into(), when(m.free, "free")])));
        }
        let shown = json!({ "count": lines.len(), "go": { "view": "settings", "part": "models" } });
        Ok((if lines.is_empty() { "There is no such model.".into() } else { lines.join("\n") }, shown))
    }

    async fn connectors(&self) -> Did {
        let me = &self.0;
        let mut lines = vec![];
        let toolbox = &me.all.toolbox;
        let login = toolbox.github.status().map_err(broke)?["login"].as_str().map(String::from);
        lines.push(line("GitHub", vec![login.map_or("not connected".into(), |l| format!("connected as {l}"))]));
        for s in me.sources().await.map_err(broke)? {
            let state = match s.status {
                _ if s.added => format!("online service, connected, {} in the person's list", if s.models.is_empty() { "no model".into() } else { count(s.models.len(), "model") }),
                Status::Closed => "model app on this PC, not running".into(),
                Status::Locked => "model app on this PC, asks for a key".into(),
                Status::Trouble => "model app on this PC, in trouble".into(),
                Status::Ready if s.models.iter().any(|m| m.loaded) => "model app on this PC, running, with a model in memory".into(),
                Status::Ready => "model app on this PC, running".into(),
            };
            lines.push(line(&s.name, vec![state]));
        }
        let web = toolbox.web.status().map_err(broke)?;
        let web = serde_json::to_value(web).unwrap_or_default();
        let here = me.store().chat(&me.chat).map_err(broke)?.web;
        lines.push(line("Web search", vec![format!("{} in this conversation", if here { "on" } else { "off" }), format!("{} of {} free searches left today", web["searches"], web["daily"])]));
        lines.push("Connecting something new needs the person: they sign in or enter a key in Settings.".into());
        Ok((lines.join("\n"), json!({ "go": { "view": "settings", "part": "connectors" } })))
    }
}

#[async_trait]
impl Tool for Look {
    fn spec(&self) -> ToolSpec {
        // a model that is told the facts with every question looked them up again to answer "hi"
        let told = self.0.knows_facts();
        let kinds: Vec<&str> = KINDS.into_iter().filter(|k| !told || *k != "memory").collect();
        ToolSpec {
            name: "look_in_prometheus",
            about: "Shows what is in Prometheus, with the names and values the other _prometheus tools need. With the exact name of one conversation or project it shows what is in that.".into(),
            inputs: json!({ "type": "object", "properties": {
                "what": { "type": "string", "enum": kinds },
                "words": { "type": "string", "description": "Only what has these words in it, or one exact name. Leave out for everything." }
            }, "required": ["what"] }),
        }
    }

    /// Stands for all four.
    fn hint(&self) -> String {
        super::HINT.into()
    }

    fn alongside(&self) -> bool {
        true
    }

    // things change while a model works
    fn repeats(&self) -> bool {
        true
    }

    fn starting(&self, inputs: &Value) -> Value {
        json!({ "did": "look", "what": kind(inputs, &KINDS), "words": inputs["words"].as_str().unwrap_or("") })
    }

    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let shown = self.starting(&inputs);
        let words = inputs["words"].as_str().or(inputs["name"].as_str()).unwrap_or("").trim();
        let did = match kind(&inputs, &KINDS) {
            Some("conversations") => self.conversations(words, at.room),
            Some("projects") => self.projects(words),
            Some("creations") => self.creations(words).await,
            Some("memory") => self.memory(words),
            Some("settings") => self.settings(),
            Some("models") => self.models(words).await,
            Some("connectors") => self.connectors().await,
            _ => Err(format!("Say what to look at: {}.", KINDS.join(", "))),
        };
        let did = did.map(|(said, more)| (crate::chat::cut(&said, at.room), super::with(&shown, more)));
        let out = match did {
            Ok((said, shown)) => Outcome::done(said, shown),
            Err(said) => Outcome::failed(said, shown),
        };
        if out.said.len() > SHORT { out.later("You looked at a list here. Look again when you need it.") } else { out }
    }
}

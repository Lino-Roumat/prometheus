//! What a model can do with whole repositories, in every chat. Everything but looking is asked first.

use super::manage::Change;
use super::tools::{change, Did};
use super::why::{broke, together};
use super::GitHub;
use crate::agent::{spec, word, Session};
use crate::problem::Problem;
use crate::store::Project;
use crate::tools::{At, Outcome, Tool, ToolSpec, Tools};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::runtime::Handle;

struct Keeper {
    github: Arc<GitHub>,
    /// The project of the chat, when it has a folder.
    place: Option<(Project, Arc<Session>)>,
}

pub fn all(github: &Arc<GitHub>, place: Option<(&Project, &Arc<Session>)>) -> Tools {
    let k = Arc::new(Keeper { github: github.clone(), place: place.map(|(p, s)| (p.clone(), s.clone())) });
    vec![Arc::new(List(k.clone())), Arc::new(Create(k.clone())), Arc::new(Alter(k))]
}

impl Keeper {
    /// The project as it is now, because an answer can go on for long after it began. None when it has
    /// another folder since, which this answer has no copy of for undo.
    fn project(&self) -> Option<Project> {
        let (project, _) = self.place.as_ref()?;
        self.github.store.project(&project.id).ok().filter(|p| p.folder == project.folder)
    }

    async fn names(&self) -> String {
        let all = self.github.repos().await.unwrap_or_default();
        all.iter().filter_map(|r| r["name"].as_str()).collect::<Vec<_>>().join(", ")
    }
}

struct List(Arc<Keeper>);

#[async_trait]
impl Tool for List {
    fn spec(&self) -> ToolSpec {
        spec("list_repositories", "Lists the person's repositories on GitHub that Prometheus may use.", json!({}), &[])
    }
    fn alongside(&self) -> bool {
        true
    }
    fn repeats(&self) -> bool {
        true
    }
    async fn run(&self, _: Value, _: &At<'_>) -> Outcome {
        let all = match self.0.github.repos().await {
            Ok(all) => all,
            Err(p) => return broke(p, json!({})),
        };
        let line = |r: &Value| {
            let word = |key: &str| r[key].as_str().unwrap_or("");
            let (seen, state) = (if r["private"] == false { "public" } else { "private" }, if r["archived"] == true { ", archived" } else { "" });
            let about = if word("about").is_empty() { String::new() } else { format!(": {}", word("about")) };
            format!("{} ({seen}{state}, last changed {}){about}", word("name"), word("changedAt").chars().take(10).collect::<String>())
        };
        let shown = json!({ "count": all.len() });
        if all.is_empty() {
            return Outcome::done("Prometheus may not use any repository yet. The person chooses them in Settings, under Connectors.", shown);
        }
        Outcome::done(all.iter().map(line).collect::<Vec<_>>().join("\n"), shown)
    }
}

struct Create(Arc<Keeper>);

#[async_trait]
impl Tool for Create {
    fn spec(&self) -> ToolSpec {
        let inputs = json!({
            "name": { "type": "string", "description": "A short name, such as weather-app" },
            "about": { "type": "string", "description": "What it is, in one line" },
            "public": { "type": "boolean", "description": "true only when the person wants everyone to see it. Private otherwise." },
            "empty": { "type": "boolean", "description": "true to leave the project's files out" },
        });
        spec("create_repository", "Makes a new repository on GitHub, in the person's account. In a project that is not on GitHub yet, it sends the project's files there too. Only when the person asked for it. They see it first and decide.", inputs, &["name"])
    }
    // the same can be right again after a repair
    fn repeats(&self) -> bool {
        true
    }
    fn starting(&self, inputs: &Value) -> Value {
        json!({ "repo": word(inputs, "name") })
    }
    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let (k, mut shown) = (&self.0, self.starting(&inputs));
        let project = k.project().filter(|p| p.repo.is_none() && inputs["empty"] != true);
        let folder = project.as_ref().and_then(|p| p.folder.clone()).map(PathBuf::from);
        let new = match k.github.prepare_new(word(&inputs, "name"), word(&inputs, "about"), inputs["public"] != true, folder).await {
            Ok(new) => new,
            Err(p) => return broke(p, shown),
        };
        (shown["repo"], shown["title"]) = (json!(new.name), json!(new.about));
        let (files, kept) = new.first.as_ref().map_or((&[][..], &[][..]), |f| (&f.files, &f.kept));
        let joins = new.folder.is_some();
        let mut question = shown.clone();
        question["ask"] = json!({ "what": "create_repo", "private": new.private, "about": new.about, "files": files, "kept": kept, "there": new.there, "joins": joins });
        let left = if kept.is_empty() { String::new() } else { format!(" These were left out, because they may hold passwords: {}. They belong in .gitignore.", kept.join(", ")) };
        shown["files"] = json!(files.len());
        let reply = at.ask(question).await;
        if !reply.yes {
            return Outcome::refused(&reply, shown);
        }
        let (github, runtime, id) = (k.github.clone(), Handle::current(), project.map(|p| p.id));
        let make = move || -> Did {
            let filled = new.first.is_some();
            let (repo, url) = github.make(new, id.as_deref(), &runtime)?;
            let what = match (filled, joins) {
                (true, _) => format!("with the project's files in it. The project works on it from now on, and pull requests are possible from the person's next question on.{left}"),
                (_, true) => "and the project's folder is its copy now. Pull requests are possible from the person's next question on.".into(),
                _ => "with nothing but a short README in it. To work on it, the person gives it to a project, on the project's page under GitHub.".into(),
            };
            Ok((format!("{} is on GitHub, {what} Give the person the link: {url}", repo.name), json!({ "repo": repo.name, "url": url, "sent": true })))
        };
        match &k.place {
            Some((_, session)) if joins => change(session, &shown, at, make).await,
            // once begun it ends, so that it is never unclear whether it was made
            _ => match tokio::task::spawn_blocking(make).await.unwrap_or_else(|e| Err(Problem::new("github_trouble").detail(e.to_string()))) {
                Ok((said, more)) => Outcome::done(said, together(shown, &more)),
                Err(p) => broke(p, shown),
            },
        }
    }
}

struct Alter(Arc<Keeper>);

fn asked(inputs: &Value) -> Option<Change> {
    Some(match word(inputs, "change") {
        "archive" => Change::Archive,
        "unarchive" => Change::Unarchive,
        "make_private" => Change::MakePrivate,
        "make_public" => Change::MakePublic,
        _ => return None,
    })
}

#[async_trait]
impl Tool for Alter {
    fn spec(&self) -> ToolSpec {
        let inputs = json!({
            "change": { "type": "string", "enum": ["archive", "unarchive", "make_private", "make_public"], "description": "archive: it can be read but not changed any more. unarchive takes that back." },
            "name": { "type": "string", "description": "Which repository. Leave out for the one of this project." },
        });
        spec("change_repository", "Archives a repository on GitHub, or changes who can see it. Only when the person asked for it. They see it first and decide. Deleting is not possible.", inputs, &["change"])
    }
    fn repeats(&self) -> bool {
        true
    }
    fn starting(&self, inputs: &Value) -> Value {
        json!({ "change": word(inputs, "change"), "repo": word(inputs, "name") })
    }
    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let (k, mut shown) = (&self.0, self.starting(&inputs));
        let Some(change) = asked(&inputs) else {
            return Outcome::failed("Say which change: archive, unarchive, make_private or make_public.", shown);
        };
        let project = k.project();
        let own = project.as_ref().and_then(|p| p.repo.as_ref()).map(|r| r.name.clone());
        let name = match (word(&inputs, "name"), &own) {
            ("", Some(own)) => own.clone(),
            ("", None) => return Outcome::failed(format!("Say which repository. Prometheus may use: {}.", k.names().await), shown),
            (name, _) => match k.github.full(name) {
                Ok(name) => name,
                Err(p) => return broke(p, shown),
            },
        };
        shown["repo"] = json!(name);
        let folder = project.filter(|_| own.is_some_and(|o| o.eq_ignore_ascii_case(&name))).and_then(|p| p.folder).map(PathBuf::from);
        let facts = match k.github.look_at_change(&name, change, folder).await {
            Ok(f) => f,
            Err(p) if p.code == "github_missing" => {
                let mut out = broke(p, shown);
                out.said = format!("There is no {name} that Prometheus may use. It may use: {}.", k.names().await);
                return out;
            }
            Err(p) => return broke(p, shown),
        };
        shown["repo"] = json!(facts.name);
        let mut question = shown.clone();
        question["ask"] = together(json!({ "what": "change_repo" }), &json!(facts));
        let reply = at.ask(question).await;
        if !reply.yes {
            return Outcome::refused(&reply, shown);
        }
        let (github, name) = (k.github.clone(), facts.name.clone());
        let done = tokio::spawn(async move { github.change(&name, change).await });
        match done.await.unwrap_or_else(|e| Err(Problem::new("github_trouble").detail(e.to_string()))) {
            Ok(()) => {
                let now = match change {
                    Change::Archive => "archived now. Everything in it can still be read",
                    Change::Unarchive => "open for changes again",
                    Change::MakePrivate => "private now",
                    Change::MakePublic => "public now, so everyone can see it",
                };
                Outcome::done(format!("{} is {now}: {}", facts.name, facts.url), together(shown, &json!({ "url": facts.url, "sent": true })))
            }
            Err(p) => broke(p, shown),
        }
    }
}

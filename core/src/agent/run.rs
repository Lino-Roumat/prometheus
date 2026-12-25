//! Tools that run programs. The fence keeps them in the project folder; what is asked here is only what
//! the agreed rules want the person to decide.

use super::look::{number, spec, word};
use super::place::is_secret;
use super::programs::Now;
use super::runner::{Program, Seen};
use super::secrets::Secrets;
use super::session::Session;
use crate::problem::Problem;
use crate::tools::{At, Deed, Outcome, Tool, ToolSpec};
use async_trait::async_trait;
use regex::Regex;
use serde_json::{json, Value};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

/// How long a program may take before the model gets to do something else meanwhile.
const USUAL: usize = 60;
const LONGEST: usize = 600;

/// What a command line means for the rules.
#[derive(Debug, PartialEq, Default)]
pub struct Means {
    pub internet: bool,
    pub deletes: bool,
    pub secret: Option<String>,
}

pub fn means(line: &str) -> Means {
    static INTERNET: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?ix) (?: ^ | [\s;&|({] )
            (?: (?:npm|pnpm|yarn|bun) (?:\.cmd)? \s+ (?:install|i|ci|add|update|upgrade|publish|create|init|dlx|audit|login)\b
              | yarn \s* (?: $ | [;&|] )
              | (?:npx|bunx|uvx)\b
              | pip3? (?:\.exe)? \s+ (?:install|download)\b
              | -m \s+ pip \s+ (?:install|download)\b
              | (?:uv|poetry|pipenv) \s+ (?:sync|add|install|lock|pip)\b
              | cargo \s+ (?:add|install|fetch|update|publish|search|login)\b
              | go \s+ (?:get|install|mod\s+(?:download|tidy))\b
              | dotnet \s+ (?:restore|add|tool)\b
              | (?:gem|bundle|composer|conda|winget|choco|scoop) \s+ (?:install|update|add|upgrade)\b
              | git \s+ (?:-\S+\s+\S+\s+)* (?:clone|pull|push|fetch|ls-remote|submodule\s+(?:add|update))\b
              | (?:curl|wget|iwr|irm|Invoke-WebRequest|Invoke-RestMethod|Start-BitsTransfer) (?:\.exe)? \s [^;|&]* https?:// (?:[^l1\[\s]|l[^o]|1[^2])
              | gh \s ) ",
        )
        .unwrap()
    });
    static DELETES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?ix) (?: ^ | [\s;&|({] )
            (?: (?:rm|rmdir|rd|del|erase|ri|unlink|rimraf|Remove-Item|Clear-Content) (?:\.exe)? (?: \s | $ )
              | git \s+ (?:-\S+\s+\S+\s+)* (?: clean\b | reset \s [^;&|]* --hard | checkout \s+ (?:-f\b|--\s|\.) | restore\b | stash \s+ (?:drop|clear)\b | rm\b )
              | find \s [^;&|]* -delete\b )",
        )
        .unwrap()
    });
    let named = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '.' && c != '_').to_string();
    let secret = line.split(|c: char| c.is_whitespace() || "\"'`;|&(){}<>=,".contains(c)).map(named).find(|w| is_secret(w));
    Means { internet: INTERNET.is_match(line), deletes: DELETES.is_match(line), secret }
}

pub struct Run {
    pub session: Arc<Session>,
    pub secrets: Arc<Secrets>,
}

impl Run {
    /// Waits for a program and says how it went.
    async fn watch(&self, id: usize, seconds: usize, shown: &Value, at: &At<'_>) -> Outcome {
        let show = |words: String| {
            let mut s = shown.clone();
            s["output"] = json!(self.secrets.hide(&words));
            at.show(s);
        };
        match self.session.programs.wait(id, Duration::from_secs(seconds as u64), show).await {
            Some(now) => self.told(id, now, shown, at),
            None => Outcome::failed(format!("There is no program {id}."), shown.clone()),
        }
    }

    fn told(&self, id: usize, now: Now, shown: &Value, at: &At<'_>) -> Outcome {
        let words = self.secrets.hide(&now.news);
        let mut shown = shown.clone();
        shown["output"] = json!(shorten(&words, 20_000));
        shown["code"] = json!(now.code);
        let seconds = now.ran.as_secs_f32().round();
        let head = match now.code {
            Some(0) => format!("Ended well after {seconds} s."),
            Some(-1) => format!("Stopped after {seconds} s."),
            Some(code) => format!("Ended with exit code {code} after {seconds} s."),
            None => format!("Still running after {seconds} s, as program {id}. Look at it again with check_program, or stop it with stop_program. It is stopped by itself when your answer ends."),
        };
        let said = if words.is_empty() { format!("{head} It wrote nothing.") } else { format!("{head}\n{}", shorten(&words, at.room)) };
        match now.code {
            Some(0) | None => Outcome::done(said, shown),
            Some(_) => Outcome::failed(said, shown),
        }
    }
}

/// The end of what a program writes says most.
fn shorten(text: &str, letters: usize) -> String {
    let all = text.chars().count();
    if all <= letters {
        return text.into();
    }
    let head: String = text.chars().take(letters / 4).collect();
    let tail: String = text.chars().skip(all - letters * 3 / 4).collect();
    format!("{head}\n[... {} letters left out ...]\n{tail}", all - letters)
}

#[async_trait]
impl Tool for Run {
    fn deed(&self) -> Deed {
        Deed::Ran
    }
    fn spec(&self) -> ToolSpec {
        let shell = self.session.runner.as_ref().map_or("", |r| r.shell());
        let about = format!("Runs a command in {shell}, in the project's folder: tests, builds, the app itself, git. It can only write inside the project, has no internet and gets no typed answers. Set internet to true for downloads and for publishing; the person is asked first.");
        let inputs = json!({
            "command": { "type": "string", "description": "The command line" },
            "why": { "type": "string", "description": "What it is for, in a few plain words for a person who does not code" },
            "folder": { "type": "string", "description": "Where to start, from the project's folder" },
            "internet": { "type": "boolean", "description": "True when it needs the internet" },
            "seconds": { "type": "integer", "description": "How long to wait before going on while it still runs. 60 unless given; use about 5 for a server that never ends." },
        });
        spec("run", &about, inputs, &["command", "why"])
    }
    fn starting(&self, inputs: &Value) -> Value {
        json!({ "command": word(inputs, "command"), "why": word(inputs, "why") })
    }
    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let mut shown = self.starting(&inputs);
        let line = word(&inputs, "command").to_string();
        if line.is_empty() {
            return Outcome::failed("Give the command.", shown);
        }
        let Some(runner) = self.session.runner.clone() else {
            return Outcome::failed("Programs can't be run yet. The person can turn this on, on the project's page.", shown);
        };
        let folder = match self.session.folder.find(word(&inputs, "folder")) {
            Ok(p) if p.inside && p.path.is_dir() => p,
            Ok(p) => return Outcome::failed(format!("{} is not a folder of the project.", p.name), shown),
            Err(e) => return Outcome::failed(e, shown),
        };
        let means = means(&line);
        let internet = means.internet || inputs["internet"] == true || inputs["internet"] == "true";
        let secret = means.secret.filter(|s| !self.session.state().allowed.contains(s));
        if internet || means.deletes || secret.is_some() {
            let mut question = shown.clone();
            question["ask"] = json!({ "what": "run", "internet": internet, "deletes": means.deletes, "secret": secret });
            let reply = at.ask(question).await;
            if !reply.yes {
                return Outcome::refused(&reply, shown);
            }
            if let Some(s) = secret {
                self.session.state().allowed.insert(s);
            }
        }
        shown["internet"] = json!(internet);
        let program = Program { line, folder: folder.path, project: self.session.folder.root.clone(), internet, seen: Seen::No };
        // the copy comes first: a program can change anything in the project
        let ready = self.session.change(&shown, at, |_, _| Ok((String::new(), Value::Null))).await;
        if ready.state != crate::tools::StepState::Done {
            return ready;
        }
        if ready.shown["copied"] == true {
            shown["copied"] = json!(true);
        }
        self.secrets.learn(&self.session.folder.root);
        let ready = tokio::task::spawn_blocking(move || runner.command(&program)).await;
        let started = ready.unwrap_or_else(|e| Err(Problem::new("cannot_run").detail(e.to_string()))).and_then(|c| self.session.programs.start(c));
        match started {
            Ok(id) => {
                let seconds = number(&inputs, "seconds").unwrap_or(USUAL).clamp(1, LONGEST);
                self.watch(id, seconds, &shown, at).await
            }
            Err(p) => {
                shown["problem"] = json!(p);
                Outcome::failed(format!("It could not be started. {}", p.detail.unwrap_or_default()), shown)
            }
        }
    }
}

pub struct CheckProgram(pub Arc<Run>);

fn numbered(inputs: &Value) -> Value {
    json!({ "program": number(inputs, "program") })
}

#[async_trait]
impl Tool for CheckProgram {
    fn deed(&self) -> Deed {
        Deed::Looked
    }
    fn spec(&self) -> ToolSpec {
        let inputs = json!({
            "program": { "type": "integer", "description": "Its number" },
            "seconds": { "type": "integer", "description": "How long to wait for it to end. 10 unless given." },
        });
        spec("check_program", "Shows what a program that still runs has written since the last look, and waits for it a while.", inputs, &["program"])
    }
    fn repeats(&self) -> bool {
        true
    }
    fn starting(&self, inputs: &Value) -> Value {
        numbered(inputs)
    }
    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let seconds = number(&inputs, "seconds").unwrap_or(10).clamp(1, LONGEST);
        self.0.watch(number(&inputs, "program").unwrap_or(0), seconds, &numbered(&inputs), at).await
    }
}

pub struct StopProgram(pub Arc<Run>);

#[async_trait]
impl Tool for StopProgram {
    fn deed(&self) -> Deed {
        Deed::Looked
    }
    fn spec(&self) -> ToolSpec {
        spec("stop_program", "Stops a program that still runs.", json!({ "program": { "type": "integer", "description": "Its number" } }), &["program"])
    }
    fn starting(&self, inputs: &Value) -> Value {
        numbered(inputs)
    }
    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let (id, shown) = (number(&inputs, "program").unwrap_or(0), numbered(&inputs));
        match self.0.session.programs.stop(id).await {
            Some(now) => {
                let told = self.0.told(id, now, &shown, at);
                Outcome::done(told.said, told.shown)
            }
            None => Outcome::failed(format!("There is no program {id}."), shown),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downloads_and_publishing_are_recognised() {
        for yes in ["npm install", "npm i three", "cd app; npm ci", "npx vite build", "pip install -r requirements.txt", "py -m pip install x", "git push origin main", "git -C app pull", "cargo add serde", "curl -L https://example.com/a.zip", "yarn", "iwr https://x.org -OutFile a"] {
            assert!(means(yes).internet, "{yes}");
        }
        for no in ["npm test", "npm run build", "git status", "git commit -m 'add install notes'", "cargo test", "curl http://localhost:3000", "curl http://127.0.0.1:5173/", "node install.js", "python app.py", "yarn build"] {
            assert!(!means(no).internet, "{no}");
        }
    }

    #[test]
    fn deleting_is_recognised() {
        for yes in ["rm -rf dist", "del a.txt", "Remove-Item src -Recurse", "npm test; rm a", "git clean -fd", "git reset --hard HEAD~1", "git checkout -- .", "git restore ."] {
            assert!(means(yes).deletes, "{yes}");
        }
        for no in ["npm run rm-old", "git reset HEAD a", "git checkout main", "echo formal", "node del.js", "git status"] {
            assert!(!means(no).deletes, "{no}");
        }
    }

    #[test]
    fn files_with_passwords_are_seen_in_a_command() {
        assert_eq!(means("Get-Content .env").secret.as_deref(), Some(".env"));
        assert_eq!(means("cat ./app/.env.local|sort").secret.as_deref(), Some(".app/.env.local").map(|_| "app/.env.local").map(|_| "./app/.env.local"));
        assert_eq!(means("cat .env.example").secret, None);
        assert_eq!(means("process.env.PORT").secret, None);
    }
}

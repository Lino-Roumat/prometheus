//! What a model can do on GitHub. It only reaches the repository of the project it works in.

use super::bring::{on, To};
use super::folder::Folder;
use super::look::Part;
use super::GitHub;
use crate::agent::{number, spec, word, Session, ROUNDS};
use crate::problem::Problem;
use crate::store::{Project, Repo};
use crate::tools::{At, Outcome, StepState, Tool, ToolSpec, Tools};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;
use tokio::runtime::Handle;

/// What all of them need.
pub struct Desk {
    github: Arc<GitHub>,
    project: Project,
    repo: Repo,
    session: Arc<Session>,
}

pub fn all(github: &Arc<GitHub>, project: &Project, repo: &Repo, session: &Arc<Session>) -> Tools {
    let desk = Arc::new(Desk { github: github.clone(), project: project.clone(), repo: repo.clone(), session: session.clone() });
    vec![Arc::new(List(desk.clone())), Arc::new(Read(desk.clone())), Arc::new(Latest(desk.clone())), Arc::new(Send(desk.clone())), Arc::new(Comment(desk))]
}

/// What the model is told when something did not work.
fn why(p: &Problem) -> String {
    let detail = p.detail.as_deref().unwrap_or("");
    let said = match p.code.as_str() {
        "github_not_connected" | "github_signed_out" => "The person has to connect GitHub again, in Settings under Connectors.",
        "github_not_allowed" => "GitHub does not let Prometheus do this. The person can check in Settings, under Connectors, that this repository was chosen.",
        "github_missing" => "There is nothing like that in this repository, or Prometheus may not see it.",
        "github_busy" => "GitHub takes no more questions for a while. Go on without it, or tell the person to try again later.",
        "github_foreign" => "This pull request comes from someone else's copy of the repository. It can be read, but not brought into the folder.",
        "github_over" => "This pull request is no longer open. Get the main version instead.",
        "github_merged" => "The pull request this folder was on is merged. Use get_latest with \"main\" first: what is new in the folder stays. Then send again, as a new pull request.",
        "github_closed" => "The pull request this folder was on was closed without merging. Ask the person whether to go on with it, or use get_latest with \"main\" and send a new one.",
        "github_too_many" => "Far too many files would be sent. Most likely something was built or downloaded into the project. Add those folders to .gitignore, then try again.",
        "github_workflow" => "GitHub does not let Prometheus change files in .github/workflows. Undo that change and tell the person.",
        "github_half" => "The changes are on GitHub in a branch of their own, but the pull request was not made. Try again with the same title.",
        "github_pushed" => "GitHub received the branch, but the local checkout could not be updated. Check the branch on GitHub before retrying.",
        "github_review_size" => "The full text preview exceeds the 2 MB limit. Split the changes into smaller pull requests.",
        "github_staging" => "A staged edit differs from the working file. Resolve the staging difference in Git first.",
        "github_sensitive" => "A tracked file that may contain passwords changed. Review it locally and exclude the change before sending.",
        "github_sensitive_new" => "A file that may contain passwords is taken out, and there are new files beside it. Send the removal in a pull request of its own. Only .gitignore and files like .env.example may come along.",
        "github_changed" => "The project changed while the person was deciding, so nothing was sent. Look at what is different, then try again.",
        "folder_behind" => "Someone added to this pull request on GitHub. Use get_latest first, then send again.",
        "folder_apart" => "This branch has changes here and other changes on GitHub, and they were not put together. Tell the person. Do not try to repair it by force.",
        "folder_clash" => "Nothing was changed, because files with changes that were not sent are in the way. Send those changes first, or ask the person what to do with them.",
        "folder_unfinished" => "Git is in the middle of something in this folder, such as a merge. It has to be finished or stopped first.",
        "folder_locked" => "Another program is using git in this folder. Try again in a moment.",
        "github_no_copy" => "The folder is no longer a copy of the repository. Tell the person to check it on the project's page.",
        "unreachable" | "timed_out" => "GitHub could not be reached. Tell the person to check the internet connection.",
        _ => return format!("This did not work ({}). {detail}", p.code),
    };
    if detail.is_empty() { said.into() } else { format!("{said} [{detail}]") }
}

fn broke(p: Problem, mut shown: Value) -> Outcome {
    let said = why(&p);
    shown["problem"] = json!(p);
    Outcome::failed(said, shown)
}

fn together(mut a: Value, b: &Value) -> Value {
    if let (Some(a), Some(b)) = (a.as_object_mut(), b.as_object()) {
        a.extend(b.clone());
    }
    a
}

impl Desk {
    fn branch(&self) -> Option<String> {
        Folder::open(Path::new(self.project.folder.as_ref()?), &self.github.data).ok()?.branch()
    }

    /// An answer can go on for long after it began, and the folder may be on another pull request since.
    fn project(&self) -> Project {
        self.github.store.project(&self.project.id).unwrap_or_else(|_| self.project.clone())
    }

    fn hint(&self) -> String {
        let r = &self.repo;
        let branch = self.branch();
        let place = match (on(r, branch.as_deref()), &branch) {
            (Some(p), _) => format!("pull request #{}, \"{}\"", p.number, p.title),
            (None, Some(b)) if *b == r.main => format!("the main version ({b})"),
            (None, Some(b)) => format!("the branch {b}"),
            _ => "an old version".into(),
        };
        format!(
            "The project's folder is a copy of the GitHub repository {}. It is on {place}.\n- All the code is in the folder, so read it there. Use list_github and read_github for issues, pull requests and test results.\n- To begin something new, use get_latest with \"main\" first. To work on a pull request, use get_latest with its number.\n- What you change stays on this PC until open_pull_request sends it, and the person is asked first. Send when the work is done and checked, or when they ask for it. Don't use git commit, git push or gh for this.\n- You can't merge. The person does that on GitHub, so give them the link.",
            r.name
        )
    }

    /// Changes the folder, with the copy for undo made first.
    async fn change(&self, shown: &Value, at: &At<'_>, how: impl FnOnce() -> Result<(String, Value), Problem> + std::marker::Send + 'static) -> Outcome {
        let ready = self.session.change(shown, at, |_, _| Ok((String::new(), Value::Null))).await;
        if ready.state != StepState::Done {
            return ready;
        }
        let mut shown = shown.clone();
        if ready.shown["copied"] == true {
            shown["copied"] = json!(true);
        }
        at.show(shown.clone());
        let trouble = Arc::new(std::sync::Mutex::new(None));
        let (keep, begun) = (trouble.clone(), shown.clone());
        let did = self.session.change(&shown, at, move |_, _| match how() {
            Ok((said, more)) => Ok((said, together(begun, &more))),
            Err(p) => {
                let said = why(&p);
                *keep.lock().unwrap() = Some(p);
                Err(said)
            }
        });
        let did = did.await;
        let trouble = trouble.lock().unwrap().take();
        match trouble {
            Some(p) => broke(p, shown),
            None => did,
        }
    }
}

struct List(Arc<Desk>);

#[async_trait]
impl Tool for List {
    fn spec(&self) -> ToolSpec {
        let inputs = json!({
            "kind": { "type": "string", "enum": ["issues", "pull_requests", "commits"], "description": "What to list" },
            "state": { "type": "string", "enum": ["open", "closed", "all"], "description": "open unless given" },
            "words": { "type": "string", "description": "Only those with these words" },
        });
        spec("list_github", "Lists the issues, the pull requests or the last commits of the project's repository on GitHub.", inputs, &["kind"])
    }
    /// Stands for all of the tools here.
    fn hint(&self) -> String {
        self.0.hint()
    }
    fn rounds(&self) -> usize {
        ROUNDS
    }
    fn alongside(&self) -> bool {
        true
    }
    fn starting(&self, inputs: &Value) -> Value {
        let kind = match word(inputs, "kind") {
            k if k.starts_with("pull") => "pull_requests",
            k if k.starts_with("commit") => "commits",
            _ => "issues",
        };
        json!({ "kind": kind, "words": word(inputs, "words") })
    }
    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let shown = self.starting(&inputs);
        let state = Some(word(&inputs, "state")).filter(|s| ["closed", "all"].contains(s)).unwrap_or("open");
        let (d, words) = (&self.0, word(&inputs, "words"));
        let found = match shown["kind"].as_str() {
            Some("commits") => {
                let branch = d.branch().filter(|_| on(&d.repo, d.branch().as_deref()).is_some()).unwrap_or(d.repo.main.clone());
                d.github.commits(&d.repo, &branch, words, at.room).await
            }
            kind => d.github.issues(&d.repo, kind == Some("pull_requests"), state, words, at.room).await,
        };
        match found {
            Ok((said, more)) => Outcome::done(said, together(shown, &more)),
            Err(p) => broke(p, shown),
        }
    }
}

struct Read(Arc<Desk>);

fn part(inputs: &Value) -> Part {
    match word(inputs, "part") {
        "changes" => Part::Changes,
        "checks" => Part::Checks,
        _ if number(inputs, "number").is_none() => Part::Checks,
        _ => Part::Talk,
    }
}

#[async_trait]
impl Tool for Read {
    fn spec(&self) -> ToolSpec {
        let inputs = json!({
            "number": { "type": "integer", "description": "The number of the issue or pull request. Leave out for the checks of the main version." },
            "part": { "type": "string", "enum": ["talk", "changes", "checks"], "description": "talk: what it is about and what people said. changes: what a pull request changes. checks: how the tests on GitHub went, and why they failed. talk unless given." },
            "file": { "type": "string", "description": "With changes: only this file" },
        });
        spec("read_github", "Reads one issue or pull request of the project's repository on GitHub, or how the tests there went.", inputs, &[])
    }
    fn alongside(&self) -> bool {
        true
    }
    // tests go on while the model works
    fn repeats(&self) -> bool {
        true
    }
    fn starting(&self, inputs: &Value) -> Value {
        json!({ "number": number(inputs, "number"), "part": match part(inputs) { Part::Talk => "talk", Part::Changes => "changes", Part::Checks => "checks" }, "file": word(inputs, "file") })
    }
    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let shown = self.starting(&inputs);
        let (d, n) = (&self.0, number(&inputs, "number").map(|n| n as u64));
        let looked = match (part(&inputs), n) {
            (Part::Talk, Some(n)) => d.github.talk(&d.repo, n, at.room).await,
            (Part::Changes, Some(n)) => d.github.changes(&d.repo, n, word(&inputs, "file"), at.room).await,
            (Part::Checks, n) => d.github.checks(&d.repo, n, at.room).await,
            _ => return Outcome::failed("Give the number of the pull request.", shown),
        };
        match looked {
            Ok((said, more)) => Outcome::done(said, together(shown, &more)),
            Err(p) => broke(p, shown),
        }
    }
}

struct Latest(Arc<Desk>);

#[async_trait]
impl Tool for Latest {
    fn spec(&self) -> ToolSpec {
        let inputs = json!({ "to": { "type": "string", "description": "\"main\" for the main version, or the number of an open pull request. Leave out to stay on the same one." } });
        spec("get_latest", "Brings the newest version from GitHub into the project's folder. Changes in the folder that were not sent stay.", inputs, &[])
    }
    fn repeats(&self) -> bool {
        true
    }
    fn starting(&self, inputs: &Value) -> Value {
        match to(inputs) {
            To::Pull(n) => json!({ "number": n }),
            To::Main => json!({ "main": true }),
            To::Stay => json!({}),
        }
    }
    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let shown = self.starting(&inputs);
        let (github, project, to, runtime) = (self.0.github.clone(), self.0.project(), to(&inputs), Handle::current());
        let bring = move || {
            let b = runtime.block_on(github.latest(&project, to))?;
            let place = match &b.repo.pull {
                Some(p) => format!("pull request #{}, \"{}\"", p.number, p.title),
                None => b.repo.main.clone(),
            };
            let over = b.over.map_or(String::new(), |(n, how)| format!("Pull request #{n}, where it was before, is {how}. "));
            let files = if b.files == 0 { "Nothing was different.".into() } else { format!("{} files are different from before, so read them again before you change them.", b.files) };
            let shown = json!({ "files": b.files, "number": b.repo.pull.as_ref().map(|p| p.number), "title": b.repo.pull.as_ref().map(|p| &p.title), "main": b.repo.pull.is_none() });
            Ok((format!("{over}The folder now holds the newest version of {place}. {files}\nThe last things done there:\n- {}", b.news.join("\n- ")), shown))
        };
        self.0.change(&shown, at, bring).await
    }
}

fn to(inputs: &Value) -> To {
    let asked = word(inputs, "to").trim_start_matches('#').to_lowercase();
    match asked.parse().ok().or(number(inputs, "to").map(|n| n as u64)) {
        Some(n) => To::Pull(n),
        None if asked.is_empty() => To::Stay,
        None => To::Main,
    }
}

struct Send(Arc<Desk>);

#[async_trait]
impl Tool for Send {
    fn spec(&self) -> ToolSpec {
        let inputs = json!({
            "title": { "type": "string", "description": "What it does, in a few words" },
            "about": { "type": "string", "description": "What changed, why, and how it was checked. Plain words, Markdown is fine." },
        });
        spec("open_pull_request", "Sends everything that changed in the project's folder to GitHub as a pull request. When the folder is on an open one, it adds to that one. The person sees it first and decides.", inputs, &["title", "about"])
    }
    // the same words can be right again after a repair
    fn repeats(&self) -> bool {
        true
    }
    fn starting(&self, inputs: &Value) -> Value {
        json!({ "title": word(inputs, "title") })
    }
    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let mut shown = self.starting(&inputs);
        let (title, about) = (word(&inputs, "title").to_string(), word(&inputs, "about").to_string());
        if title.is_empty() || title.contains('\n') {
            return Outcome::failed("Give a title of one line.", shown);
        }
        let (github, project) = (self.0.github.clone(), self.0.project());
        let ready = match github.prepare(&project).await {
            Ok(r) => r,
            Err(p) => return broke(p, shown),
        };
        let files = &ready.bundle.files;
        let kept = match ready.bundle.kept.join(", ") {
            k if k.is_empty() => k,
            k => format!(" These were left out, because they may hold passwords: {k}. They belong in .gitignore."),
        };
        if files.is_empty() {
            return Outcome::failed(format!("There is nothing to send: the folder is the same as on GitHub.{kept}"), shown);
        }
        (shown["files"], shown["repo"]) = (json!(files.len()), json!(ready.repo.name));
        shown["adds"] = json!(ready.adds.as_ref().map(|p| p.number));
        let mut question = shown.clone();
        question["ask"] = json!({ "what": "pull_request", "private": ready.repo.private, "about": about, "to": ready.adds, "files": files, "kept": ready.bundle.kept });
        let reply = at.ask(question).await;
        if !reply.yes {
            return Outcome::refused(&reply, shown);
        }
        let runtime = Handle::current();
        let send = move || {
            let adds = ready.adds.is_some();
            let sent = github.send(&project.id, ready, &title, &about, &runtime)?;
            let what = if adds { format!("This was added to pull request #{}", sent.pull.number) } else { format!("Pull request #{} is open", sent.pull.number) };
            let said = format!("{what}: {}. The folder is on it now, so what you change and send next is added to it. Give the person the link. They merge it on GitHub.{kept}", sent.url);
            Ok((said, json!({ "number": sent.pull.number, "url": sent.url, "sent": true })))
        };
        self.0.change(&shown, at, send).await
    }
}

struct Comment(Arc<Desk>);

#[async_trait]
impl Tool for Comment {
    fn spec(&self) -> ToolSpec {
        let inputs = json!({
            "text": { "type": "string", "description": "What to write. Markdown is fine." },
            "number": { "type": "integer", "description": "The issue or pull request to write under. Leave out to open a new issue." },
            "title": { "type": "string", "description": "The title of a new issue" },
        });
        spec("comment_on_github", "Writes a comment under an issue or a pull request, or opens a new issue. It appears in the person's name, so they see it first and decide.", inputs, &["text"])
    }
    fn starting(&self, inputs: &Value) -> Value {
        json!({ "number": number(inputs, "number"), "title": word(inputs, "title") })
    }
    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let mut shown = self.starting(&inputs);
        let (d, n, title, text) = (&self.0, number(&inputs, "number").map(|n| n as u64), word(&inputs, "title"), word(&inputs, "text"));
        if text.is_empty() || (n.is_none() && title.is_empty()) {
            return Outcome::failed("Give the text, and either the number to write under or the title of a new issue.", shown);
        }
        shown["repo"] = json!(d.repo.name);
        shown["new"] = json!(n.is_none());
        if let Some(n) = n {
            match d.github.under(&d.repo, n).await {
                Ok(u) => (shown["title"], shown["pull"]) = (json!(u.title), json!(u.pull)),
                Err(p) => return broke(p, shown),
            }
        }
        let mut question = shown.clone();
        question["ask"] = json!({ "what": "comment", "private": d.repo.private, "about": text });
        let reply = at.ask(question).await;
        if !reply.yes {
            return Outcome::refused(&reply, shown);
        }
        // once begun it ends, so that it is never unclear whether it was written
        let (github, repo, title, text) = (d.github.clone(), d.repo.clone(), title.to_string(), text.to_string());
        let made = tokio::spawn(async move {
            match n {
                Some(n) => github.comment(&repo, n, &text).await,
                None => github.new_issue(&repo, &title, &text).await,
            }
        });
        match made.await.unwrap_or_else(|e| Err(Problem::new("github_trouble").detail(e.to_string()))) {
            Ok(more) => Outcome::done(format!("It is on GitHub: {}", more["url"].as_str().unwrap_or("")), together(together(shown, &more), &json!({ "sent": true }))),
            Err(p) => broke(p, shown),
        }
    }
}

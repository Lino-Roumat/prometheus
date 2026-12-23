//! Tools that only look: listing, reading and finding.

use super::place::{is_secret, slashes};
use super::session::Session;
use super::text::{Text, BIGGEST};
use crate::tools::{At, Outcome, Tool, ToolSpec};
use async_trait::async_trait;
use ignore::WalkBuilder;
use regex::RegexBuilder;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Enough for a long task. A model that needs more is most likely lost, and can be told to go on.
pub const ROUNDS: usize = 120;
/// Folders nobody means when they ask what is in a project.
const NOISE: &[&str] = &[".git", "node_modules", "target", "__pycache__", ".venv", "venv", ".next", ".svelte-kit", ".gradle"];

pub fn word<'a>(inputs: &'a Value, name: &str) -> &'a str {
    inputs[name].as_str().unwrap_or("").trim()
}

/// Models write numbers as text now and then.
pub fn number(inputs: &Value, name: &str) -> Option<usize> {
    let v = &inputs[name];
    v.as_u64().or_else(|| v.as_f64().map(|f| f.max(0.0) as u64)).or_else(|| v.as_str()?.trim().parse().ok()).map(|n| n as usize)
}

pub fn spec(name: &'static str, about: &str, inputs: Value, required: &[&str]) -> ToolSpec {
    ToolSpec { name, about: about.into(), inputs: json!({ "type": "object", "properties": inputs, "required": required }) }
}

/// Every file and folder worth showing, by name. What the project tells git to ignore is left out.
fn walk(from: &Path, deep: Option<usize>) -> impl Iterator<Item = (PathBuf, bool)> {
    let walk = WalkBuilder::new(from)
        .hidden(false)
        .require_git(false)
        .follow_links(false)
        .max_depth(deep)
        .sort_by_file_name(|a, b| a.cmp(b))
        .filter_entry(|e| e.depth() == 0 || !(e.file_type().is_some_and(|t| t.is_dir()) && NOISE.contains(&e.file_name().to_string_lossy().as_ref())))
        .build();
    walk.flatten().filter(|e| e.depth() > 0).map(|e| (e.path().to_path_buf(), e.file_type().is_some_and(|t| t.is_dir())))
}

/// "src/**/*.ts" and "*.md" as people write them. Without a "/" it fits in every folder.
fn pattern(p: &str) -> Result<Option<ignore::overrides::Override>, String> {
    let p = p.trim().trim_start_matches("./");
    if p.is_empty() || p == "*" || p == "**" || p == "**/*" {
        return Ok(None);
    }
    let mut b = ignore::overrides::OverrideBuilder::new("");
    b.add(p).and_then(|b| b.build()).map(Some).map_err(|_| format!("\"{p}\" is not a pattern. Write one like *.ts or src/**/*.css."))
}

async fn work<T: Send + 'static>(how: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tokio::task::spawn_blocking(how).await.unwrap_or_else(|e| Err(format!("This failed inside Prometheus: {e}")))
}

pub struct ListFiles(pub Arc<Session>);

#[async_trait]
impl Tool for ListFiles {
    fn spec(&self) -> ToolSpec {
        let inputs = json!({
            "folder": { "type": "string", "description": "Where to look, from the project's folder. Leave out for the whole project." },
            "pattern": { "type": "string", "description": "Only files that fit, such as *.ts or src/**/*.css" },
        });
        spec("list_files", "Lists the files and folders of the project. Files that git ignores are left out.", inputs, &[])
    }
    /// Stands for all of the agent's tools.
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
        json!({ "path": word(inputs, "folder"), "pattern": word(inputs, "pattern") })
    }
    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let mut shown = self.starting(&inputs);
        let place = match self.0.open(word(&inputs, "folder"), &shown, at).await {
            Ok(p) => p,
            Err(end) => return end,
        };
        let (wanted, room, root) = (word(&inputs, "pattern").to_string(), at.room, place.path.clone());
        if !root.is_dir() {
            return Outcome::failed(format!("{} is not a folder of the project.", place.name), shown);
        }
        let found = work(move || {
            let only = pattern(&wanted)?;
            // a large project is shown from the top, as deep as there is room for
            let mut best = (vec![], None);
            for deep in [Some(1), Some(2), Some(3), Some(4), Some(6), Some(10), None] {
                let deep = if only.is_some() { None } else { deep };
                let mut size = 0;
                let mut all = vec![];
                for (path, dir) in walk(&root, deep) {
                    let short = path.strip_prefix(&root).unwrap_or(&path);
                    if only.as_ref().is_some_and(|o| dir || !o.matched(short, dir).is_whitelist()) {
                        continue;
                    }
                    size += short.as_os_str().len() + 2;
                    if size > room && !(all.is_empty() || deep == Some(1) || only.is_some()) {
                        return Ok(best);
                    }
                    if size > room * 2 {
                        all.push("[... and more. Give a folder or a pattern to see the rest.]".to_string());
                        return Ok((all, deep));
                    }
                    all.push(format!("{}{}", slashes(short), if dir { "/" } else { "" }));
                }
                if deep.is_none() || (best.1.is_some() && all.len() == best.0.len()) {
                    return Ok((all, None));
                }
                best = (all, deep);
            }
            Ok(best)
        });
        match found.await {
            Err(e) => Outcome::failed(e, shown),
            Ok((all, _)) if all.is_empty() => Outcome::done("Nothing is there yet.", shown),
            Ok((all, deep)) => {
                shown["count"] = json!(all.iter().filter(|f| !f.ends_with('/')).count());
                let more = deep.map_or(String::new(), |d| format!("\n[Only {d} folders deep. Give a folder to see what is in it.]"));
                Outcome::done(format!("{}{more}", all.join("\n")), shown)
            }
        }
    }
}

pub struct ReadFile(pub Arc<Session>);

#[async_trait]
impl Tool for ReadFile {
    fn spec(&self) -> ToolSpec {
        let inputs = json!({
            "path": { "type": "string", "description": "The file, from the project's folder" },
            "from_line": { "type": "integer", "description": "The first line to read, for long files" },
            "lines": { "type": "integer", "description": "How many lines to read" },
        });
        spec("read_file", "Reads a text file. Long files come in parts.", inputs, &["path"])
    }
    fn alongside(&self) -> bool {
        true
    }
    fn starting(&self, inputs: &Value) -> Value {
        json!({ "path": word(inputs, "path") })
    }
    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let mut shown = self.starting(&inputs);
        if word(&inputs, "path").is_empty() {
            return Outcome::failed("Give the path of the file.", shown);
        }
        let place = match self.0.open(word(&inputs, "path"), &shown, at).await {
            Ok(p) => p,
            Err(end) => return end,
        };
        let (p, n) = (place.path.clone(), place.name.clone());
        let words = match work(move || Text::read(&p, &n)).await {
            Ok(t) => t.words,
            Err(e) => return Outcome::failed(e, shown),
        };
        if place.inside {
            Session::remember(&mut self.0.state(), &place, &words);
        }
        let lines: Vec<&str> = words.lines().collect();
        if lines.is_empty() {
            return Outcome::done(format!("{} is empty.", place.name), shown);
        }
        let from = number(&inputs, "from_line").unwrap_or(1).clamp(1, lines.len());
        let most = number(&inputs, "lines").filter(|n| *n > 0).unwrap_or(usize::MAX);
        let mut size = 0;
        let part: Vec<&str> = lines[from - 1..].iter().take(most).take_while(|l| { let first = size == 0; size += l.len() + 1; first || size <= at.room }).copied().collect();
        let to = from + part.len() - 1;
        let mut text = part.join("\n");
        if text.len() > at.room * 2 {
            text = text.chars().take(at.room).collect::<String>() + " [... this line goes on]";
        }
        (shown["from"], shown["to"], shown["of"]) = (json!(from), json!(to), json!(lines.len()));
        let whole = from == 1 && to == lines.len();
        let head = if whole { place.name.clone() } else { format!("{}, lines {from} to {to} of {}", place.name, lines.len()) };
        let more = if to < lines.len() { format!("\n[Read on with from_line {}]", to + 1) } else { String::new() };
        Outcome::done(format!("{head}:\n{text}{more}"), shown)
    }
}

pub struct FindText(pub Arc<Session>);

#[async_trait]
impl Tool for FindText {
    fn spec(&self) -> ToolSpec {
        let inputs = json!({
            "text": { "type": "string", "description": "The words to look for" },
            "folder": { "type": "string", "description": "Where to look. Leave out for the whole project." },
            "pattern": { "type": "string", "description": "Only in files that fit, such as *.ts" },
            "regex": { "type": "boolean", "description": "Set to true when text is a regular expression" },
        });
        spec("find_text", "Finds words in the files of the project, and gives the file, the line number and the line.", inputs, &["text"])
    }
    fn alongside(&self) -> bool {
        true
    }
    fn starting(&self, inputs: &Value) -> Value {
        json!({ "text": word(inputs, "text"), "path": word(inputs, "folder") })
    }
    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let mut shown = self.starting(&inputs);
        let place = match self.0.open(word(&inputs, "folder"), &shown, at).await {
            Ok(p) => p,
            Err(end) => return end,
        };
        let asked = inputs["text"].as_str().unwrap_or("").to_string();
        if asked.trim().is_empty() {
            return Outcome::failed("Give the text to look for.", shown);
        }
        let as_regex = inputs["regex"] == true || inputs["regex"] == "true";
        let (wanted, room) = (word(&inputs, "pattern").to_string(), at.room);
        let (from, root) = (place.path.clone(), if place.inside { self.0.folder.root.clone() } else { place.path.clone() });
        let found = work(move || {
            let only = pattern(&wanted)?;
            let source = if as_regex { asked } else { regex::escape(&asked) };
            // capital letters only count when some were asked for
            let same_case = source.chars().any(char::is_uppercase);
            let look = RegexBuilder::new(&source).case_insensitive(!same_case).size_limit(1 << 20).build().map_err(|e| format!("This is not a regular expression: {e}"))?;
            let (mut out, mut hits, mut files, mut secret) = (String::new(), 0, 0, vec![]);
            let files_in = if from.is_file() { vec![(from.clone(), false)] } else { walk(&from, None).collect() };
            for (path, _) in files_in.into_iter().filter(|(_, dir)| !dir) {
                let name = slashes(path.strip_prefix(&root).unwrap_or(&path));
                if only.as_ref().is_some_and(|o| !o.matched(&name, false).is_whitelist()) || path.metadata().is_ok_and(|m| m.len() > BIGGEST / 4) {
                    continue;
                }
                if is_secret(&name) {
                    secret.push(name);
                    continue;
                }
                let Ok(text) = Text::read(&path, &name) else { continue };
                let before = hits;
                for (n, line) in text.words.lines().enumerate().filter(|(_, l)| look.is_match(l)) {
                    hits += 1;
                    if out.len() < room {
                        let short: String = line.trim().chars().take(240).collect();
                        out.push_str(&format!("{name}:{}: {short}\n", n + 1));
                    }
                }
                files += (hits > before) as usize;
            }
            Ok((out, hits, files, secret))
        });
        let (mut out, hits, files, secret) = match found.await {
            Ok(f) => f,
            Err(e) => return Outcome::failed(e, shown),
        };
        (shown["count"], shown["files"]) = (json!(hits), json!(files));
        if hits == 0 {
            out = "Nothing was found.\n".into();
        } else if out.lines().count() < hits {
            out.push_str(&format!("[{hits} lines in {files} files fit. These are the first.]\n"));
        }
        if !secret.is_empty() {
            out.push_str(&format!("[Not looked at, because they may hold passwords: {}]", secret.join(", ")));
        }
        Outcome::done(out.trim_end(), shown)
    }
}

//! Everything in one zip: pages anyone can read, the attached files, and one complete file for other programs.

use crate::cards;
use crate::problem::{Problem, Result};
use crate::store::{Kind, Memory, Message, Project, Store, JOB};
use crate::web;
use serde_json::json;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use zip::{write::SimpleFileOptions, ZipWriter};

/// A name Windows accepts for a file, not used before.
fn file_name(wanted: &str, ending: &str, used: &mut HashSet<String>) -> String {
    let clean: String = wanted.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { ' ' } else { c }).take(80).collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean = match clean.trim_matches(['.', ' ']) {
        "" => "Untitled",
        c => c,
    };
    let mut name = format!("{clean}{ending}");
    let mut n = 2;
    while !used.insert(name.to_lowercase()) {
        name = format!("{clean} ({n}){ending}");
        n += 1;
    }
    name
}

/// `giver` is what the chat is called that gave this one a job.
fn page(title: &str, giver: &str, messages: &[Message]) -> String {
    let mut out = format!("# {title}\n");
    let mut known = vec![];
    for m in messages {
        let who = match m.written_by.as_deref() {
            Some(JOB) => giver,
            Some(_) => "Prometheus",
            None if m.role == "user" => "You",
            None => m.model_name.as_deref().unwrap_or("Answer"),
        };
        out.push_str(&format!("\n## {who}\n\n"));
        for b in m.brings.iter().filter(|b| b.answer.is_some()) {
            out.push_str(&format!("*Result of the thread: {}*\n\n", b.name));
        }
        for f in &m.files {
            out.push_str(&format!("*Attached: {}*\n\n", f.name));
        }
        out.push_str(&cards::page(&m.steps));
        out.push_str(m.body.trim());
        out.push('\n');
        let sources = web::under(&m.steps, &m.body, &mut known);
        if !sources.is_empty() {
            let lines: String = sources.iter().map(|s| format!("- [{}] {}: {}\n", s.n, s.title, s.url)).collect();
            out.push_str(&format!("\nSources:\n\n{lines}"));
        }
    }
    out
}

fn facts(all: &[Memory], projects: &[Project]) -> String {
    let mut groups = vec![("About you".to_string(), Kind::You, None), ("How you like answers".to_string(), Kind::Answers, None)];
    groups.extend(projects.iter().map(|p| (p.name.clone(), Kind::Project, Some(p.id.as_str()))));
    let mut out = String::from("# What Prometheus remembers\n");
    for (title, kind, project) in groups {
        let lines: String = all.iter().filter(|m| m.kind == kind && m.project_id.as_deref() == project).map(|m| format!("- {}\n", m.text)).collect();
        if !lines.is_empty() {
            out.push_str(&format!("\n## {title}\n\n{lines}"));
        }
    }
    out
}

fn zip_error(e: impl std::fmt::Display) -> Problem {
    Problem::new("files").detail(e.to_string())
}

/// Returns how many chats were written.
pub fn write(store: &Store, to: &Path) -> Result<usize> {
    let part = to.with_extension("part");
    let result = write_all(store, &part).and_then(|n| {
        fs::rename(&part, to)?;
        Ok(n)
    });
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}

fn write_all(store: &Store, to: &Path) -> Result<usize> {
    let mut zip = ZipWriter::new(File::create(to)?);
    let mut add = |name: String, data: &[u8]| -> Result<()> {
        zip.start_file(name, SimpleFileOptions::default().large_file(data.len() > u32::MAX as usize)).map_err(zip_error)?;
        zip.write_all(data).map_err(Problem::from)
    };
    let (mut pages, mut folders) = (HashSet::new(), HashSet::new());
    let mut attached = vec![];
    let mut all = vec![];
    let chats = store.chats()?;
    for chat in &chats {
        let giver = chats.iter().find(|c| chat.parent.as_ref() == Some(&c.id)).filter(|c| !c.main).map_or("The main chat", |c| &c.title);
        add(format!("Chats/{}", file_name(&chat.title, ".md", &mut pages)), page(&chat.title, giver, &store.messages(&chat.id)?).as_bytes())?;
        let messages = store.all_messages(&chat.id)?;
        attached.extend(messages.iter().flat_map(|m| m.files.clone()));
        all.push(json!({ "chat": chat, "messages": messages }));
    }
    let mut done = HashSet::new();
    attached.retain(|f| done.insert(f.id.clone()));
    let mut groups = vec![("Files".to_string(), attached)];
    let projects = store.projects()?;
    for p in &projects {
        let folder = format!("Projects/{}", file_name(&p.name, "", &mut folders));
        if !p.instructions.is_empty() {
            add(format!("{folder}/Instructions.md"), p.instructions.as_bytes())?;
        }
        groups.push((format!("{folder}/Files"), p.files.clone()));
    }
    for (folder, files) in groups {
        let mut used = HashSet::new();
        for f in files {
            let file = store.file(&f.id)?;
            let (stem, ending) = f.name.rsplit_once('.').map_or((f.name.as_str(), String::new()), |(s, e)| (s, format!(".{e}")));
            // the words of a PDF or a zip are kept, not the PDF or the zip
            let ending = if file.zip.is_some() || file.text.is_some() && file.mime == "application/pdf" { format!("{ending}.txt") } else { ending };
            let words = file.zip.map(|z| z.page()).or(file.text);
            let data = file.data.or(words.map(String::into_bytes)).unwrap_or_default();
            add(format!("{folder}/{}", file_name(stem, &ending, &mut used)), &data)?;
        }
    }
    let memory = store.memories()?;
    if !memory.is_empty() {
        add("Memory.md".into(), facts(&memory, &projects).as_bytes())?;
    }
    add("everything.json".into(), serde_json::to_string_pretty(&json!({ "format": 1, "chats": all, "projects": projects, "memory": memory, "creations": store.creations()?, "settings": store.settings()? }))?.as_bytes())?;
    zip.finish().map_err(zip_error)?;
    Ok(chats.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_work_on_windows() {
        let mut used = HashSet::new();
        assert_eq!(file_name("Why? a/b: \"c\"", ".md", &mut used), "Why a b c.md");
        assert_eq!(file_name("why a b c", ".md", &mut used), "why a b c (2).md");
        assert_eq!(file_name("...", ".md", &mut used), "Untitled.md");
    }
}

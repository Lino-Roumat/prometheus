//! Naming a chat. The first question names it at once; a local model may then suggest something shorter.

use crate::models::Route;
use crate::wire::{self, Piece, Request, Turn};
use std::time::Duration;

pub fn from_question(text: &str, file: Option<&str>) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).or(file).unwrap_or("");
    let line = line.trim_start_matches(['#', '>', '-', '*', ' ']);
    if line.chars().count() <= 48 {
        return line.to_string();
    }
    let cut: String = line.chars().take(48).collect();
    // end on a whole word
    let end = cut.rfind(' ').filter(|n| *n > 20).unwrap_or(cut.len());
    format!("{}…", cut[..end].trim_end_matches([',', '.', ';', ':', ' ']))
}

fn tidy(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    let line = line.trim_start_matches("Title:").trim_matches(|c: char| c.is_whitespace() || "\"'`*#.“”«»".contains(c));
    let n = line.chars().count();
    (2..=60).contains(&n).then(|| line.to_string())
}

pub async fn suggest(route: &Route, key: Option<String>, effort: Option<String>, question: &str, answer: &str) -> Option<String> {
    let start = |t: &str| t.chars().take(1500).collect::<String>();
    let text = format!("Name this conversation in two to five words, in its own language. Reply with the name only.\n\nQuestion: {}\n\nAnswer: {}", start(question), start(answer));
    let request = Request {
        dialect: route.dialect,
        url: route.url.clone(),
        key,
        model: route.model.clone(),
        turns: vec![Turn::new("user", text)],
        effort,
        memory: route.ask_memory,
        max_tokens: Some(300),
        temperature: None,
        tools: vec![],
        no_more_tools: false,
    };
    let mut out = String::new();
    let mut on = |p| {
        if let Piece::Text(t) = p {
            out.push_str(&t);
        }
    };
    tokio::time::timeout(Duration::from_secs(45), wire::stream(&request, &mut on)).await.ok()?.ok()?;
    tidy(&out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_makes_a_short_name() {
        assert_eq!(from_question("\n  How do tides work?\nmore", None), "How do tides work?");
        assert_eq!(from_question("  ", Some("notes.pdf")), "notes.pdf");
        let long = from_question("The water in my shader looks like a flat sheet that slides, how do I fix it", None);
        assert_eq!(long, "The water in my shader looks like a flat sheet…");
        from_question(&"é".repeat(200), None);
    }

    #[test]
    fn suggestions_are_cleaned_or_ignored() {
        assert_eq!(tidy("\n\"Softer water waves.\"\n").as_deref(), Some("Softer water waves"));
        assert_eq!(tidy("Title: Tides").as_deref(), Some("Tides"));
        assert_eq!(tidy(""), None);
        assert_eq!(tidy(&"word ".repeat(40)), None);
    }
}

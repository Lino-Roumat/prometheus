//! What a project adds to a question: its instructions and its files. When the files are longer than the
//! model's memory, the parts that share words with the question are chosen, and the person is told.

use super::fit::{self, tokens, PICTURE};
use crate::models::Model;
use crate::problem::Result;
use crate::store::{FilesLeft, Project, Store};
use crate::wire::{Picture, Turn};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::collections::{BTreeSet, HashSet};

/// A part is about this many letters, cut at the end of a line where possible.
const PART: usize = 1200;

struct Part {
    file: usize,
    text: String,
}

pub fn file_block(name: &str, text: &str) -> String {
    format!("<file name=\"{}\">\n{}\n</file>\n\n", name.replace('"', "'"), text.trim_end())
}

/// `asked` is the words of the question, without what is attached to it.
pub fn add(turns: &mut [Turn], store: &Store, p: &Project, model: &Model, memory: Option<u64>, asked: &str) -> Result<FilesLeft> {
    let system = &mut turns[0].text;
    system.push_str(&format!("\n\nThis chat is part of the person's project \"{}\".", p.name));
    if !p.about.is_empty() {
        system.push_str(&format!(" It is about: {}", p.about));
    }
    if !p.instructions.is_empty() {
        system.push_str(&format!("\n\nTheir instructions for every chat in it:\n{}", p.instructions));
    }
    let mut left = FilesLeft::default();
    if p.files.is_empty() {
        return Ok(left);
    }
    let (mut texts, mut pictures) = (vec![], vec![]);
    for f in &p.files {
        let file = store.file(&f.id)?;
        match (file.text, file.data) {
            (Some(t), _) => texts.push((f.name.clone(), t)),
            (_, Some(data)) if model.vision => pictures.push(Picture { mime: file.mime, base64: STANDARD.encode(data) }),
            _ => left.pictures += 1,
        }
    }
    let last = turns.len() - 1;
    // files take at most half, so the conversation keeps room too
    let mut room = memory.map(|m| {
        let all = fit::room(m);
        (all / 2).min(all.saturating_sub(fit::cost(&turns[0]) + fit::cost(&turns[last])))
    });
    if let Some(r) = &mut room {
        let fitting = pictures.len().min((*r / 2 / PICTURE) as usize);
        left.pictures += (pictures.len() - fitting) as i64;
        pictures.truncate(fitting);
        *r -= PICTURE * fitting as u64;
    }
    let whole: String = texts.iter().map(|(n, t)| file_block(n, t)).collect();
    if room.is_none_or(|r| tokens(&whole) <= r) {
        // always the same words at the start, so a local model does not read them again each time
        if !whole.is_empty() {
            turns[0].text.push_str(&format!("\n\nThe project's files:\n\n{}", whole.trim_end()));
        }
    } else {
        let (chosen, partial) = choose(&texts, asked, room.unwrap_or(0));
        left.partial = partial;
        let names: Vec<&str> = texts.iter().map(|(n, _)| n.as_str()).collect();
        turns[0].text.push_str(&format!("\n\nThe project's files are {}. They are too long to read at once, so only parts of them come with the question. Say so when the answer may be in a part you were not given.", names.join(", ")));
        turns[last].text.insert_str(0, &chosen);
    }
    turns[last].pictures.extend(pictures);
    Ok(left)
}

fn words(text: &str) -> HashSet<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 2).map(String::from).collect()
}

fn parts(texts: &[(String, String)]) -> Vec<Part> {
    let mut out = vec![];
    for (file, (_, text)) in texts.iter().enumerate() {
        let mut part = String::new();
        for line in text.split_inclusive('\n') {
            if !part.is_empty() && part.len() + line.len() > PART {
                out.push(Part { file, text: std::mem::take(&mut part) });
            }
            // a file without line ends is still cut
            for c in line.chars() {
                part.push(c);
                if part.len() >= PART * 2 {
                    out.push(Part { file, text: std::mem::take(&mut part) });
                }
            }
        }
        if !part.trim().is_empty() {
            out.push(Part { file, text: part });
        }
    }
    out
}

/// The best parts that fit of each text, and whether something of it is missing.
fn pick(texts: &[(String, String)], asked: &str, room: u64) -> Vec<(String, bool)> {
    let all = parts(texts);
    let have: Vec<HashSet<String>> = all.iter().map(|p| words(&p.text)).collect();
    let named: Vec<HashSet<String>> = texts.iter().map(|(n, _)| words(n)).collect();
    let mut score = vec![0f64; all.len()];
    for w in words(asked) {
        let hits = have.iter().filter(|h| h.contains(&w)).count();
        // a word found everywhere says little
        let worth = (1.0 + all.len() as f64 / (hits as f64 + 1.0)).ln();
        for (n, p) in all.iter().enumerate() {
            if have[n].contains(&w) {
                score[n] += worth;
            }
            if named[p.file].contains(&w) {
                score[n] += worth / 2.0;
            }
        }
    }
    let place: Vec<usize> = all.iter().enumerate().map(|(n, p)| n - all.iter().position(|q| q.file == p.file).unwrap_or(n)).collect();
    let mut order: Vec<usize> = (0..all.len()).collect();
    // with no better reason, the beginning of each file comes first
    order.sort_by(|a, b| score[*b].total_cmp(&score[*a]).then(place[*a].cmp(&place[*b])).then(a.cmp(b)));
    let (mut taken, mut used) = (BTreeSet::new(), 0);
    for n in order {
        let cost = tokens(&all[n].text) + 20;
        if used + cost <= room {
            used += cost;
            taken.insert(n);
        }
    }
    let one = |file: usize| {
        let of_file: Vec<usize> = (0..all.len()).filter(|n| all[*n].file == file).collect();
        let mut text = String::new();
        let mut gap = false;
        for n in &of_file {
            if taken.contains(n) {
                if gap {
                    text.push_str("[...]\n");
                }
                text.push_str(&all[*n].text);
            }
            gap = !taken.contains(n);
        }
        if gap && !text.is_empty() {
            text.push_str("\n[...]");
        }
        (text, of_file.iter().any(|n| !taken.contains(n)))
    };
    (0..texts.len()).map(one).collect()
}

/// The best parts of the files, in their order, and how many files are not complete.
fn choose(texts: &[(String, String)], asked: &str, room: u64) -> (String, i64) {
    let picked = pick(texts, asked, room);
    let partial = picked.iter().filter(|(_, part)| *part).count() as i64;
    (texts.iter().zip(&picked).filter(|(_, (t, _))| !t.is_empty()).map(|((name, _), (t, _))| file_block(name, t)).collect(), partial)
}

/// The parts of one long text that are closest to a question, and whether something was left out.
pub fn closest(text: &str, asked: &str, room: u64) -> (String, bool) {
    if tokens(text) <= room {
        return (text.into(), false);
    }
    pick(&[(String::new(), text.into())], asked, room).remove(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn long(word: &str) -> String {
        (0..200).map(|n| format!("line {n} of filler text that says nothing useful\n{}", if n == 150 { format!("the {word} is here\n") } else { String::new() })).collect()
    }

    #[test]
    fn the_part_with_the_asked_words_is_chosen() {
        let texts = vec![("a.md".into(), long("lighthouse")), ("b.md".into(), long("harbour"))];
        let (text, partial) = choose(&texts, "Which harbour?", 900);
        assert!(text.contains("the harbour is here") && text.contains("[...]"));
        assert!(!text.contains("lighthouse"));
        assert_eq!(partial, 2);
        assert!(tokens(&text) < 1000);
    }

    #[test]
    fn without_a_match_each_file_gives_its_beginning() {
        let texts = vec![("a.md".into(), long("x")), ("b.md".into(), long("y"))];
        let (text, _) = choose(&texts, "???", 900);
        assert_eq!(text.matches("line 0 of").count(), 2);
    }

    #[test]
    fn text_without_line_ends_is_cut_too() {
        assert!(parts(&[("a".into(), "é".repeat(10_000))]).len() > 5);
    }
}

//! Files for a model: all their words, or the parts that share words with the question when they are longer
//! than the model's memory.

use super::fit::tokens;
use crate::store::StoredFile;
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

/// All the words of these files. Of a zip, also what could not be read.
pub fn whole(files: &[StoredFile]) -> String {
    let one = |f: &StoredFile| {
        let missing = f.zip.as_ref().map(|z| z.missing()).filter(|m| !m.is_empty()).map(|m| format!("[About {}: {m}]\n\n", f.info.name));
        missing.into_iter().chain(f.texts().iter().map(|(name, text)| file_block(name, text))).collect::<String>()
    };
    files.iter().map(one).collect()
}

/// The names of these files, and what is in those that are zips, for a model that gets only parts of them.
pub fn named(files: &[StoredFile]) -> (String, String) {
    let names: Vec<&str> = files.iter().map(|f| f.info.name.as_str()).collect();
    let inside = files.iter().filter_map(|f| f.zip.as_ref().map(|z| format!(" In {} there are: {}. {}", f.info.name, z.names(), z.missing()).trim_end().to_string()));
    (names.join(", "), inside.collect())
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
        let cost = tokens(&all[n].text) + tokens(&texts[all[n].file].0) + 20;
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
pub fn choose(files: &[StoredFile], asked: &str, room: u64) -> (String, i64) {
    let texts: Vec<Vec<(String, String)>> = files.iter().map(StoredFile::texts).collect();
    let owners: Vec<usize> = texts.iter().enumerate().flat_map(|(n, t)| vec![n; t.len()]).collect();
    let texts: Vec<(String, String)> = texts.into_iter().flatten().collect();
    let picked = pick(&texts, asked, room);
    let partial: BTreeSet<usize> = owners.iter().zip(&picked).filter(|(_, (_, part))| *part).map(|(n, _)| *n).collect();
    let blocks = texts.iter().zip(&picked).filter(|(_, (t, _))| !t.is_empty()).map(|((name, _), (t, _))| file_block(name, t));
    (blocks.collect(), partial.len() as i64)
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
    use crate::store::FileInfo;
    use serde_json::json;

    fn file(name: &str, text: &str) -> StoredFile {
        let info = FileInfo { id: name.into(), name: name.into(), kind: "text".into(), size: 0, ..FileInfo::default() };
        StoredFile { info, mime: "text/plain".into(), text: Some(text.into()), data: None, zip: None }
    }

    fn zip(name: &str, files: &[(&str, &str)]) -> StoredFile {
        let files: Vec<_> = files.iter().map(|(n, t)| json!({ "name": n, "text": t })).collect();
        StoredFile { text: None, zip: serde_json::from_value(json!({ "files": files, "left": ["logo.png"] })).unwrap(), ..file(name, "") }
    }

    fn long(word: &str) -> String {
        (0..200).map(|n| format!("line {n} of filler text that says nothing useful\n{}", if n == 150 { format!("the {word} is here\n") } else { String::new() })).collect()
    }

    #[test]
    fn the_part_with_the_asked_words_is_chosen() {
        let files = [file("a.md", &long("lighthouse")), file("b.md", &long("harbour"))];
        let (text, partial) = choose(&files, "Which harbour?", 900);
        assert!(text.contains("the harbour is here") && text.contains("[...]"));
        assert!(!text.contains("lighthouse"));
        assert_eq!(partial, 2);
        assert!(tokens(&text) < 1000);
    }

    #[test]
    fn without_a_match_each_file_gives_its_beginning() {
        let (text, _) = choose(&[file("a.md", &long("x")), file("b.md", &long("y"))], "???", 900);
        assert_eq!(text.matches("line 0 of").count(), 2);
    }

    #[test]
    fn a_zip_gives_the_files_in_it_that_matter_and_counts_as_one() {
        let sea = zip("sea.zip", &[("src/tide.rs", &long("moon")), ("src/boat.rs", &long("mast")), ("notes.md", &long("keel"))]);
        let (text, partial) = choose(std::slice::from_ref(&sea), "where is the mast?", 900);
        assert!(text.contains("<file name=\"sea.zip/src/boat.rs\">") && text.contains("the mast is here"), "{text}");
        assert_eq!(partial, 1);
        let (names, inside) = named(&[sea, file("a.md", "a")]);
        assert_eq!(names, "sea.zip, a.md");
        assert_eq!(inside, " In sea.zip there are: src/tide.rs, src/boat.rs, notes.md. Prometheus can't read these files in it: logo.png.");
    }

    #[test]
    fn text_without_line_ends_is_cut_too() {
        assert!(parts(&[("a".into(), "é".repeat(10_000))]).len() > 5);
    }
}

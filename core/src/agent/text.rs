//! Reading and changing text files without spoiling what is around the change: line ends, the mark some
//! Windows programs put at the start, and the space at the start of each line.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

/// Larger files are not worth a model's memory.
pub const BIGGEST: u64 = 10 << 20;

pub struct Text {
    /// Always with "\n" at the line ends.
    pub words: String,
    windows_lines: bool,
    mark: bool,
}

impl Text {
    pub fn new(words: &str) -> Text {
        Text { words: words.replace("\r\n", "\n"), windows_lines: false, mark: false }
    }

    /// The error is for the model.
    pub fn read(path: &Path, name: &str) -> Result<Text, String> {
        let about = fs::metadata(path).map_err(|e| why(name, &e))?;
        if about.is_dir() {
            return Err(format!("{name} is a folder. Use list_files to see what is in it."));
        }
        if about.len() > BIGGEST {
            return Err(format!("{name} is too big to read ({} MB).", about.len() >> 20));
        }
        let data = fs::read(path).map_err(|e| why(name, &e))?;
        let mark = data.starts_with(b"\xEF\xBB\xBF");
        let Ok(all) = String::from_utf8(if mark { data[3..].to_vec() } else { data }) else {
            return Err(format!("{name} is not a text file, or is in an old text format that can't be read."));
        };
        if all.contains('\0') {
            return Err(format!("{name} is not a text file."));
        }
        let ends = all.matches('\n').count();
        let windows_lines = ends > 0 && all.matches("\r\n").count() * 2 > ends;
        Ok(Text { words: all.replace("\r\n", "\n"), windows_lines, mark })
    }

    /// The same file with other words in it.
    pub fn with(&self, words: String) -> Text {
        Text { words, ..*self }
    }

    /// Replaces the file in one go, so a crash never leaves half of it.
    pub fn write(&self, path: &Path, name: &str) -> Result<(), String> {
        let words = if self.windows_lines { self.words.replace('\n', "\r\n") } else { self.words.clone() };
        let save = || -> io::Result<()> {
            let folder = path.parent().unwrap_or(Path::new("."));
            fs::create_dir_all(folder)?;
            let mut part = tempfile_in(folder)?;
            let written = (|| {
                if self.mark {
                    part.1.write_all(b"\xEF\xBB\xBF")?;
                }
                part.1.write_all(words.as_bytes())?;
                if let Ok(old) = fs::metadata(path) {
                    if old.permissions().readonly() {
                        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "it is write-protected"));
                    }
                    // a script stays a script
                    #[cfg(unix)]
                    part.1.set_permissions(old.permissions())?;
                }
                part.1.sync_all()?;
                fs::rename(&part.0, path)
            })();
            if written.is_err() {
                let _ = fs::remove_file(&part.0);
            }
            written
        };
        save().map_err(|e| why(name, &e))
    }
}

fn tempfile_in(folder: &Path) -> io::Result<(std::path::PathBuf, fs::File)> {
    let path = folder.join(format!(".prometheus-{}.tmp", &crate::store::new_id()[..8]));
    Ok((path.clone(), fs::File::create_new(path)?))
}

/// What went wrong with a file, for the model.
pub fn why(name: &str, e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::NotFound => format!("{name} does not exist."),
        io::ErrorKind::PermissionDenied => format!("{name} can't be opened or changed: it is protected, or another program is using it."),
        _ => format!("{name}: {e}"),
    }
}

/// As many whole lines as there is room for, from this one on, with how to read on. `most` is the most lines.
pub struct Part {
    pub said: String,
    pub from: usize,
    pub to: usize,
    /// How many lines there are in all.
    pub of: usize,
}

/// Both coordinates are one-based. A partial line resumes on that line, even at the end of the file.
pub fn part(name: &str, words: &str, from: Option<usize>, character: Option<usize>, most: Option<usize>, room: usize) -> Option<Part> {
    let count = words.lines().count();
    if count == 0 {
        return None;
    }
    let from = from.unwrap_or(1).clamp(1, count);
    let at = character.unwrap_or(1).max(1);
    let mut lines = words.lines().skip(from - 1);
    let mut first = lines.next()?;
    if at > 1 {
        let Some((start, _)) = first.char_indices().nth(at - 1) else {
            return Some(Part { said: format!("{name}: character {at} is past line {from}. Read again with from_line {from}."), from, to: from, of: count });
        };
        first = &first[start..];
    }
    // Count bytes for the budget but never split a Unicode character. Even a tiny budget makes progress.
    let end = first.floor_char_boundary(room).max(first.chars().next().map_or(0, char::len_utf8));
    let mut text = first[..end].to_owned();
    let mut to = from;
    let more = if end < first.len() {
        let next = at + text.chars().count();
        format!("\n[Read on with from_line {from}, from_char {next}]")
    } else {
        for line in lines.take(most.filter(|n| *n > 0).unwrap_or(usize::MAX) - 1) {
            if text.len() + 1 + line.len() > room { break; }
            text.push('\n');
            text.push_str(line);
            to += 1;
        }
        if to < count { format!("\n[Read on with from_line {}]", to + 1) } else { String::new() }
    };
    let mut head = if from == 1 && at == 1 && to == count && more.is_empty() { name.to_string() } else { format!("{name}, lines {from} to {to} of {count}") };
    if at > 1 { head.push_str(&format!(", starting at character {at}")); }
    Some(Part { said: format!("{head}:\n{text}{more}"), from, to, of: count })
}

/// Puts `new` in place of `old`. When `old` is not there letter by letter, the space at the start and end of
/// lines may differ, because models often get it wrong. The error is for the model.
pub fn replace(words: &str, old: &str, new: &str, every: bool) -> Result<(String, usize), String> {
    let (old, new) = (old.replace("\r\n", "\n"), new.replace("\r\n", "\n"));
    if old.trim().is_empty() {
        return Err("old_text is empty. Give the exact lines to replace.".into());
    }
    if old == new {
        return Err("old_text and new_text are the same, so there is nothing to change.".into());
    }
    let found = words.matches(&old).count();
    if found == 1 || (found > 1 && every) {
        return Ok((words.replace(&old, &new), found));
    }
    if found > 1 {
        let lines = words.match_indices(&old).take(6).map(|(at, _)| words[..at].matches('\n').count() + 1);
        return Err(ambiguous(found, lines));
    }
    loosely(words, &old, &new)
}

/// Puts new lines under the line where `after` ends. A small model that has to say what they replace takes away what
/// should stay.
pub(crate) fn add(words: &str, after: &str, new: &str) -> Result<String, String> {
    let (after, new) = (after.trim_matches('\n'), new.trim_matches('\n'));
    let mut lines: Vec<&str> = words.split('\n').collect();
    let wanted: Vec<&str> = after.split('\n').collect();
    let (last, new) = match (words.matches(after).count(), &places(&lines, &wanted)[..]) {
        (1, _) => (words[..words.find(after).unwrap() + after.len()].matches('\n').count(), new.to_string()),
        (0, [at]) => {
            let last = at + wanted.len() - 1;
            let (given, real) = (indent(wanted[wanted.len() - 1]), indent(lines[last]));
            (last, new.split('\n').map(|l| shift(l, given, real)).collect::<Vec<_>>().join("\n"))
        }
        (0, []) => return Err(format!("These lines are not in the file.{}", closest(&lines, &wanted))),
        (n, all) => return Err(format!("These lines are there {} times. Give more of the lines before the new ones, so that only one place fits.", n.max(all.len()))),
    };
    lines.insert(last + 1, &new);
    Ok(lines.join("\n"))
}

/// Where these lines are, whatever space they begin and end with.
fn places(lines: &[&str], wanted: &[&str]) -> Vec<usize> {
    (0..(lines.len() + 1).saturating_sub(wanted.len())).filter(|at| wanted.iter().zip(&lines[*at..]).all(|(w, l)| w.trim() == l.trim())).collect()
}

/// Give the model precise places to inspect. Never choose between ambiguous edits for it.
fn ambiguous(count: usize, lines: impl Iterator<Item = usize>) -> String {
    let first = lines.take(6).map(|n| n.to_string()).collect::<Vec<_>>().join(", ");
    format!("old_text is there {count} times. Matching lines include {first}. Read the surrounding lines with read_file and include enough in old_text to identify one match. Nothing changed.")
}

fn loosely(words: &str, old: &str, new: &str) -> Result<(String, usize), String> {
    let lines: Vec<&str> = words.split('\n').collect();
    let wanted: Vec<&str> = old.trim_matches('\n').split('\n').collect();
    let places = places(&lines, &wanted);
    match places[..] {
        [at] => {
            let first = wanted.iter().position(|w| !w.trim().is_empty()).unwrap_or(0);
            let (given, real) = (indent(wanted[first]), indent(lines[at + first]));
            let shifted: Vec<String> = new.trim_matches('\n').split('\n').map(|l| shift(l, given, real)).collect();
            let mut out: Vec<&str> = lines[..at].to_vec();
            out.extend(shifted.iter().map(String::as_str));
            out.extend(&lines[at + wanted.len()..]);
            Ok((out.join("\n"), 1))
        }
        [] => Err(format!("old_text is not in the file.{}", closest(&lines, &wanted))),
        _ => Err(ambiguous(places.len(), places.iter().map(|n| n + 1))),
    }
}

fn indent(line: &str) -> &str {
    &line[..line.len() - line.trim_start().len()]
}

fn shift(line: &str, given: &str, real: &str) -> String {
    if line.trim().is_empty() {
        return String::new();
    }
    match line.strip_prefix(given) {
        Some(rest) => format!("{real}{rest}"),
        None => line.into(),
    }
}

/// Shows the part that looks most like what was asked for, so the next try can be right.
fn closest(lines: &[&str], wanted: &[&str]) -> String {
    let near = |a: &str, b: &str| similar::TextDiff::from_chars(a.trim(), b.trim()).ratio();
    let Some(first) = wanted.iter().find(|w| w.trim().len() > 3) else { return " Read it again first.".into() };
    let best = lines.iter().take(20_000).enumerate().filter(|(_, l)| l.trim().len() > 3 && l.len() < 400).map(|(n, l)| (near(l, first), n)).max_by(|a, b| a.0.total_cmp(&b.0));
    match best {
        Some((r, n)) if r > 0.6 => {
            let part: Vec<&str> = lines[n..(n + wanted.len().min(12)).min(lines.len())].to_vec();
            format!(" The closest part, from line {}, is:\n{}", n + 1, part.join("\n"))
        }
        _ => " Read it again first.".into(),
    }
}

/// The changed lines with a little around them, for the person.
pub fn difference(old: &str, new: &str) -> (String, usize, usize) {
    format_changes(old, new, 20_000)
}

pub(crate) fn full_difference(old: &str, new: &str) -> (String, usize, usize) {
    format_changes(old, new, usize::MAX)
}

fn format_changes(old: &str, new: &str, limit: usize) -> (String, usize, usize) {
    let diff = similar::TextDiff::configure().timeout(std::time::Duration::from_millis(500)).diff_lines(old, new);
    let (mut added, mut removed) = (0, 0);
    let mut out = String::new();
    for (n, group) in diff.grouped_ops(2).iter().enumerate() {
        if n > 0 {
            out.push_str("...\n");
        }
        for change in group.iter().flat_map(|op| diff.iter_changes(op)) {
            let sign = match change.tag() {
                similar::ChangeTag::Delete => { removed += 1; '-' }
                similar::ChangeTag::Insert => { added += 1; '+' }
                similar::ChangeTag::Equal => ' ',
            };
            if out.len() < limit {
                out.push(sign);
                out.push_str(change.value().trim_end_matches('\n'));
                out.push('\n');
            }
        }
    }
    (out, added, removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_lines_continue_without_losing_or_repeating_a_character() {
        let source = "aé🚀b海".repeat(53);
        for room in [1, 4, 17, 1000] {
            let mut at = 1;
            let mut all = String::new();
            for _ in 0..=source.len() {
                let piece = part("a", &source, None, Some(at), None, room).unwrap();
                let body = piece.said.split_once(":\n").unwrap().1;
                let Some((text, next)) = body.split_once("\n[Read on with from_line 1, from_char ") else {
                    all.push_str(body);
                    break;
                };
                all.push_str(text);
                at = next.trim_end_matches(']').parse().unwrap();
                assert_eq!(at, 1 + all.chars().count());
            }
            assert_eq!(all, source);
        }
        let words = "first\n123456\nend";
        let last = part("a", words, Some(2), Some(5), Some(1), 8).unwrap();
        assert!(last.said.ends_with("56\n[Read on with from_line 3]"));
        assert!(part("a", words, Some(2), Some(10), None, 8).unwrap().said.contains("past line"));
        assert!(part("a", "\nend", None, None, None, 12).unwrap().said.ends_with("\n\nend"));
    }

    const CODE: &str = "fn a() {\n    one();\n    two();\n}\n\nfn b() {\n    one();\n}\n";

    #[test]
    fn one_exact_place_is_replaced() {
        assert_eq!(replace(CODE, "    two();", "    three();", false).unwrap().0, CODE.replace("two", "three"));
        assert!(replace(CODE, "one();", "x();", false).unwrap_err().contains("2 times"));
        assert_eq!(replace(CODE, "one();", "x();", true).unwrap().1, 2);
        assert!(replace(CODE, " ", "x", false).is_err() && replace(CODE, "two", "two", false).is_err());
    }

    #[test]
    fn wrong_space_at_the_start_is_repaired() {
        let (out, _) = replace(CODE, "one();\ntwo();\n", "one();\nif x {\n    two();\n}\n", false).unwrap();
        assert_eq!(out, "fn a() {\n    one();\n    if x {\n        two();\n    }\n}\n\nfn b() {\n    one();\n}\n");
        // Windows line ends in what the model gives don't matter
        assert!(replace(CODE, "    one();\r\n    two();", "    x();", false).is_ok());
    }

    #[test]
    fn a_miss_shows_what_is_there() {
        let e = replace(CODE, "    twoo();", "x", false).unwrap_err();
        assert!(e.contains("from line 3") && e.contains("two();"), "{e}");
        assert!(replace(CODE, "nothing like it at all", "x", false).unwrap_err().contains("Read it again"));
    }

    #[test]
    fn line_ends_and_the_mark_are_kept() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("a.txt");
        fs::write(&p, b"\xEF\xBB\xBFone\r\ntwo\r\n").unwrap();
        let file = Text::read(&p, "a.txt").unwrap();
        assert_eq!(file.words, "one\ntwo\n");
        file.with("one\n2\n".into()).write(&p, "a.txt").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"\xEF\xBB\xBFone\r\n2\r\n");
        assert_eq!(fs::read_dir(t.path()).unwrap().count(), 1);
        fs::write(&p, [0xff, 0, 1]).unwrap();
        assert!(Text::read(&p, "a.txt").is_err());
        assert!(Text::read(t.path(), "x").err().unwrap().contains("folder"));
    }

    #[test]
    fn differences_are_counted() {
        let (text, added, removed) = difference("a\nb\nc\nd\ne\nf\n", "a\nB\nc\nd\ne\nf\ng\n");
        assert_eq!((added, removed), (2, 1));
        assert!(text.contains("-b\n+B\n") && text.contains("+g\n"));
    }
}

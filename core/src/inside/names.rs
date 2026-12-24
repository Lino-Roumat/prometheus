//! Finding what a model means by a name. Small models shorten names, put them in quotes or change the capitals.

/// How many names are offered when none fits.
const NEAR: usize = 8;

pub fn plain(name: &str) -> String {
    name.trim().trim_matches(['"', '“', '”', '„', '«', '»', '\'', '…', '.', ' ']).to_lowercase()
}

/// Only its letters and numbers, because "Qwen 4 35B" is often written "qwen4-35b".
pub fn bare(name: &str) -> String {
    name.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Whether every one of these words is in it somewhere.
pub fn holds(text: &str, words: &str) -> bool {
    let text = bare(text);
    plain(words).split_whitespace().all(|w| text.contains(&bare(w)))
}

/// Tells two with the same name apart.
pub fn mark(id: &str) -> String {
    format!("#{}", id.chars().filter(|c| c.is_ascii_alphanumeric()).rev().take(4).collect::<String>())
}

/// Each name as the model sees it: with a mark when another one has the same.
pub fn listed<T>(all: &[T], of: impl Fn(&T) -> (&String, &String)) -> Vec<String> {
    let same = |name: &str| all.iter().filter(|t| plain(of(t).1) == plain(name)).count();
    all.iter()
        .map(|t| {
            let (id, name) = of(t);
            if same(name) > 1 { format!("{name} {}", mark(id)) } else { name.clone() }
        })
        .collect()
}

/// The one with this name. `Err` is what the model is told.
pub fn one_of<'a, T>(what: &str, all: &'a [T], name: &str, of: impl Fn(&T) -> (&String, &String)) -> Result<&'a T, String> {
    let wanted = plain(name);
    if wanted.is_empty() {
        return Err(format!("Say which {what}."));
    }
    let names = listed(all, &of);
    let shown = |found: &[usize]| found.iter().take(NEAR).map(|n| format!("\"{}\"", names[*n])).collect::<Vec<_>>().join(", ");
    let fitting = |fits: &dyn Fn(usize, &str) -> bool| (0..all.len()).filter(|n| fits(*n, &plain(of(&all[*n]).1))).collect::<Vec<_>>();
    let marked = fitting(&|n, _| plain(&names[n]) == wanted || wanted == mark(of(&all[n]).0));
    let exact = fitting(&|_, title| title == wanted || (!bare(&wanted).is_empty() && bare(title) == bare(&wanted)));
    // "the Boat project" and "Boat" mean the same
    let near = fitting(&|_, title| !title.is_empty() && (title.contains(&wanted) || (bare(&wanted).chars().count() > 2 && bare(title).contains(&bare(&wanted))) || has(&wanted, title)));
    for found in [marked, exact, near] {
        match found[..] {
            [] => {}
            [n] => return Ok(&all[n]),
            _ => return Err(format!("Several fit \"{}\": {}. Give one of these names exactly.", name.trim(), shown(&found))),
        }
    }
    let share = fitting(&|_, title| title.split_whitespace().any(|w| w.chars().count() > 3 && wanted.contains(w)));
    let hint = if share.is_empty() { String::from("Look with look_in_prometheus first.") } else { format!("Close to it: {}.", shown(&share)) };
    Err(format!("There is no {what} called \"{}\". {hint}", name.trim()))
}

/// Whether these words hold the whole name, and not only as a part of another word.
fn has(words: &str, name: &str) -> bool {
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    words.match_indices(name).any(|(at, _)| edge(words[..at].chars().next_back()) && edge(words[at + name.len()..].chars().next()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(all: &[(&str, &str)], name: &str) -> Result<String, String> {
        let all: Vec<(String, String)> = all.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        one_of("project", &all, name, |(id, name)| (id, name)).map(|(id, _)| id.clone())
    }

    #[test]
    fn names_are_found_however_they_are_written() {
        let all = [("a1", "Boat"), ("b2", "Boat trip"), ("c3", "Garden shed")];
        assert_eq!(find(&all, "“boat”").unwrap(), "a1");
        assert_eq!(find(&all, "garden").unwrap(), "c3");
        assert_eq!(find(&all, "my Garden shed project").unwrap(), "c3");
        assert_eq!(find(&all, "Boat-Trip").unwrap(), "b2");
        assert_eq!(find(&[("q", "Qwen 4 35B")], "qwen4").unwrap(), "q");
        assert!(find(&all, "trips").unwrap_err().contains("There is no project"));
        assert!(find(&all, "garden house").unwrap_err().contains("Close to it: \"Garden shed\""));
        assert!(find(&all, "").unwrap_err().contains("Say which"));
        // "Boat" is no part of "Boathouse"
        assert!(find(&all, "Boathouse").is_err());
    }

    #[test]
    fn two_with_the_same_name_are_told_apart() {
        let all = [("11112222", "Hello"), ("33334444", "hello")];
        let said = find(&all, "Hello").unwrap_err();
        assert!(said.contains("\"Hello #2222\", \"hello #4444\""), "{said}");
        assert_eq!((find(&all, "hello #4444").unwrap(), find(&all, "#2222").unwrap()), ("33334444".into(), "11112222".into()));
    }
}

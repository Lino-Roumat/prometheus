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

/// The ones this name fits best: those with exactly this name when there are any, otherwise those that hold it.
pub(crate) fn fitting<T>(all: &[T], name: &str, of: impl Fn(&T) -> (&String, &String)) -> Vec<usize> {
    let wanted = plain(name);
    let names = listed(all, &of);
    let some = |fits: &dyn Fn(usize, &str) -> bool| (0..all.len()).filter(|n| fits(*n, &plain(of(&all[*n]).1))).collect::<Vec<_>>();
    let marked = some(&|n, _| plain(&names[n]) == wanted || wanted == mark(of(&all[n]).0));
    let exact = some(&|_, title| title == wanted || (!bare(&wanted).is_empty() && bare(title) == bare(&wanted)));
    // "the Boat project" and "Boat" mean the same
    let near = some(&|_, title| !title.is_empty() && (title.contains(&wanted) || (bare(&wanted).chars().count() > 2 && bare(title).contains(&bare(&wanted))) || has(&wanted, title)));
    [marked, exact, near].into_iter().find(|f| !f.is_empty()).unwrap_or_default()
}

/// The one with this name. `Err` is what the model is told.
pub fn one_of<'a, T>(what: &str, all: &'a [T], name: &str, of: impl Fn(&T) -> (&String, &String)) -> Result<&'a T, String> {
    if plain(name).is_empty() {
        return Err(format!("Say which {what}."));
    }
    match fitting(all, name, &of)[..] {
        [n] => Ok(&all[n]),
        [] => Err(missing(what, all, name, of)),
        ref several => Err(format!("Several fit \"{}\": {}. Give one of these names exactly.", name.trim(), shown(&listed(all, of), several))),
    }
}

/// All that fit, for a list the person chooses from. Small models say "printers" and mean every one about them.
pub fn all_of<'a, T>(what: &str, all: &'a [T], name: &str, of: impl Fn(&T) -> (&String, &String)) -> Result<Vec<&'a T>, String> {
    if plain(name).is_empty() {
        return Err(format!("Say which {what}."));
    }
    let mut found = fitting(all, name, &of);
    if found.is_empty() {
        let one: Vec<String> = plain(name).split_whitespace().map(|w| if w.len() > 3 { w.trim_end_matches('s') } else { w }.to_string()).collect();
        found = (0..all.len()).filter(|n| holds(of(&all[*n]).1, &one.join(" "))).collect();
    }
    if found.is_empty() { Err(missing(what, all, name, of)) } else { Ok(found.into_iter().map(|n| &all[n]).collect()) }
}

fn shown(names: &[String], found: &[usize]) -> String {
    found.iter().take(NEAR).map(|n| format!("\"{}\"", names[*n])).collect::<Vec<_>>().join(", ")
}

fn missing<T>(what: &str, all: &[T], name: &str, of: impl Fn(&T) -> (&String, &String)) -> String {
    let share: Vec<usize> = (0..all.len()).filter(|n| plain(of(&all[*n]).1).split_whitespace().any(|w| w.chars().count() > 3 && plain(name).contains(w))).collect();
    let hint = if share.is_empty() { String::from("Look with look_in_prometheus first.") } else { format!("Close to it: {}.", shown(&listed(all, of), &share)) };
    format!("There is no {what} called \"{}\". {hint}", name.trim())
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
    fn a_word_finds_all_that_are_about_it() {
        let all: Vec<(String, String)> = [("a", "Printer does not print"), ("b", "Old printer trouble"), ("c", "Boat"), ("d", "Boat trip")].map(|(a, b)| (a.into(), b.into())).into();
        let find = |name: &str| all_of("conversation", &all, name, |(id, name)| (id, name)).map(|f| f.iter().map(|(id, _)| id.as_str()).collect::<String>());
        assert_eq!(find("printers"), Ok("ab".into()));
        assert_eq!(find("printer"), Ok("ab".into()));
        assert_eq!(find("Boat"), Ok("c".into()));
        assert!(find("chess").is_err() && find("").is_err());
    }

    #[test]
    fn two_with_the_same_name_are_told_apart() {
        let all = [("11112222", "Hello"), ("33334444", "hello")];
        let said = find(&all, "Hello").unwrap_err();
        assert!(said.contains("\"Hello #2222\", \"hello #4444\""), "{said}");
        assert_eq!((find(&all, "hello #4444").unwrap(), find(&all, "#2222").unwrap()), ("33334444".into(), "11112222".into()));
    }
}

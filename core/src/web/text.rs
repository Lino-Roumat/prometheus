//! Makes the words of pages short enough for a small model: without pictures and link addresses, and with the
//! passages that fit the search first in line.

use crate::chat::tokens;
use std::collections::HashSet;

/// Markdown without its pictures, and with only the words of its links.
pub fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('[') {
        let picture = rest[..at].ends_with('!');
        out.push_str(&rest[..at - picture as usize]);
        rest = &rest[at..];
        match link(rest) {
            Some((inside, after)) => {
                if !picture {
                    out.push_str(clean(inside).trim());
                }
                rest = after;
            }
            None => {
                out.push_str(if picture { "![" } else { "[" });
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// A whole page, without the empty lines and line ends that only cost room.
pub fn page(text: &str) -> String {
    let mut out = String::new();
    for line in clean(text).replace("<br>", " ").replace("\\\n", "\n").lines().map(str::trim_end) {
        if !line.is_empty() || !out.ends_with("\n\n") {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.trim().into()
}

/// Takes "[words](address)" apart, where both can hold brackets of their own.
fn link(text: &str) -> Option<(&str, &str)> {
    let words = closing(text, '[', ']')?;
    let address = text[words + 1..].strip_prefix('(').map(|_| words + 1)?;
    let end = address + closing(&text[address..], '(', ')')?;
    Some((&text[1..words], &text[end + 1..]))
}

/// Where the bracket at the start of the text is closed again.
fn closing(text: &str, open: char, close: char) -> Option<usize> {
    let mut depth = 0;
    // a link is never this long, and looking on for each bracket of a long page would take forever
    for (at, c) in text.char_indices().take(3000) {
        depth += (c == open) as i32 - (c == close) as i32;
        if depth == 0 {
            return Some(at);
        }
    }
    None
}

/// The beginnings of the words, so "lighthouse" is also found in "lighthouses".
fn stems(text: &str) -> HashSet<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 2 || w.parse::<u32>().is_ok()).map(|w| w.chars().take(6).collect()).collect()
}

/// The passages that say most about what was searched, in the order of the page. Services give them as they
/// come, so the menu of a page may be the first one.
pub fn best(passages: &[String], searched: &str, room: u64) -> String {
    let mut all: Vec<String> = vec![];
    for p in passages {
        let p = clean(p).split_whitespace().collect::<Vec<_>>().join(" ");
        if !p.is_empty() && !all.contains(&p) {
            all.push(p);
        }
    }
    let have: Vec<HashSet<String>> = all.iter().map(|p| stems(p)).collect();
    let mut score = vec![0f64; all.len()];
    for w in stems(searched) {
        // a word found everywhere says little
        let worth = (1.0 + all.len() as f64 / (1.0 + have.iter().filter(|h| h.contains(&w)).count() as f64)).ln();
        have.iter().zip(&mut score).filter(|(h, _)| h.contains(&w)).for_each(|(_, s)| *s += worth);
    }
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by(|a, b| score[*b].total_cmp(&score[*a]).then(a.cmp(b)));
    let (mut taken, mut used) = (vec![], 0);
    for n in order {
        let cost = tokens(&all[n]);
        if used + cost <= room {
            used += cost;
            taken.push(n);
        } else if taken.is_empty() {
            return cut(&all[n], room);
        }
    }
    taken.sort();
    taken.iter().map(|n| all[*n].as_str()).collect::<Vec<_>>().join("\n... ")
}

fn cut(text: &str, room: u64) -> String {
    let mut out = String::new();
    for w in text.split_inclusive(' ') {
        if tokens(&out) + tokens(w) > room {
            break;
        }
        out.push_str(w);
    }
    format!("{}...", out.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_and_addresses_are_left_out() {
        assert_eq!(clean("[![](//x.org/a.jpg)](./File:A.jpg) The [Tower (old)](./Tower_(old) \"T\") is [47 m][1] high ![map](m.png)."), " The Tower (old) is [47 m][1] high .");
        assert_eq!(page("\n\nOne \\\n  two<br>\n\n\n[three](x)  \n"), "One\n  two\n\nthree");
        assert_eq!(clean("list[0] and [x] (y), a [b"), "list[0] and [x] (y), a [b");
        assert_eq!(clean("é [ü](ö) !"), "é ü !");
        assert_eq!(clean(&"[".repeat(20_000)).len(), 20_000);
    }

    #[test]
    fn the_passages_that_fit_the_search_are_chosen() {
        let page: Vec<String> = ["Home Contact Museums Camping", "Built from 1907 to 1916.", "Height: 48 m", "Height: 48 m", "The lighthouses of the sea"].map(String::from).to_vec();
        assert_eq!(best(&page, "height of the Kéréon lighthouse", 24), "Height: 48 m\n... The lighthouses of the sea");
        assert_eq!(best(&page, "camping", 14), "Home Contact Museums Camping");
        assert!(best(&["many words ".repeat(400)], "x", 100).ends_with("..."));
        assert_eq!(best(&[], "x", 100), "");
    }
}

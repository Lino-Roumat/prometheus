//! How a page a model wrote is closed in on a phone.
//!
//! The rules are the ones of the PC, see `core/src/preview.rs`. Its third layer is missing: a phone's browser
//! starts with everything it has, video calls included, and those can send data out by themselves. It also
//! connects to an address before it refuses to go there, and a name alone can already say something. Instead:
//! 1. `NOWHERE` tells the browser that the page connects to nothing at all, calls and frames included.
//! 2. For browsers that don't know it yet, `NO_CALLS` takes calls from the page, and `SEAL` sees to it that the
//!    page can't make frames inside itself, which would bring new ones. What the model wrote loses its own
//!    frames on the way.
//!
//! screens/phone-seal.spec.ts tries to get out, also with the second layer alone.

use prometheus_core::preview::{HEADERS, NO_CALLS, RULES};

const NOWHERE: (&str, &str) = ("connection-allowlist", "()");
const SEAL: &str = include_str!("seal.js");
/// Every word that becomes a part of the page passes the policy made in `SEAL`, and nobody can make another.
const ONE_POLICY: &str = "; require-trusted-types-for 'script'; trusted-types default";
/// What holds a page inside a page.
const FRAMES: [&str; 6] = ["<iframe", "<frame", "<object", "<embed", "<fencedframe", "<portal"];

pub fn headers() -> Vec<(&'static str, String)> {
    HEADERS.iter().chain([&NOWHERE]).map(|(name, value)| (*name, if *value == RULES { format!("{RULES}{ONE_POLICY}") } else { value.to_string() })).collect()
}

/// The page as `Previews` keeps it, with what has to run before it.
pub fn close_in(page: &str) -> String {
    format!("<!doctype html><script>{NO_CALLS}</script><script>{SEAL}</script>{}", without_frames(page))
}

/// Names of tags can't be written in any other way than letter by letter, so looking for them is enough.
fn without_frames(page: &str) -> String {
    let small = page.to_ascii_lowercase();
    let mut out = String::with_capacity(page.len() + 64);
    let mut from = 0;
    for (at, _) in small.match_indices('<') {
        if FRAMES.iter().any(|f| small[at..].starts_with(f)) {
            out.push_str(&page[from..=at]);
            out.push_str("x-");
            from = at + 1;
        }
    }
    out.push_str(&page[from..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_loses_its_frames_and_keeps_the_rest() {
        assert_eq!(without_frames("<p>é</p><IFrame srcdoc=x></iframe><frameset><b>"), "<p>é</p><x-IFrame srcdoc=x></iframe><x-frameset><b>");
        assert_eq!(without_frames("<!doctype html><p>1 < 2"), "<!doctype html><p>1 < 2");
    }

    #[test]
    fn the_first_scripts_cannot_end_early() {
        assert!(!format!("{NO_CALLS}{SEAL}").to_lowercase().contains("</script"));
    }

    #[test]
    fn the_rules_of_the_pc_stay() {
        let headers = headers();
        assert_eq!(headers.len(), HEADERS.len() + 1);
        let rules = &headers.iter().find(|(name, _)| *name == "content-security-policy").unwrap().1;
        assert!(rules.starts_with(RULES) && rules.ends_with("trusted-types default"));
    }
}

//! Web pages written by a model, run where they can reach nothing.
//!
//! The seal has four layers, because none is enough alone:
//! 1. The frame around the page is sandboxed, so it has no storage and no way to the app's own page.
//! 2. `RULES` goes with every page and refuses every address. The app's own rules allow frames from
//!    the preview only, so a page cannot leave for another address either.
//! 3. `additionalBrowserArgs` in src-tauri/tauri.conf.json starts the whole window without a way to
//!    the internet. The first two do not cover WebRTC, the part of a browser made for video calls,
//!    which can send data on its own. The screen itself never needs the internet: everything it asks
//!    for goes through the core. The names of these arguments differ between browsers: they must be
//!    tried in the full one, not in the small one the other tests use. `--site-per-process` there keeps a page that never stops working
//!    from stopping the app too.
//! 4. `NO_CALLS` takes WebRTC away from every frame, in case a later browser drops that argument.
//!
//! A phone has another third layer, see phone/src/seal.rs.
//!
//! screens/seal.spec.ts tries to get out, and screens/installed-seal.ts does so in the installed app.

use crate::store::new_id;
use std::collections::VecDeque;
use std::sync::Mutex;

pub const RULES: &str = "sandbox allow-scripts allow-forms; default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval' blob:; \
    style-src 'unsafe-inline'; img-src data: blob:; font-src data:; media-src data: blob:; worker-src blob:; connect-src 'none'; \
    frame-src 'none'; form-action 'none'; base-uri 'none'";

/// Sent with every page.
pub const HEADERS: [(&str, &str); 6] = [
    ("content-type", "text/html; charset=utf-8"),
    ("content-security-policy", RULES),
    ("cache-control", "no-store"),
    ("referrer-policy", "no-referrer"),
    ("x-content-type-options", "nosniff"),
    ("x-dns-prefetch-control", "off"),
];

/// Runs first in every frame of the window, also in frames that a page makes inside itself.
pub const NO_CALLS: &str = include_str!("no_calls.js");

/// Runs before the page. What a sealed page cannot have would stop many of them at their first line,
/// so it gets stand-ins. What it keeps and what goes wrong in it is told to the screen, which believes only
/// the few shapes it knows.
const FIRST: &str = concat!(include_str!("preview.js"), ";\n", include_str!("tryout.js"), ";\n", include_str!("point.js"));

/// How many pages stay ready to be shown.
const KEPT: usize = 12;

#[derive(Default)]
pub struct Previews(Mutex<VecDeque<(String, String)>>);

impl Previews {
    /// Keeps a page and returns the name it can be asked by.
    pub fn add(&self, page: &str) -> String {
        let id = new_id();
        let mut all = self.0.lock().unwrap();
        all.push_back((id.clone(), format!("<!doctype html><script>{FIRST}</script>{page}")));
        while all.len() > KEPT {
            all.pop_front();
        }
        id
    }

    pub fn get(&self, id: &str) -> Option<String> {
        self.0.lock().unwrap().iter().find(|(i, _)| i == id).map(|(_, page)| page.clone())
    }
}

/// Where the interface asks for a library, see src/panel/libraries.ts.
const MARK: &str = "<script library=\"";
/// Where the page itself begins, see `withKept` in src/panel/page.ts.
const PAGE: &str = "<script>__prometheus.begin(";

/// Puts in the libraries a page counts on. They come with the app, because the seal lets the page fetch nothing.
/// `file` finds a file of the interface.
///
/// Marks the page wrote itself are not looked at. It could place one where the library is read as a part of the page,
/// and the words of a library never passed the seal of a phone.
pub fn with_libraries(page: &str, file: impl Fn(&str) -> Option<Vec<u8>>) -> String {
    let (mut rest, theirs) = page.split_at(page.find(PAGE).unwrap_or(0));
    let mut out = String::with_capacity(page.len());
    while let Some(at) = rest.find(MARK) {
        out.push_str(&rest[..at]);
        rest = &rest[at + MARK.len()..];
        let Some((name, after)) = rest.split_once("\">") else { break };
        rest = after;
        out.push_str("<script>");
        // names come from a list of our own
        if name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
            out.push_str(&file(&format!("libraries/{name}.js")).and_then(|code| String::from_utf8(code).ok()).unwrap_or_default());
        }
    }
    out + rest + theirs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_newest_pages_only() {
        let p = Previews::default();
        let first = p.add("<p>first</p>");
        assert!(p.get(&first).unwrap().ends_with("<p>first</p>"));
        let last = (0..KEPT).map(|n| p.add(&n.to_string())).last().unwrap();
        assert!(p.get(&first).is_none());
        assert!(p.get(&last).is_some());
    }

    #[test]
    fn libraries_take_the_place_of_their_marks() {
        let file = |name: &str| (name == "libraries/d3.js").then(|| b"let d3".to_vec());
        let begin = format!("{PAGE}{{}})</script>");
        let d3 = "<script library=\"d3\"></script>";
        assert_eq!(with_libraries(&format!("<b>{d3}{begin}<p>"), file), format!("<b><script>let d3</script>{begin}<p>"));
        assert_eq!(with_libraries(&format!("{begin}{d3}"), file), format!("{begin}{d3}"), "not where the page wrote one");
        assert_eq!(with_libraries(d3, file), d3);
        let all = |_: &str| Some(b"secret".to_vec());
        assert_eq!(with_libraries(&format!("<script library=\"../x\"></script>{begin}"), all), format!("<script></script>{begin}"));
    }

    #[test]
    fn the_first_script_cannot_end_early() {
        assert!(!FIRST.to_lowercase().contains("</script"));
    }
}

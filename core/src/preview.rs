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
/// so it gets stand-ins that forget everything when the page closes.
const FIRST: &str = include_str!("preview.js");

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
    fn the_first_script_cannot_end_early() {
        assert!(!FIRST.to_lowercase().contains("</script"));
    }
}

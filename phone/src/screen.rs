//! The files a phone needs to show the interface: the same ones as on the PC, plus what a browser
//! wants for an icon on the home screen and for opening the app while the PC is off.

use crate::Home;
use axum::http::{header, HeaderName};

const WORKER: &str = include_str!("screen/worker.js");
const MANIFEST: &str = include_str!("screen/manifest.json");
const ICONS: [(&str, &[u8]); 3] = [
    ("icon-192.png", include_bytes!("screen/icon-192.png")),
    ("icon-512.png", include_bytes!("screen/icon-512.png")),
    ("icon-mask.png", include_bytes!("screen/icon-mask.png")),
];

/// The rules of the app's own page. As on the PC, only that sealed pages come from this same address.
/// Nobody may put this page inside theirs.
const RULES: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; \
    font-src 'self' data:; connect-src 'self'; worker-src 'self' blob:; object-src 'none'; base-uri 'self'; form-action 'none'; frame-src 'self'; frame-ancestors 'none'";

/// Tells the interface that it is on a phone, before anything is drawn.
const HEAD: &str = r##"<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover, interactive-widget=resizes-content" />
    <meta name="theme-color" media="(prefers-color-scheme: light)" content="#fcfcfb" />
    <meta name="theme-color" media="(prefers-color-scheme: dark)" content="#141416" />
    <link rel="manifest" href="/manifest.webmanifest" />"##;

type File = ([(HeaderName, &'static str); 3], Vec<u8>);

pub fn file(home: &dyn Home, path: &str) -> Option<File> {
    let path = match path.trim_start_matches('/') {
        "" => "index.html",
        p => p,
    };
    let answer = |kind, keep, body: Vec<u8>| Some(([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, keep), (header::CONTENT_SECURITY_POLICY, RULES)], body));
    if let Some((_, icon)) = ICONS.iter().find(|(name, _)| *name == path) {
        return answer("image/png", "max-age=86400", icon.to_vec());
    }
    match path {
        "index.html" => answer("text/html; charset=utf-8", "no-cache", for_phones(&String::from_utf8(home.screen(path)?).ok()?).into()),
        "manifest.webmanifest" => answer("application/manifest+json", "no-cache", MANIFEST.into()),
        "worker.js" => answer("text/javascript", "no-cache", WORKER.replace("VERSION", env!("CARGO_PKG_VERSION")).into()),
        // their names change with what is in them
        p if p.starts_with("assets/") && !p.contains("..") && !p.contains('\\') => {
            let kind = match p.rsplit('.').next()? {
                "js" | "mjs" => "text/javascript",
                "css" => "text/css",
                "woff2" => "font/woff2",
                "woff" => "font/woff",
                "ttf" => "font/ttf",
                "wasm" => "application/wasm",
                "svg" => "image/svg+xml",
                "png" => "image/png",
                _ => "application/octet-stream",
            };
            answer(kind, "max-age=31536000, immutable", home.screen(p)?)
        }
        _ => None,
    }
}

fn for_phones(page: &str) -> String {
    let mut lines: Vec<&str> = page.lines().filter(|l| !l.contains(r#"name="viewport""#)).collect();
    if let Some(at) = lines.iter().position(|l| l.contains("<meta charset")) {
        lines.insert(at + 1, HEAD);
    }
    lines.join("\n").replacen("<html ", r#"<html data-on="phone" "#, 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_knows_it_is_on_a_phone() {
        let page = for_phones(include_str!("../../index.html"));
        assert!(page.contains(r#"<html data-on="phone" lang="en">"#));
        assert_eq!(page.matches(r#"name="viewport""#).count(), 1, "{page}");
        assert!(page.contains("manifest.webmanifest"));
    }

    /// Whatever the PC forbids its own page is forbidden here too.
    #[test]
    fn the_rules_are_those_of_the_pc() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../../src-tauri/tauri.conf.json")).unwrap();
        let pc = conf["app"]["security"]["csp"].as_str().unwrap();
        let pc = pc.replace(" ipc: http://ipc.localhost", "").replace("http://preview.localhost", "'self'");
        assert_eq!(RULES, format!("{pc}; frame-ancestors 'none'"));
    }
}

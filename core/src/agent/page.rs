//! What a window gets that shows a page of the project which needs no server.

use super::place::is_secret;
use std::path::Path;

/// A file the page asks for, with its kind. Nothing outside the project, nothing of git's and no passwords.
pub fn file(root: &Path, way: &str) -> Option<(Vec<u8>, &'static str)> {
    let way = plain(way.split(['?', '#']).next()?)?;
    let name = way.trim_start_matches('/');
    if is_secret(name) || name.split(['/', '\\']).any(|p| p.eq_ignore_ascii_case(".git") || p == "..") {
        return None;
    }
    let mut at = root.join(name).canonicalize().ok()?;
    if at.is_dir() {
        at = at.join("index.html").canonicalize().ok()?;
    }
    // a link in the project can lead anywhere, also to a file with passwords
    let inside = at.strip_prefix(root).ok()?.to_string_lossy().to_string();
    (!is_secret(&inside)).then_some(())?;
    Some((std::fs::read(&at).ok()?, kind(&at)))
}

/// An address writes a space as "%20".
fn plain(way: &str) -> Option<String> {
    let mut out = Vec::with_capacity(way.len());
    let mut bytes = way.bytes();
    while let Some(b) = bytes.next() {
        out.push(if b == b'%' {
            let two = [bytes.next()?, bytes.next()?];
            u8::from_str_radix(std::str::from_utf8(&two).ok()?, 16).ok()?
        } else {
            b
        });
    }
    String::from_utf8(out).ok().filter(|p| !p.contains('\0'))
}

fn kind(at: &Path) -> &'static str {
    match at.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref() {
        Some("html" | "htm") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json" | "map") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("wasm") => "application/wasm",
        Some("mp3") => "audio/mpeg",
        Some("wav") => "audio/wav",
        Some("ogg") => "audio/ogg",
        Some("mp4") => "video/mp4",
        Some("webm") => "video/webm",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("ttf") => "font/ttf",
        Some("pdf") => "application/pdf",
        Some("txt" | "md" | "csv" | "xml" | "glsl" | "vert" | "frag" | "obj") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_page_gets_what_is_in_the_project_and_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap().join("game");
        fs::create_dir_all(root.join("my art")).unwrap();
        fs::create_dir_all(root.join(".git")).unwrap();
        for (name, words) in [("index.html", "page"), ("my art/ship.png", "ship"), (".env", "KEY"), (".git/config", "git"), ("../outside.txt", "out")] {
            fs::write(root.join(name), words).unwrap();
        }
        assert_eq!(file(&root, "/index.html?a=1").unwrap(), (b"page".to_vec(), "text/html; charset=utf-8"));
        assert_eq!(file(&root, "/").unwrap().0, b"page");
        assert_eq!(file(&root, "/my%20art/ship.png").unwrap(), (b"ship".to_vec(), "image/png"));
        for no in ["/.env", "/%2eenv", "/.git/config", "/../outside.txt", "/%2e%2e/outside.txt", "/my%20art/../../outside.txt", "/nothing.js", "/%zz"] {
            assert!(file(&root, no).is_none(), "{no}");
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join("../outside.txt"), root.join("away.txt")).unwrap();
            std::os::unix::fs::symlink(root.join(".env"), root.join("key.txt")).unwrap();
            assert!(file(&root, "/away.txt").is_none() && file(&root, "/key.txt").is_none());
        }
    }
}

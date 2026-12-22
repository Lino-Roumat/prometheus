//! Which file a model means, and whether it is inside the project. Links are followed first, so a link
//! that leads out of the project counts as outside.

use std::ffi::OsString;
use std::fs;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// The real place on the disk.
    pub path: PathBuf,
    /// How it is written for the model and the person: from the project, or in full when outside.
    pub name: String,
    pub inside: bool,
}

/// Names Windows keeps for devices, with or without an ending.
const DEVICES: &[&str] = &["con", "prn", "aux", "nul", "conin$", "conout$"];

pub struct Folder {
    /// The real place of the project.
    pub root: PathBuf,
    /// Never opened or changed for a model, not even when the person says yes.
    pub never: Vec<PathBuf>,
}

impl Folder {
    /// The error is for the model.
    pub fn find(&self, asked: &str) -> Result<Place, String> {
        let asked = asked.trim().trim_matches('"');
        if asked.contains('\0') || asked.starts_with(r"\\") || asked.starts_with("//") {
            return Err(format!("\"{asked}\" is not a file on this PC."));
        }
        let tidy = if cfg!(windows) { asked.to_string() } else { asked.replace('\\', "/") };
        let whole = lexical(&self.root.join(tidy));
        for part in whole.components() {
            if let Component::Normal(p) = part {
                check_name(&p.to_string_lossy())?;
            }
        }
        let path = real(&whole);
        if self.never.iter().any(|n| within(&path, n)) {
            return Err(format!("\"{asked}\" belongs to Windows or to Prometheus itself and can't be opened or changed."));
        }
        let inside = within(&path, &self.root);
        let name = if inside { slashes(path.strip_prefix(&self.root).unwrap_or(&path)) } else { plain(&path) };
        Ok(Place { path, name: if name.is_empty() { ".".into() } else { name }, inside })
    }
}

/// A place written the way people do.
pub fn plain(p: &Path) -> String {
    let s = p.to_string_lossy();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

pub fn slashes(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn check_name(name: &str) -> Result<(), String> {
    let refuse = |why: &str| Err(format!("\"{name}\" can't be used as a name: {why}."));
    let stem = name.split('.').next().unwrap_or("").trim_end().to_lowercase();
    let numbered = (stem.starts_with("com") || stem.starts_with("lpt")) && stem.chars().count() == 4 && stem.chars().last().is_some_and(|c| c.is_ascii_digit() || "¹²³".contains(c));
    if cfg!(windows) || cfg!(test) {
        if DEVICES.contains(&stem.as_str()) || numbered {
            return refuse("Windows keeps it for itself");
        }
        // "notes.txt:hidden" is a second, invisible file in notes.txt
        if name.contains([':', '<', '>', '|', '?', '*', '"']) {
            return refuse("it holds a sign that Windows does not allow");
        }
        if name.ends_with(['.', ' ']) {
            return refuse("it ends with a dot or a space");
        }
    }
    Ok(())
}

/// Takes ".." out of a path without looking at the disk.
fn lexical(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => drop(out.pop()),
            Component::CurDir => {}
            c => out.push(c),
        }
    }
    out
}

/// Follows links as far as the path exists, and adds the rest.
fn real(p: &Path) -> PathBuf {
    let mut rest: Vec<OsString> = vec![];
    let mut at = p.to_path_buf();
    loop {
        if let Ok(found) = fs::canonicalize(&at) {
            return rest.iter().rev().fold(found, |all, part| all.join(part));
        }
        // a link to something that is not there yet still leads out
        if let Ok(to) = fs::read_link(&at) {
            let next = lexical(&at.parent().unwrap_or(Path::new("")).join(to));
            if next != at && rest.len() < 100 {
                rest.push(OsString::new());
                at = next;
                continue;
            }
        }
        match (at.file_name().map(OsString::from), at.parent().map(PathBuf::from)) {
            (Some(name), Some(parent)) => {
                rest.push(name);
                at = parent;
            }
            _ => return p.to_path_buf(),
        }
    }
}

/// Windows does not tell capital letters apart, so "SRC" and "src" are the same place there.
fn within(p: &Path, folder: &Path) -> bool {
    if cfg!(windows) {
        let low = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
        return low(p).starts_with(low(folder));
    }
    p.starts_with(folder)
}

/// Whether a file usually holds passwords or keys. `name` may include folders.
pub fn is_secret(name: &str) -> bool {
    let name = name.rsplit(['/', '\\']).next().unwrap_or("").to_lowercase();
    let ending = name.rsplit_once('.').map_or("", |(_, e)| e);
    if ["example", "sample", "template", "dist", "defaults"].contains(&ending) || ending == "pub" {
        return false;
    }
    name == ".env"
        || name.starts_with(".env.")
        || ["env", "pem", "key", "pfx", "p12", "ppk", "kdbx", "keystore", "jks", "asc"].contains(&ending)
        || ["id_rsa", "id_dsa", "id_ecdsa", "id_ed25519", ".netrc", "_netrc", ".npmrc", ".pypirc", ".git-credentials", ".htpasswd", "credentials"].contains(&name.as_str())
        || (["json", "toml", "yaml", "yml", "ini", "txt", "xml", "properties"].contains(&ending) && ["secret", "credential", "password", "passwords", "service-account", "serviceaccount"].iter().any(|w| name.contains(w)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder() -> (tempfile::TempDir, Folder) {
        let t = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(t.path()).unwrap();
        for d in ["project/src", "ours", "other"] {
            fs::create_dir_all(base.join(d)).unwrap();
        }
        fs::write(base.join("project/src/a.txt"), "a").unwrap();
        let f = Folder { root: base.join("project"), never: vec![base.join("ours")] };
        (t, f)
    }

    #[test]
    fn places_inside_and_outside_are_told_apart() {
        let (_t, f) = folder();
        for (asked, name) in [("src/a.txt", "src/a.txt"), ("./src/../src/a.txt", "src/a.txt"), ("new/deep/b.txt", "new/deep/b.txt"), (".", "."), ("", "."), (r"src\a.txt", "src/a.txt")] {
            let p = f.find(asked).unwrap();
            assert_eq!((p.name.as_str(), p.inside), (name, true), "{asked}");
        }
        let whole = f.root.join("src/a.txt");
        assert!(f.find(&whole.to_string_lossy()).unwrap().inside);
        for asked in ["../other/x", "src/../../other", "../project2/a"] {
            assert!(!f.find(asked).unwrap().inside, "{asked}");
        }
        assert!(f.find("../ours/prometheus.db").unwrap_err().contains("Prometheus"));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_that_leads_out_is_outside() {
        let (_t, f) = folder();
        let link = |to: &str, at: &str| std::os::unix::fs::symlink(to, f.root.join(at)).unwrap();
        link("../other", "out");
        link("../other/not-there-yet", "later");
        link("../ours", "data");
        link("src", "in");
        assert!(!f.find("out/x.txt").unwrap().inside);
        assert!(!f.find("later").unwrap().inside);
        assert!(f.find("data/x").is_err());
        assert_eq!(f.find("in/a.txt").unwrap().name, "src/a.txt");
    }

    #[test]
    fn names_that_trick_windows_are_refused() {
        let (_t, f) = folder();
        for bad in ["nul", "src/CON.txt", "com1", "a.txt:hidden", "a. ", "x./y", r"\\server\share\a", "a\0b"] {
            assert!(f.find(bad).is_err(), "{bad}");
        }
        assert!(f.find("console.log").is_ok() && f.find(".env").is_ok() && f.find("common.js").is_ok());
    }

    #[test]
    fn files_with_passwords_are_known_by_name() {
        for yes in [".env", "app/.env.local", "server.key", "ID_RSA", "client_secret.json", "prod.env", ".npmrc"] {
            assert!(is_secret(yes), "{yes}");
        }
        for no in [".env.example", "environment.ts", "keyboard.js", "id_rsa.pub", "secret-garden.md", "password-form.tsx", "main.rs"] {
            assert!(!is_secret(no), "{no}");
        }
    }
}

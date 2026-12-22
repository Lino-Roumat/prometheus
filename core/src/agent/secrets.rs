//! Keeps passwords of the project out of what a program writes, because that goes to the model and stays in
//! the chat. Programs may use them: an app often needs its own keys to run.

use super::place::is_secret;
use ignore::WalkBuilder;
use std::fs;
use std::path::Path;
use std::sync::Mutex;

/// Shorter values, such as "true" and "3000", are not passwords, and hiding them would spoil the text.
const SHORTEST: usize = 8;

#[derive(Default)]
pub struct Secrets(Mutex<Vec<String>>);

impl Secrets {
    /// Looks at the project's password files, near the top where they usually are.
    pub fn learn(&self, project: &Path) {
        let skip = ["node_modules", "target", ".git", ".venv", "venv"];
        let files = WalkBuilder::new(project).standard_filters(false).max_depth(Some(4)).filter_entry(move |e| !skip.contains(&e.file_name().to_string_lossy().as_ref())).build();
        let mut found = vec![];
        for f in files.flatten().filter(|f| f.file_type().is_some_and(|t| t.is_file()) && is_secret(&f.file_name().to_string_lossy())) {
            if f.metadata().is_ok_and(|m| m.len() < 200_000) {
                found.extend(values(&fs::read_to_string(f.path()).unwrap_or_default()));
            }
        }
        // the longest first, in case one holds another
        found.sort_by_key(|v| std::cmp::Reverse(v.len()));
        found.dedup();
        *self.0.lock().unwrap() = found;
    }

    pub fn hide(&self, text: &str) -> String {
        self.0.lock().unwrap().iter().fold(text.to_string(), |t, v| if t.contains(v) { t.replace(v, "[hidden]") } else { t })
    }
}

fn values(text: &str) -> Vec<String> {
    let mut out = vec![];
    for line in text.lines().map(str::trim).filter(|l| !l.starts_with('#')) {
        let value = match line.split_once(['=', ':']) {
            // an address such as https://... is not a name and its value
            Some((name, v)) if !name.contains("//") && name.len() < 80 => v,
            _ if line.contains(' ') || line.starts_with("--") => continue,
            // a line of a key file
            _ => line,
        };
        let value = value.trim().trim_end_matches(',').trim_matches(['"', '\'']);
        // public addresses are often in the same file
        let plain = value.contains(' ') || (value.starts_with("http") && !value.contains('@'));
        if value.len() >= SHORTEST && !plain {
            out.push(value.into());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passwords_are_hidden_and_the_rest_stays() {
        let t = tempfile::tempdir().unwrap();
        fs::write(t.path().join(".env"), "# keys\nAPI_KEY=\"sk-123456789\"\nPORT=3000\nSITE=https://example.com/home\nDB=postgres://me:pass@host/db\n").unwrap();
        fs::write(t.path().join("a.txt"), "OTHER=not-a-secret-file\n").unwrap();
        let s = Secrets::default();
        s.learn(t.path());
        assert_eq!(s.hide("key sk-123456789 on 3000 at https://example.com/home not-a-secret-file"), "key [hidden] on 3000 at https://example.com/home not-a-secret-file");
        assert_eq!(s.hide("postgres://me:pass@host/db"), "[hidden]");
    }
}

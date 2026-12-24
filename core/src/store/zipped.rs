//! What is kept of a zip: the words of its files, and the names of those that were not read. The screen opens it
//! (src/chat/zip.ts), because that is where the words of a PDF are read too.

use crate::agent::is_secret;
use crate::problem::{Problem, Result};
use serde::{Deserialize, Serialize};

pub const ZIP: &str = "application/zip";
/// How many letters the names in a zip may take when they are listed for a model.
const NAMES: usize = 800;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Inside {
    pub name: String,
    pub text: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Zip {
    pub files: Vec<Inside>,
    /// Pictures, programs and other files without words, and folders that tools fill by themselves.
    pub left: Vec<String>,
    /// Files that usually hold passwords. Nobody means to send those along with a whole folder.
    #[serde(default)]
    pub secret: Vec<String>,
}

fn tidy(name: &str) -> String {
    name.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// As many of the names as may be listed.
fn list<'a>(names: impl ExactSizeIterator<Item = &'a str>) -> String {
    let all = names.len();
    let mut out = String::new();
    for (n, name) in names.enumerate() {
        if n > 0 && out.len() + name.len() > NAMES {
            return format!("{out} and {} more", all - n);
        }
        out.push_str(if n > 0 { ", " } else { "" });
        out.push_str(name);
    }
    out
}

impl Zip {
    /// Takes out what must not be read. Refused when nothing is left, unless `also_empty`.
    pub fn checked(self, also_empty: bool) -> Result<Zip> {
        let (secret, files): (Vec<_>, Vec<_>) = self.files.into_iter().map(|f| Inside { name: tidy(&f.name), ..f }).partition(|f| is_secret(&f.name));
        if files.is_empty() && !also_empty {
            return Err(Problem::new("zip_no_text"));
        }
        // a key can also be a file without words
        let (hidden, left): (Vec<_>, Vec<_>) = self.left.iter().map(|n| tidy(n)).partition(|n| is_secret(n));
        Ok(Zip { files, left, secret: secret.into_iter().map(|f| f.name).chain(hidden).collect() })
    }

    /// How many files can be read, and how many there are.
    pub fn count(&self) -> (i64, i64) {
        (self.files.len() as i64, (self.files.len() + self.left.len() + self.secret.len()) as i64)
    }

    /// The names of its files, for a model that gets only parts of them.
    pub fn names(&self) -> String {
        list(self.files.iter().map(|f| f.name.as_str()))
    }

    /// What a model should know was in there but is not given. Empty when it gets everything.
    pub fn missing(&self) -> String {
        let mut out = vec![];
        for (names, why) in [(&self.left, "Prometheus can't read these files in it"), (&self.secret, "These may hold passwords, so they were left out")] {
            if !names.is_empty() {
                out.push(format!("{why}: {}.", list(names.iter().map(String::as_str))));
            }
        }
        out.join(" ")
    }

    /// Everything in one text, for the person's own copy.
    pub fn page(&self) -> String {
        self.files.iter().map(|f| format!("===== {} =====\n\n{}\n\n", f.name, f.text.trim_end())).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zip(files: &[&str], left: &[&str]) -> Zip {
        Zip { files: files.iter().map(|n| Inside { name: n.to_string(), text: "x".into() }).collect(), left: left.iter().map(|n| n.to_string()).collect(), secret: vec![] }
    }

    #[test]
    fn files_with_passwords_stay_out_and_are_named() {
        let z = zip(&["app/main.rs", "app/.env", "app/.env.example"], &["app/logo.png", "app/server.key"]).checked(false).unwrap();
        assert_eq!(z.names(), "app/main.rs, app/.env.example");
        assert_eq!((z.left.as_slice(), z.secret.as_slice()), (&["app/logo.png".to_string()][..], &["app/.env".to_string(), "app/server.key".into()][..]));
        assert_eq!(z.count(), (2, 5));
        assert!(z.missing().contains("app/logo.png. These may hold passwords, so they were left out: app/.env, app/server.key."));
        assert_eq!(zip(&[".env"], &["a.png"]).checked(false).unwrap_err().code, "zip_no_text");
        assert!(zip(&[], &["a.png"]).checked(true).is_ok(), "for a folder, pictures alone are worth something");
    }

    #[test]
    fn a_long_list_of_names_is_cut() {
        let names: Vec<String> = (0..500).map(|n| format!("textures/block_{n}.png")).collect();
        let z = zip(&["a\nb.txt"], &names.iter().map(String::as_str).collect::<Vec<_>>()).checked(false).unwrap();
        let said = z.missing();
        assert!(said.len() < NAMES + 100 && said.contains(" more."), "{said}");
        assert_eq!(z.names(), "a b.txt");
        assert_eq!(z.missing().matches(".png").count() + said.split(" and ").nth(1).unwrap().split(' ').next().unwrap().parse::<usize>().unwrap(), 500);
    }
}

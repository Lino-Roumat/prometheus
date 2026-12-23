//! Which phones may come in. This lives in the password store of Windows and never beside the chats,
//! so an exported or restored copy can't bring back a phone that was removed.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use prometheus_core::problem::{Problem, Result};
use prometheus_core::secrets::Secrets;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Where it is in the password store. One entry there holds about 1,200 letters, which is why
/// the names are short and the phones are few.
const PLACE: &str = "phones";
pub const MOST: usize = 8;
const NAME: usize = 24;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Phone {
    pub id: String,
    pub name: String,
    /// When it was added, in seconds since 1970.
    pub since: u64,
    /// A fingerprint of its key. The key itself is only on the phone.
    mark: String,
    /// It has the app. Those that came through Tailscale in 1.6.0 don't.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub app: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Book {
    pub on: bool,
    /// Don't let Windows sleep while phones can come in.
    pub awake: bool,
    /// Closing the window leaves Prometheus on.
    pub running: bool,
    pub phones: Vec<Phone>,
}

impl Default for Book {
    fn default() -> Self {
        Book { on: false, awake: true, running: true, phones: vec![] }
    }
}

impl Book {
    pub fn read(from: &dyn Secrets) -> Result<Book> {
        Ok(from.get(PLACE)?.map(|text| serde_json::from_str(&text)).transpose()?.unwrap_or_default())
    }

    pub fn write(&self, to: &dyn Secrets) -> Result<()> {
        to.set(PLACE, &serde_json::to_string(self)?)
    }

    /// Lets one more phone in and returns its key, which is never seen again. The key only works
    /// together with the name that this phone has on the line.
    pub fn add(&mut self, line: &str, name: &str) -> Result<(Phone, String)> {
        // the same phone, which lost its key
        self.phones.retain(|p| !p.app || p.id != short(line));
        if self.phones.len() >= MOST {
            return Err(Problem::new("phone_too_many"));
        }
        let key = secret(32)?;
        let name: String = name.chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(NAME).collect();
        let since = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let phone = Phone { id: short(line), name, since, mark: together(&key, line), app: true };
        self.phones.push(phone.clone());
        Ok((phone, key))
    }

    /// Whose key this is. `line` is the proven name of a phone with the app.
    pub fn owner(&self, key: &str, line: Option<&str>) -> Option<&Phone> {
        let mark = line.map_or_else(|| mark(key), |l| together(key, l));
        self.phones.iter().find(|p| p.mark == mark && p.app == line.is_some())
    }

    /// Whether a phone with this name on the line was added.
    pub fn knows(&self, line: &str) -> bool {
        let id = short(line);
        self.phones.iter().any(|p| p.app && p.id == id)
    }
}

/// Something nobody can guess, from at least 128 random bits.
fn secret(bytes: usize) -> Result<String> {
    let mut bytes = vec![0u8; bytes.max(16)];
    getrandom::fill(&mut bytes).map_err(|e| Problem::new("unexpected").detail(e.to_string()))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn mark(key: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(key.as_bytes()))
}

fn together(key: &str, line: &str) -> String {
    mark(&format!("{key}@{line}"))
}

fn short(line: &str) -> String {
    mark(line)[..8].into()
}

/// The code a new phone scans. It works once, for a few minutes, and is never saved.
pub struct Code {
    mark: String,
    pub until: Instant,
    wrong: u8,
}

pub const CODE_LASTS: Duration = Duration::from_secs(300);
const TRIES: u8 = 5;

impl Code {
    pub fn new(lasts: Duration) -> Result<(Code, String)> {
        // short, so that the picture stays easy to scan
        let code = secret(16)?;
        Ok((Code { mark: mark(&code), until: Instant::now() + lasts, wrong: 0 }, code))
    }

    pub fn is_open(&self) -> bool {
        self.wrong < TRIES && Instant::now() < self.until
    }

    pub fn fits(&mut self, given: &str) -> bool {
        let fits = self.is_open() && self.mark == mark(given);
        self.wrong += u8::from(!fits && self.wrong < TRIES);
        fits
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prometheus_core::secrets::InMemory;

    #[test]
    fn a_full_book_fits_into_the_password_store() {
        let mut book = Book::default();
        for n in 0..MOST {
            book.add(&n.to_string(), "A very long name for a phone 📱📱📱📱").unwrap();
        }
        assert_eq!(book.add("8", "One more").unwrap_err().code, "phone_too_many");
        assert!(book.add("7", "The same phone again").is_ok());
        assert_eq!(book.phones.len(), MOST);
        // Windows takes 2,560 bytes, two for each letter
        let text = serde_json::to_string(&book).unwrap();
        assert!(text.encode_utf16().count() <= 1280, "{}", text.encode_utf16().count());
    }

    #[test]
    fn what_is_kept_does_not_open_the_door() {
        let (keys, mut book) = (InMemory::default(), Book::default());
        let (phone, key) = book.add("line", " Pixel\n8 ").unwrap();
        assert_eq!(phone.name, "Pixel8");
        book.write(&keys).unwrap();
        let kept = keys.get(PLACE).unwrap().unwrap();
        assert!(!kept.contains(&key));
        let again = Book::read(&keys).unwrap();
        assert_eq!(again.owner(&key, Some("line")).unwrap().id, phone.id);
        for (key, line) in [(&*key, Some("other line")), (&*key, None), (&*phone.mark, Some("line")), ("", Some("line"))] {
            assert!(again.owner(key, line).is_none());
        }
        assert!(again.knows("line") && !again.knows("other line"));
    }

    #[test]
    fn phones_of_the_version_before_are_still_known() {
        let keys = InMemory::default();
        let old = format!(r#"{{"on":true,"awake":true,"running":true,"phones":[{{"id":"abcdefgh","name":"Pixel","since":1,"mark":"{}"}}]}}"#, mark("key"));
        keys.set(PLACE, &old).unwrap();
        let book = Book::read(&keys).unwrap();
        assert_eq!(book.owner("key", None).unwrap().id, "abcdefgh");
        assert!(book.owner("key", Some("line")).is_none() && !book.knows("line"));
    }

    #[test]
    fn a_code_ends_after_a_few_wrong_tries() {
        let (mut code, right) = Code::new(CODE_LASTS).unwrap();
        for _ in 0..TRIES - 1 {
            assert!(!code.fits("wrong"));
        }
        assert!(code.fits(&right));
        assert!(!code.fits("wrong"));
        assert!(!code.fits(&right));
        let (mut late, right) = Code::new(Duration::ZERO).unwrap();
        assert!(!late.fits(&right));
    }
}

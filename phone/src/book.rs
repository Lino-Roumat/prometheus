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

    /// Lets one more phone in and returns its key, which is never seen again.
    pub fn add(&mut self, name: &str) -> Result<(Phone, String)> {
        if self.phones.len() >= MOST {
            return Err(Problem::new("phone_too_many"));
        }
        let key = secret()?;
        let name: String = name.chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(NAME).collect();
        let since = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let phone = Phone { id: secret()?[..8].into(), name, since, mark: mark(&key) };
        self.phones.push(phone.clone());
        Ok((phone, key))
    }

    pub fn owner(&self, key: &str) -> Option<&Phone> {
        let mark = mark(key);
        self.phones.iter().find(|p| p.mark == mark)
    }
}

/// 256 bits nobody can guess.
fn secret() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| Problem::new("unexpected").detail(e.to_string()))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn mark(key: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(key.as_bytes()))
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
        let code = secret()?;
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
        for _ in 0..MOST {
            book.add("A very long name for a phone 📱📱📱📱").unwrap();
        }
        assert_eq!(book.add("One more").unwrap_err().code, "phone_too_many");
        // Windows takes 2,560 bytes, two for each letter
        let text = serde_json::to_string(&book).unwrap();
        assert!(text.encode_utf16().count() <= 1280, "{}", text.encode_utf16().count());
    }

    #[test]
    fn what_is_kept_does_not_open_the_door() {
        let (keys, mut book) = (InMemory::default(), Book::default());
        let (phone, key) = book.add(" Pixel\n8 ").unwrap();
        assert_eq!(phone.name, "Pixel8");
        book.write(&keys).unwrap();
        let kept = keys.get(PLACE).unwrap().unwrap();
        assert!(!kept.contains(&key));
        let again = Book::read(&keys).unwrap();
        assert_eq!(again.owner(&key).unwrap().id, phone.id);
        assert!(again.owner(&phone.mark).is_none());
        assert!(again.owner("").is_none());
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

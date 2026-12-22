//! Keys in the Windows password store (Credential Manager).

use keyring::{Entry, Error};
use prometheus_core::problem::{Problem, Result};
use prometheus_core::secrets::Secrets;

pub struct WindowsKeys;

fn entry(id: &str) -> Result<Entry> {
    Entry::new("Prometheus keys", id).map_err(broken)
}

fn broken(e: Error) -> Problem {
    Problem::new("key_store").detail(e.to_string())
}

impl Secrets for WindowsKeys {
    fn get(&self, id: &str) -> Result<Option<String>> {
        match entry(id)?.get_password() {
            Ok(k) => Ok(Some(k)),
            Err(Error::NoEntry) => Ok(None),
            Err(e) => Err(broken(e)),
        }
    }
    fn set(&self, id: &str, key: &str) -> Result<()> {
        entry(id)?.set_password(key).map_err(broken)
    }
    fn remove(&self, id: &str) -> Result<()> {
        match entry(id)?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(e) => Err(broken(e)),
        }
    }
}

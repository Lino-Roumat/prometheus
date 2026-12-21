//! Where API keys are kept. The app stores them in Windows Credential Manager; tests keep them in memory.
//! Keys go in and are used from here. The interface can ask whether one exists, never read it.

use crate::problem::Result;
use std::collections::HashMap;
use std::sync::Mutex;

pub trait Secrets: Send + Sync {
    fn get(&self, id: &str) -> Result<Option<String>>;
    fn set(&self, id: &str, key: &str) -> Result<()>;
    fn remove(&self, id: &str) -> Result<()>;
}

#[derive(Default)]
pub struct InMemory(Mutex<HashMap<String, String>>);

impl Secrets for InMemory {
    fn get(&self, id: &str) -> Result<Option<String>> {
        Ok(self.0.lock().unwrap().get(id).cloned())
    }
    fn set(&self, id: &str, key: &str) -> Result<()> {
        self.0.lock().unwrap().insert(id.into(), key.into());
        Ok(())
    }
    fn remove(&self, id: &str) -> Result<()> {
        self.0.lock().unwrap().remove(id);
        Ok(())
    }
}

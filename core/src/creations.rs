//! What the screen can ask about the things models made. Part of `call`, see calls.rs.

use crate::calls::{answer, given, Id};
use crate::problem::{Problem, Result};
use crate::store::CreationMark;
use crate::App;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct From {
    from: usize,
}

#[derive(Deserialize)]
struct Keep {
    id: String,
    changes: BTreeMap<String, Option<String>>,
}

#[derive(Deserialize)]
struct Mark {
    id: String,
    #[serde(flatten)]
    mark: CreationMark,
}

impl App {
    pub(crate) fn creation_call(&self, name: &str, args: Value) -> Result<Value> {
        let store = &self.store;
        match name {
            "creations" => answer(store.makers(given::<From>(args)?.from)?),
            "creation_mark" => {
                let m: Mark = given(args)?;
                answer(store.mark_creation(&m.id, &m.mark)?)
            }
            "creation_kept" => answer(store.kept(&given::<Id>(args)?.id)?),
            "creation_keep" => {
                let k: Keep = given(args)?;
                answer(store.keep(&k.id, &k.changes)?)
            }
            "creation_forget" => answer(store.forget_kept(&given::<Id>(args)?.id)?),
            _ => Err(Problem::new("bad_request").detail(name)),
        }
    }
}

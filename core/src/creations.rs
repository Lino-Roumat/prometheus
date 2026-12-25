//! What the screen can ask about the things models made. Part of `call`, see calls.rs.

use crate::calls::{answer, given, Id};
use crate::inside::creations::Creation;
use crate::problem::{Problem, Result};
use crate::store::CreationMark;
use crate::App;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct From {
    from: usize,
    /// Only what was made in this project.
    project_id: Option<String>,
}

/// What a screen found, for a model that asked.
#[derive(Deserialize)]
struct Found {
    ask: String,
    all: Vec<Creation>,
}

/// What went wrong in the pages a screen opened. None when there was nothing to open.
#[derive(Deserialize)]
struct Tried {
    ask: String,
    trouble: Option<Vec<String>>,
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
            "creations" => {
                let f: From = given(args)?;
                answer(store.makers(f.from, f.project_id.as_deref())?)
            }
            "creations_found" => {
                let f: Found = given(args)?;
                self.answers.creations.answer(&f.ask, f.all);
                Ok(Value::Null)
            }
            "creation_tried" => {
                let t: Tried = given(args)?;
                self.answers.opened.answer(&t.ask, t.trouble);
                Ok(Value::Null)
            }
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

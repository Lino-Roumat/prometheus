//! Adds something to a file of the project, and saves it. It has a name of its own, because a small model that was
//! asked to add a part with `change_project_file` put it in the place of the part before.

use super::Shelf;
use crate::agent::text::add;
use crate::tools::{At, Deed, Outcome, Tool, ToolSpec};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::sync::Arc;

pub struct Add(pub Arc<Shelf>);

fn grow(before: &str, inputs: &Value) -> Result<(String, usize), String> {
    let some = |field: &str| inputs[field].as_str().map(|t| t.replace("\r\n", "\n")).filter(|t| !t.trim().is_empty());
    let new = some("new_text").ok_or("Nothing was added yet. Give new_text.")?;
    // a small model writes down once more what is there, and the new part after it
    let sentence = |l: &&str| l.split_whitespace().count() > 4;
    if new.lines().map(str::trim).filter(sentence).filter(|l| before.lines().any(|b| b.trim() == *l)).count() > 1 {
        return Err("Nothing was added yet, because new_text repeats lines that are in the file already. Give only the new lines. When nothing new belongs in this file, leave it as it is.".into());
    }
    let end = before.trim_end_matches('\n');
    let now = match some("after") {
        Some(after) => add(before, &after, &new)?,
        None if end.is_empty() => new,
        None => format!("{end}\n{}\n", new.trim_end_matches('\n')),
    };
    Ok((now, 1))
}

#[async_trait]
impl Tool for Add {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "add_to_project_file",
            about: "Adds something to a file of this project and saves it. Everything that is there stays.".into(),
            inputs: json!({ "type": "object", "properties": {
                "name": self.0.which(),
                "after": { "type": "string", "description": "The exact lines that come right before the new ones, copied from the file, enough of them that only one place fits. Leave it out to add at the end" },
                "new_text": { "type": "string", "description": "Only the new lines" }
            }, "required": ["name", "new_text"] }),
        }
    }

    fn deed(&self) -> Deed {
        Deed::Made
    }

    fn starting(&self, inputs: &Value) -> Value {
        json!({ "did": "change", "name": inputs["name"].as_str().unwrap_or("") })
    }

    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        self.0.rewrite(&inputs, at, |before| grow(before, &inputs)).await.unwrap_or_else(|said| Outcome::failed(said, self.starting(&inputs)))
    }
}

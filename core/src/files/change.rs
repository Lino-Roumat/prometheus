//! Changes a file of the project, and saves it.

use super::Shelf;
use crate::agent::text::replace;
use crate::tools::{At, Deed, Outcome, Tool, ToolSpec};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::sync::Arc;

pub struct Change(pub Arc<Shelf>);

/// What the file says after the change, and in how many places it was made.
fn change(before: &str, inputs: &Value) -> Result<(String, usize), String> {
    let given = |field: &str| inputs[field].as_str().map(|t| t.replace("\r\n", "\n"));
    let some = |field: &str| given(field).filter(|t| !t.trim().is_empty());
    match (some("old_text"), given("new_text"), some("text")) {
        (Some(old), Some(new), _) => replace(before, &old, &new, inputs["every"] == true || inputs["every"] == "true"),
        (None, _, Some(all)) => Ok((all, 1)),
        // an empty file has no words to replace
        (None, Some(new), None) if before.trim().is_empty() => Ok((new, 1)),
        _ => Err("Nothing was changed yet. Give old_text and new_text to change a part, or text with all the words the file should have.".into()),
    }
}

#[async_trait]
impl Tool for Change {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "change_project_file",
            about: "Changes or removes something in a file of this project and saves it. For a part of it, give old_text and new_text, and call it once for each place. To write all of it new, give text.".into(),
            inputs: json!({ "type": "object", "properties": {
                "name": self.0.which(),
                "old_text": { "type": "string", "description": "The exact lines that go away, copied from the file, with enough around them that only one place fits" },
                "new_text": { "type": "string", "description": "What comes in their place" },
                "every": { "type": "boolean", "description": "Set to true to replace it everywhere in the file" },
                "text": { "type": "string", "description": "Only instead of old_text and new_text: every word the file should have" }
            }, "required": ["name"] }),
        }
    }

    fn deed(&self) -> Deed {
        Deed::Made
    }

    fn starting(&self, inputs: &Value) -> Value {
        json!({ "did": "change", "name": inputs["name"].as_str().unwrap_or("") })
    }

    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        self.0.rewrite(&inputs, at, |before| change(before, &inputs)).await.unwrap_or_else(|said| Outcome::failed(said, self.starting(&inputs)))
    }
}

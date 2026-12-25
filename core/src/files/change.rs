//! Changes a file of the project, and saves it.

use super::{shown, words, Shelf};
use crate::agent::text::{difference, replace};
use crate::inside::Back;
use crate::tools::{At, Outcome, Tool, ToolSpec};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::sync::Arc;

pub struct Change(pub Arc<Shelf>);

/// Said when another answer changed the same file at the same moment.
const AGAIN: &str = "The file was changed by somebody else just now, so nothing was done. Look at it with show_project_file, and try again.";

impl Change {
    fn change(&self, inputs: &Value, at: &At<'_>) -> Result<Outcome, String> {
        let file = self.0.find(inputs)?;
        let before = words(&file)?;
        let name = &file.info.name;
        let given = |field: &str| inputs[field].as_str().map(|t| t.replace("\r\n", "\n"));
        let old = given("old_text").filter(|t| !t.trim().is_empty());
        let (now, times) = match (old, given("new_text"), given("text").filter(|t| !t.trim().is_empty())) {
            (Some(old), Some(new), _) => replace(&before, &old, &new, inputs["every"] == true || inputs["every"] == "true")?,
            (None, _, Some(all)) => (all, 1),
            // an empty file has no words to replace
            (None, Some(new), None) if before.trim().is_empty() => (new, 1),
            _ => return Err("Nothing was changed yet. Give old_text and new_text to change a part, or text with all the words the file should have.".into()),
        };
        let mut shown = shown(&file.info, "change");
        if now == before {
            shown["same"] = json!(true);
            return Ok(Outcome::done(format!("{name} already says exactly this."), shown));
        }
        let (diff, added, removed) = difference(&before, &now);
        // what came with Windows line ends keeps them
        let was = file.text.as_deref().unwrap_or_default();
        let new = if was.contains("\r\n") { now.replace('\n', "\r\n") } else { now };
        let version = self.0.all.store.rewrite_file(&file.info.id, was, &new, at.message_id).map_err(|p| format!("This did not work ({}). Tell the person.", p.code))?.ok_or(AGAIN)?;
        self.0.tell();
        (shown["added"], shown["removed"], shown["diff"]) = (json!(added), json!(removed), json!(diff));
        let there = if times > 1 { format!(" It was there {times} times.") } else { String::new() };
        let said = format!("{name} is changed and saved: {added} lines added, {removed} removed.{there} The person sees it now.");
        Ok(Outcome::done(said, Back::File { file: file.info.id.clone(), version }.into(shown)))
    }
}

#[async_trait]
impl Tool for Change {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "change_project_file",
            about: "Changes a file of this project and saves it. For a part of it, give old_text and new_text, and call it once for each place. To write all of it new, give text.".into(),
            inputs: json!({ "type": "object", "properties": {
                "name": self.0.which(),
                "old_text": { "type": "string", "description": "The exact lines to replace, copied from the file, with enough around them that only one place fits" },
                "new_text": { "type": "string", "description": "What comes in their place" },
                "every": { "type": "boolean", "description": "Set to true to replace it everywhere in the file" },
                "text": { "type": "string", "description": "Only instead of old_text and new_text: every word the file should have" }
            }, "required": ["name"] }),
        }
    }

    fn starting(&self, inputs: &Value) -> Value {
        json!({ "did": "change", "name": inputs["name"].as_str().unwrap_or("") })
    }

    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        self.change(&inputs, at).unwrap_or_else(|said| Outcome::failed(said, self.starting(&inputs)))
    }
}

//! Puts a file of the project in front of the person, and gives the model its words when it doesn't have them.

use super::{shown, Shelf, HINT};
use crate::agent::look::number;
use crate::agent::text::part;
use crate::tools::{At, Deed, Outcome, Tool, ToolSpec};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::sync::Arc;

pub struct Show(pub Arc<Shelf>);

#[async_trait]
impl Tool for Show {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "show_project_file",
            about: "Opens a file of this project beside the conversation, so that the person sees it. Use it when they want to see, open or look at one.".into(),
            inputs: json!({ "type": "object", "properties": {
                "name": self.0.which(),
                "from_line": { "type": "integer", "description": "Only to read on in a long file" },
                "from_char": { "type": "integer", "minimum": 1, "description": "First character on from_line, starting at 1. Use the continuation given for a long line." },
            }, "required": ["name"] }),
        }
    }

    fn hint(&self) -> String {
        HINT.into()
    }

    fn deed(&self) -> Deed {
        Deed::Looked
    }

    fn starting(&self, inputs: &Value) -> Value {
        json!({ "did": "show", "name": inputs["name"].as_str().unwrap_or("") })
    }

    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let file = match self.0.find(&inputs) {
            Ok(f) => f,
            Err(said) => return Outcome::failed(said, self.starting(&inputs)),
        };
        let (name, shown) = (&file.info.name, shown(&file.info, "show"));
        let seen = format!("The person sees {name} now.");
        let words = file.texts().into_iter().map(|(name, text)| format!("{name}:\n{text}")).collect::<Vec<_>>().join("\n\n");
        if file.text.is_none() && file.zip.is_none() || self.0.known(at.message_id, &file.info) && number(&inputs, "from_line").is_none() && number(&inputs, "from_char").is_none() {
            return Outcome::done(format!("{seen} You know what is in it, and they can read it themselves, so don't repeat it."), shown);
        }
        let words = file.text.as_deref().unwrap_or(&words);
        let read = part(name, words, number(&inputs, "from_line"), number(&inputs, "from_char"), None, at.room).map_or(format!("{name} is empty."), |p| p.said);
        Outcome::done(format!("{seen} This is what it says, for you. Don't repeat it.\n\n{read}"), shown).later(format!("You showed {name} to the person."))
    }
}

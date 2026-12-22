//! Searching as a model meets it: two tools, and a few lines on when and how. The words are few because
//! small models pay for each of them. Try any change to them on a real small model as well.

use super::{recalled, Around, Looked, Web};
use crate::models::{Model, Place};
use crate::problem::Result;
use crate::store::{Step, Store};
use crate::tools::{At, Outcome, Tool, ToolSpec, Tools};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::sync::Arc;

const SEARCH: &str = "web_search";
const READ: &str = "read_page";

const HOW: &str = "You can search the web with web_search. Use it when the person asks you to look something up, or when a good answer needs facts that change or that you are not sure of: news, prices, versions, dates, people, places, products. Answer directly, without searching, for conversation, writing, ideas, code, and things that do not change. Search one thing at a time. After each fact from a page, write the number of that page, like [1]. If the pages do not say it, tell the person so.";

/// The tools for one answer, with results as long as this model can take in.
pub fn offered(web: &Arc<Web>, store: &Arc<Store>, model: &Model) -> Tools {
    let memory = match model.place {
        // most local models are run with much less than they could hold
        Place::Local => model.memory.unwrap_or(u64::MAX).min(16_384),
        Place::Cloud => model.memory.unwrap_or(32_768),
    };
    let new = |act, room| Arc::new(Lookup { web: web.clone(), store: store.clone(), act, room }) as Arc<dyn Tool>;
    vec![new(SEARCH, (memory / 8).clamp(600, 3000)), new(READ, (memory / 4).clamp(1000, 10_000))]
}

/// What the searches and page reads among these steps found.
pub fn looked(steps: &[Step]) -> impl Iterator<Item = Looked> + '_ {
    steps.iter().filter(|s| s.tool == SEARCH || s.tool == READ).filter_map(|s| serde_json::from_value(s.shown.clone()).ok())
}

struct Lookup {
    web: Arc<Web>,
    store: Arc<Store>,
    act: &'static str,
    room: u64,
}

impl Lookup {
    /// What was looked up in this chat before, and everything the person wrote in it.
    fn before(&self, message: &str) -> Result<(Vec<Looked>, Vec<Looked>, Vec<String>)> {
        let (mut earlier, mut person) = (vec![], vec![]);
        for m in self.store.messages_before(message)? {
            if m.role == "user" {
                person.push(m.body);
            }
            earlier.extend(looked(&m.steps));
        }
        // the step that is running now is in there too, still without any result
        let now: Vec<Step> = self.store.message(message)?.steps.into_iter().filter(|s| s.total_ms.is_some()).collect();
        Ok((looked(&now).collect(), earlier, person))
    }
}

#[async_trait]
impl Tool for Lookup {
    fn spec(&self) -> ToolSpec {
        let (about, inputs) = if self.act == SEARCH {
            (
                "Searches the web and returns the best passages of a few pages, each with a number.",
                json!({ "query": { "type": "string", "description": "A few words for one thing to find, such as 'weather Lyon tomorrow'. No private details about the person." },
                    "recent": { "type": "string", "enum": ["day", "week", "month", "year"], "description": "Only for news: how new the pages must be." } }),
            )
        } else {
            (
                "Reads one whole page, when its passages are not enough.",
                json!({ "page": { "type": "string", "description": "The number of a search result, such as '2', or an address the person wrote." } }),
            )
        };
        let needed = if self.act == SEARCH { "query" } else { "page" };
        ToolSpec { name: self.act, about: about.into(), inputs: json!({ "type": "object", "properties": inputs, "required": [needed] }) }
    }

    fn hint(&self) -> String {
        if self.act == SEARCH { HOW.into() } else { String::new() }
    }

    fn starting(&self, inputs: &Value) -> Value {
        json!({ "what": inputs[if self.act == SEARCH { "query" } else { "page" }].as_str().unwrap_or(""), "sources": [] })
    }

    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let (before, earlier, person) = match self.before(at.message_id) {
            Ok(all) => all,
            Err(p) => return Outcome::failed("This did not work.", json!({ "what": "", "sources": [], "problem": p })),
        };
        let around = Around { before: &before, earlier: &earlier, person: &person, room: self.room };
        let (said, looked) = if self.act == SEARCH { self.web.search(&inputs, &around).await } else { self.web.read(&inputs, &around).await };
        let shown = serde_json::to_value(&looked).unwrap_or_default();
        match looked.problem {
            Some(_) => Outcome::failed(said, shown),
            None => Outcome::done(said, shown).later(recalled(&looked)),
        }
    }
}

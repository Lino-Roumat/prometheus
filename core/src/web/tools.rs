//! Searching as a model meets it: two tools, and a few lines on when and how. The words are few because
//! small models pay for each of them. Try any change to them on a real small model as well.

use super::{recalled, Around, Looked, Web, MOST, MOST_WITH_MAX};
use crate::models::{Model, Place};
use crate::problem::Result;
use crate::store::{Step, Store};
use crate::tools::{At, Deed, Outcome, Tool, ToolSpec, Tools};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::sync::Arc;

const SEARCH: &str = "web_search";
const READ: &str = "read_page";

/// Measured on 40 questions with Qwen 3.5 4B: rules alone made it answer from old knowledge, examples did not.
const HOW: &str = "You can search the web with web_search. What you know is old: since then people changed jobs, prices moved, and things came out that you have never heard of. If the answer can change with time, search before you write anything, even when you think you know. Otherwise answer directly.\n\
- \"Qui est le ministre ?\" search\n\
- \"Which Python version should I use?\" search\n\
- \"Does this app work with my printer?\" search\n\
- \"Best phone under 300 euros?\" search\n\
- \"Who wrote Hamlet?\" answer directly, no search\n\
- \"What is a loop in Python?\" answer directly, no search\n\
- \"How do cats differ from dogs?\" answer directly, no search\n\
- \"Write a song.\" answer directly, no search\n\
- \"Help me plan my weekend.\" answer directly, no search\n\
- \"Thanks! Sum that up.\" answer directly, no search\n\
Search one thing at a time. If the pages do not say it, tell the person so.";

/// The tools for one answer, with results as long as this model can take in.
pub fn offered(web: &Arc<Web>, store: &Arc<Store>, model: &Model, max: bool) -> Tools {
    let memory = match model.place {
        // most local models are run with much less than they could hold
        Place::Local => model.memory.unwrap_or(u64::MAX).min(16_384),
        Place::Cloud => model.memory.unwrap_or(32_768),
    };
    let new = |act, room| Arc::new(Lookup { web: web.clone(), store: store.clone(), act, room, online: model.place == Place::Cloud, most: if max { MOST_WITH_MAX } else { MOST } }) as Arc<dyn Tool>;
    vec![new(SEARCH, (memory / 8).clamp(600, 3000)), new(READ, (memory / 4).clamp(1000, 10_000))]
}

/// What the searches and page reads among these steps found.
pub fn looked(steps: &[Step]) -> impl Iterator<Item = Looked> + '_ {
    steps.iter().filter(|s| s.tool == SEARCH || s.tool == READ).filter_map(|s| serde_json::from_value(s.shown.clone()).ok())
}

struct Lookup {
    web: Arc<Web>,
    store: Arc<Store>,
    online: bool,
    act: &'static str,
    room: u64,
    /// Look-ups in one answer.
    most: usize,
}

impl Lookup {
    /// What was looked up in this chat before, and everything the person wrote in it.
    fn before(&self, message: &str) -> Result<(Vec<Looked>, Vec<Looked>, Vec<String>, usize)> {
        let (mut earlier, mut person) = (vec![], vec![]);
        // Keep citation numbers unique across a switch without allowing the model to open local sources.
        let history = self.store.messages_before(message)?;
        let start = history.iter().rposition(|m| self.online && m.place == Some(Place::Local)).map_or(0, |i| i + 1);
        let reserved = history[..start].iter().flat_map(|m| looked(&m.steps)).flat_map(|l| l.sources).map(|s| s.n).max().unwrap_or(0);
        for m in history.into_iter().skip(start) {
            if m.role == "user" {
                person.push(m.body);
            }
            earlier.extend(looked(&m.steps));
        }
        // the step that is running now is in there too, still without any result
        let now: Vec<Step> = self.store.message(message)?.steps.into_iter().filter(|s| s.total_ms.is_some()).collect();
        Ok((looked(&now).collect(), earlier, person, reserved))
    }
}

#[async_trait]
impl Tool for Lookup {
    fn deed(&self) -> Deed {
        Deed::Looked
    }
    fn spec(&self) -> ToolSpec {
        let (about, inputs) = if self.act == SEARCH {
            (
                "Searches the web and returns the best passages of a few pages, each with a number.",
                json!({ "query": { "type": "string", "description": "A few words for one thing to find, such as 'electric bike prices 2026'. No private details about the person." },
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
        let (before, earlier, person, reserved) = match self.before(at.message_id) {
            Ok(all) => all,
            Err(p) => return Outcome::failed("This did not work.", json!({ "what": "", "sources": [], "problem": p })),
        };
        let around = Around { reserved, before: &before, earlier: &earlier, person: &person, room: self.room, most: self.most };
        let (said, looked) = if self.act == SEARCH { self.web.search(&inputs, &around).await } else { self.web.read(&inputs, &around).await };
        let shown = serde_json::to_value(&looked).unwrap_or_default();
        match looked.problem {
            Some(_) => Outcome::failed(said, shown),
            None => Outcome::done(said, shown).later(recalled(&looked)),
        }
    }
}

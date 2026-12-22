//! What a model is told about searching: two tools, and a few lines on when and how. Kept short, because
//! small models pay for every word. Try any change here on a real small model as well.

use serde_json::{json, Value};

pub const SEARCH: &str = "web_search";
pub const READ: &str = "read_page";

/// Name, what it does, and its inputs.
pub fn tools() -> [(&'static str, &'static str, Value); 2] {
    [
        (
            SEARCH,
            "Searches the web and returns the best passages of a few pages, each with a number.",
            json!({ "type": "object", "properties": {
                "query": { "type": "string", "description": "A few words for one thing to find, such as 'weather Lyon tomorrow'. No private details about the person." },
                "recent": { "type": "string", "enum": ["day", "week", "month", "year"], "description": "Only for news: how new the pages must be." }
            }, "required": ["query"] }),
        ),
        (
            READ,
            "Reads one whole page, when its passages are not enough.",
            json!({ "type": "object", "properties": {
                "page": { "type": "string", "description": "The number of a search result, such as '2', or an address the person wrote." }
            }, "required": ["page"] }),
        ),
    ]
}

/// Added to the instructions when the tools are offered.
pub const HOW: &str = "You can search the web with web_search. Use it when the person asks you to look something up, or when a good answer needs facts that change or that you are not sure of: news, prices, versions, dates, people, places, products. Answer directly, without searching, for conversation, writing, ideas, code, and things that do not change. Search one thing at a time. After each fact from a page, write the number of that page, like [1]. If the pages do not say it, tell the person so.";

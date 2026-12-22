//! Tools a model may ask for, and reading what it asks.

use super::Piece;
use crate::problem::Problem;
use serde_json::{json, Value};

/// What a model is told about a tool.
#[derive(Debug, Clone)]
pub struct ToolSpec {
    pub name: &'static str,
    pub about: String,
    /// A JSON schema.
    pub inputs: Value,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ToolCall {
    /// Ties the result to the call.
    pub id: String,
    pub name: String,
    /// JSON as the model wrote it, which is not always right.
    pub inputs: String,
}

/// The first letters of an id, in the only form every model accepts for a call.
pub fn call_id(id: &str) -> String {
    id.chars().filter(char::is_ascii_alphanumeric).take(9).collect()
}

impl ToolCall {
    /// None when the model did not write an object.
    pub fn read_inputs(&self) -> Option<Value> {
        if self.inputs.trim().is_empty() {
            return Some(json!({}));
        }
        match serde_json::from_str(&self.inputs) {
            Ok(Value::Object(o)) => Some(Value::Object(o)),
            // some models wrap the object in a text once more
            Ok(Value::String(s)) => serde_json::from_str(&s).ok().filter(Value::is_object),
            _ => None,
        }
    }

    /// For giving the call back: some servers fail on inputs that aren't an object.
    pub fn tidy_inputs(&self) -> Value {
        self.read_inputs().unwrap_or_else(|| json!({}))
    }
}

/// Calls arrive in bits, several at the same time.
#[derive(Default)]
pub struct Calls {
    /// With the number the server gave each.
    list: Vec<(Option<u64>, ToolCall)>,
}

impl Calls {
    /// Takes what a bit of the answer holds under "tool_calls".
    pub fn add(&mut self, delta: &Value) {
        for c in delta.get("tool_calls").and_then(Value::as_array).into_iter().flatten() {
            let get = |path: &str| c.pointer(path).and_then(Value::as_str).unwrap_or("");
            let (id, name) = (get("/id"), get("/function/name"));
            let number = c.get("index").and_then(Value::as_u64);
            let known = match number {
                // servers that send whole calls sometimes number them all 0
                Some(_) => self.list.iter().rposition(|(n, k)| *n == number && (id.is_empty() || k.id == id)),
                None if !id.is_empty() => self.list.iter().rposition(|(_, k)| k.id == id),
                None if name.is_empty() => self.list.len().checked_sub(1),
                None => None,
            };
            let at = known.unwrap_or_else(|| {
                self.list.push((number, ToolCall { id: id.into(), ..ToolCall::default() }));
                self.list.len() - 1
            });
            let call = &mut self.list[at].1;
            if call.name.is_empty() {
                call.name = name.into();
            }
            match c.pointer("/function/arguments") {
                Some(Value::String(s)) => call.inputs.push_str(s),
                Some(v) if !v.is_null() => call.inputs = v.to_string(),
                _ => {}
            }
        }
    }

    /// Hands over the calls, or when the model was cut off, only the name of the one it was writing.
    pub fn end(self, cut_short: bool, on: &mut (dyn FnMut(Piece) + Send)) -> Option<String> {
        if cut_short {
            return self.list.into_iter().last().map(|(_, c)| c.name);
        }
        for (_, mut call) in self.list {
            if call.name.is_empty() {
                continue;
            }
            if call.id.is_empty() {
                call.id = call_id(&crate::store::new_id());
            }
            on(Piece::Call(call));
        }
        None
    }
}

/// Recognises the refusal of a model that can't use tools.
pub fn explain(p: Problem, had_tools: bool) -> Problem {
    let said = p.detail.as_deref().unwrap_or("").to_lowercase();
    let about_tools = ["support tool", "supports tool", "tool use", "tool_choice", "tools is not", "tools are not", "function calling", "--jinja"].iter().any(|w| said.contains(w));
    if had_tools && about_tools && !matches!(p.code.as_str(), "limit_reached" | "no_credit" | "key_refused") {
        return Problem { code: "no_tools".into(), ..p };
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(bits: &[Value]) -> Vec<ToolCall> {
        let mut calls = Calls::default();
        bits.iter().for_each(|b| calls.add(&json!({ "tool_calls": [b] })));
        let mut out = vec![];
        calls.end(false, &mut |p| if let Piece::Call(c) = p { out.push(c) });
        out
    }

    fn call(id: &str, name: &str, inputs: &str) -> ToolCall {
        ToolCall { id: id.into(), name: name.into(), inputs: inputs.into() }
    }

    #[test]
    fn bits_of_two_calls_are_put_together() {
        let got = read(&[
            json!({ "index": 0, "id": "a", "function": { "name": "find", "arguments": "" } }),
            json!({ "index": 0, "function": { "arguments": "{\"x\":" } }),
            json!({ "index": 1, "id": "b", "function": { "name": "read", "arguments": "{}" } }),
            json!({ "index": 0, "function": { "arguments": "1}" } }),
        ]);
        assert_eq!(got, [call("a", "find", "{\"x\":1}"), call("b", "read", "{}")]);
    }

    #[test]
    fn whole_calls_numbered_alike_stay_apart() {
        let one = |id: &str| json!({ "index": 0, "id": id, "function": { "name": "read", "arguments": "{}" } });
        assert_eq!(read(&[one("a"), one("b")]).len(), 2);
        // Ollama: no ids, inputs as an object
        let bare = json!({ "function": { "name": "read", "arguments": { "x": 1 } } });
        let got = read(&[bare.clone(), bare]);
        assert_eq!((got.len(), got[0].inputs.as_str()), (2, "{\"x\":1}"));
        assert_ne!(got[0].id, got[1].id);
    }

    #[test]
    fn wrong_inputs_are_noticed_and_never_sent_back() {
        assert_eq!(call("", "", "").read_inputs(), Some(json!({})));
        assert_eq!(call("", "", "\"{\\\"a\\\":1}\"").read_inputs(), Some(json!({ "a": 1 })));
        for bad in ["{\"a\":", "[1]", "hello"] {
            assert_eq!(call("", "", bad).read_inputs(), None);
            assert_eq!(call("", "", bad).tidy_inputs(), json!({}));
        }
    }

    #[test]
    fn a_model_without_tools_is_recognised() {
        let p = |code: &str, said: &str| explain(Problem::new(code).detail(said), true).code;
        assert_eq!(p("refused", "registry.ollama.ai/library/gemma3 does not support tools"), "no_tools");
        assert_eq!(p("model_missing", "No endpoints found that support tool use"), "no_tools");
        assert_eq!(p("server_error", "tools param requires --jinja flag"), "no_tools");
        assert_eq!(p("refused", "Bad temperature"), "refused");
    }
}

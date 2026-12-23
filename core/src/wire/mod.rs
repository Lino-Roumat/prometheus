//! Sending a conversation to a model and reading its answer as it is written.

pub mod http;
mod ollama;
mod openai;
mod think;
mod tools;

pub use tools::{call_id, ToolCall, ToolSpec};

use crate::problem::{Problem, Result};
use futures_util::StreamExt;
use serde_json::Value;

/// A bit of an answer, in the order it was written.
#[derive(Debug, PartialEq)]
pub enum Piece {
    Thinking(String),
    Text(String),
    /// The model wants a tool to be used. Comes after everything else it wrote.
    Call(ToolCall),
    /// Its thinking in the service's own form. Some models need it back, unchanged, with the tool's result.
    Sealed(Vec<Value>),
}

/// How the other program expects to be spoken to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dialect {
    /// The common "chat completions" way, used by nearly everyone.
    OpenAi,
    /// The same, with OpenRouter's own way of setting the reasoning effort.
    OpenRouter,
    /// The same, with llama.cpp's own way of turning thinking off.
    LlamaCpp,
    /// Ollama's own way, the only one where it accepts a thinking level.
    Ollama,
}

#[derive(Debug, Clone, Default)]
pub struct Turn {
    /// "system", "user", "assistant" or "tool".
    pub role: &'static str,
    pub text: String,
    pub pictures: Vec<Picture>,
    /// The tools an "assistant" turn asked for. Each is followed by a "tool" turn with the result.
    pub calls: Vec<ToolCall>,
    /// The call a "tool" turn is the result of.
    pub of: Option<ToolCall>,
    /// What the model thought before its calls. Only given back while the same answer goes on.
    pub thinking: String,
    pub sealed: Vec<Value>,
    /// A "user" turn that the person did not write: Prometheus keeps the model going.
    pub aside: bool,
}

impl Turn {
    pub fn new(role: &'static str, text: impl Into<String>) -> Turn {
        Turn { role, text: text.into(), ..Turn::default() }
    }
}

#[derive(Debug, Clone)]
pub struct Picture {
    pub mime: String,
    pub base64: String,
}

pub struct Request {
    pub dialect: Dialect,
    pub url: String,
    pub key: Option<String>,
    pub model: String,
    pub turns: Vec<Turn>,
    /// "off", "on", "low", "medium" or "high". None when the model has no such choice.
    pub effort: Option<String>,
    /// The size of the model's memory, for servers that must be told.
    pub memory: Option<u64>,
    pub max_tokens: Option<u32>,
    /// 0 for the same careful reply each time. None leaves the choice to the model app.
    pub temperature: Option<f32>,
    pub tools: Vec<ToolSpec>,
    /// Keeps the tools in view, because the conversation used them, but asks for an answer now.
    pub no_more_tools: bool,
}

/// How a model stopped writing.
#[derive(Debug, Default, PartialEq)]
pub struct Ended {
    /// It hit a length limit and was not finished.
    pub cut_short: bool,
    /// The tool it was asking for at that moment. The call is dropped: half a call must not be carried out.
    pub during: Option<String>,
    /// How many tokens it read, when its app says so.
    pub read: Option<u64>,
    pub written: Option<u64>,
}

/// Dropping the returned future closes the connection, which is how an answer is stopped.
pub async fn stream(r: &Request, on: &mut (dyn FnMut(Piece) + Send)) -> Result<Ended> {
    let done = match r.dialect {
        Dialect::Ollama => ollama::stream(r, on).await,
        _ => openai::stream(r, on).await,
    };
    done.map_err(|p| tools::explain(p, !r.tools.is_empty()).hide(r.key.as_deref()))
}

/// Reads a reply line by line as it arrives. `line` returns true when the answer is complete.
async fn lines(reply: reqwest::Response, mut line: impl FnMut(&str) -> Result<bool>) -> Result<()> {
    let mut body = reply.bytes_stream();
    let mut held: Vec<u8> = vec![];
    while let Some(chunk) = body.next().await {
        held.extend_from_slice(&chunk.map_err(|e| Problem { code: "connection_lost".into(), ..http::unreachable(e) })?);
        while let Some(end) = held.iter().position(|&b| b == b'\n') {
            let raw: Vec<u8> = held.drain(..=end).collect();
            if line(String::from_utf8_lossy(&raw).trim())? {
                return Ok(());
            }
        }
    }
    // some servers leave out the last line break
    if line(String::from_utf8_lossy(&held).trim())? {
        return Ok(());
    }
    Err(Problem::new("connection_lost"))
}

fn text<'a>(v: &'a Value, path: &str) -> &'a str {
    v.pointer(path).and_then(Value::as_str).unwrap_or("")
}

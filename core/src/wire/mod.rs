//! Sending a conversation to a model and reading its answer as it is written.

pub mod http;
mod ollama;
mod openai;
mod think;

use crate::problem::{Problem, Result};
use futures_util::StreamExt;
use serde_json::Value;

/// A bit of an answer, in the order it was written.
#[derive(Debug, PartialEq)]
pub enum Piece {
    Thinking(String),
    Text(String),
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

#[derive(Debug, Clone)]
pub struct Turn {
    pub role: &'static str,
    pub text: String,
    pub pictures: Vec<Picture>,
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
}

/// The model stopped because it hit a length limit, not because it was finished.
#[derive(Debug, PartialEq)]
pub struct CutShort(pub bool);

/// Dropping the returned future closes the connection, which is how an answer is stopped.
pub async fn stream(r: &Request, on: &mut (dyn FnMut(Piece) + Send)) -> Result<CutShort> {
    let done = match r.dialect {
        Dialect::Ollama => ollama::stream(r, on).await,
        _ => openai::stream(r, on).await,
    };
    done.map_err(|p| p.hide(r.key.as_deref()))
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

//! What the pretend models say. A word in the last question chooses:
//! "Write this:" gives back exactly what follows it.
//! "slowly" writes for a few seconds, "code" writes a file, "break" loses the connection halfway,
//! "busy" is refused, "nothing" at the start gives an empty answer, "toolong" stops at the length limit.
//! "Use:" asks for tools, as in "Use: look_up {"word":"tides"} + look_up {"word":"moon"} then look_up {}",
//! where "+" is at the same time and "then" is after reading what was found. It ends by saying what it found,
//! or nothing at all if the question holds "silent". A tool after "cut" is asked for with too many words.
//! Anything else is repeated back.
//! "Tries: a | b | c" gives another answer each time it is asked with Max, see max.rs. What it asks for after
//! "Review:" is asked for when it looks over its work.
//! Asked what to remember, it answers with what follows "Learn this:", with a new line for each "|".

use super::{max, Shared, State};
use axum::body::Body;
use axum::http::{header::AUTHORIZATION, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::time::Duration;

const CODE: &str = "The waves share one direction, so they read as a single sheet. Give each layer its own:\n\n```glsl water.glsl\nvec3 wave(vec2 p, float t) {\n  // two layers, two directions\n  float h = sin(p.x * 1.7 + t) * 0.06;\n  h += sin(dot(p, vec2(0.6, 0.8)) * 3.1) * 0.02;\n  return vec3(0.0, h, 0.0);\n}\n```\n\nTwo things to **watch**:\n\n1. Keep the heights small.\n2. Use `t` in seconds.\n\n| Layer | Height |\n| --- | --- |\n| Large | 0.06 |\n| Small | 0.02 |\n";

pub enum Line {
    Think(String),
    Text(String),
    /// A tool to use: its place among those asked for together, its name and its inputs.
    Call(usize, String, String),
    End(&'static str),
    Lost,
}

/// Counts an answer as being written until it is finished or the connection closes.
struct Writing(Shared);

impl Writing {
    fn new(s: Shared) -> Writing {
        {
            let mut w = s.writing.lock().unwrap();
            w.0 += 1;
            w.1 = w.1.max(w.0);
        }
        Writing(s)
    }
}

impl Drop for Writing {
    fn drop(&mut self) {
        self.0.writing.lock().unwrap().0 -= 1;
    }
}

/// Without what stands in front of a question in a project: what changed in another chat, and the list of threads.
fn bare(q: &str) -> &str {
    let q = q.strip_prefix("[Changed in another conversation").and_then(|q| q.split_once("]\n\n")).map_or(q, |(_, q)| q);
    q.strip_prefix("[The threads of this project now:").and_then(|q| q.split_once("]\n\n")).map_or(q, |(_, q)| q)
}

/// What Prometheus says itself to keep a model going, see core/src/chat/rounds.rs, and what the person clicked, see
/// core/src/chat/prompt.rs. The question before it is still the one to answer.
fn is_aside(m: &Value) -> bool {
    let said = bare(m["content"].as_str().unwrap_or(""));
    ["Now answer my question", "Your call of ", "You were cut off", "That was the last step", "These calls keep repeating", "My answers:", "I have answered your questions"].iter().chain(&max::ASIDES).any(|a| said.starts_with(a))
}

/// More than a model with this memory can hold, counted less kindly than Prometheus does.
pub fn too_long(b: &Value, memory: usize) -> Option<Response> {
    let letters = b["messages"].to_string().chars().count() + b["tools"].to_string().chars().count();
    let said = format!("the request exceeds the available context size ({} tokens)", letters / 3);
    (letters / 3 > memory).then(|| (StatusCode::BAD_REQUEST, Json(json!({ "error": { "message": said } }))).into_response())
}

pub fn last_question(b: &Value) -> String {
    let content = b["messages"].as_array().and_then(|m| m.iter().rfind(|m| m["role"] == "user" && !is_aside(m))).map(|m| m["content"].clone()).unwrap_or_default();
    let all = match content {
        Value::Array(parts) => format!("[{} picture] {}", parts.len() - 1, parts[0]["text"].as_str().unwrap_or("")),
        v => v.as_str().unwrap_or("").to_string(),
    };
    // a thread does its own job, and not what the person asked the main chat for
    all.split_once("\", and only this one:\n").map_or(all.clone(), |(_, job)| job.into())
}

/// The question after an answer, whether there was something to remember.
pub fn is_learning(b: &Value) -> bool {
    b["messages"][0]["content"].as_str().is_some_and(|t| t.starts_with("You look after the memory"))
}

fn words(text: &str) -> impl Iterator<Item = Line> + '_ {
    text.split_inclusive(' ').map(|w| Line::Text(w.into()))
}

/// What was found since the last question, one text for each time tools were asked for.
fn found(b: &Value) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for m in b["messages"].as_array().into_iter().flatten() {
        match m["role"].as_str() {
            // a call that was cut off is not tried again
            // each look over the work has steps of its own
            Some("user") if max::is_review(m) => out.clear(),
            Some("user") if is_aside(m) => out.extend(m["content"].as_str().unwrap().starts_with("Your call").then(String::new)),
            Some("user") => {
                // rounds there was no more room for are a line each with the question
                let noted = m["content"].as_str().and_then(|t| t.split_once("so read again what you need:"));
                let gone = |lines: &str| lines.strip_prefix("\n- (").and_then(|l| l.split_once(" more")).map_or(0, |(n, _)| n.parse::<usize>().unwrap() - 1);
                out = noted.map_or(vec![], |(_, lines)| vec![String::new(); lines.matches("\n- ").count() + gone(lines)]);
            }
            Some("assistant") if m["tool_calls"].is_array() => out.push(String::new()),
            Some("tool") => out.last_mut().unwrap().push_str(&format!("{} ", m["content"].as_str().unwrap())),
            _ => {}
        }
    }
    out
}

/// The tools to ask for next, or None when there is nothing more to ask.
fn uses(b: &Value, q: &str) -> Option<Vec<Line>> {
    let may = b["tools"].is_array() && b["tool_choice"] != "none";
    // the name of another thread may hold these words too, until the model found a better one
    let q = bare(q).split("\n\n[What you already did").next()?;
    // what was pointed at is for the model, not for the tool
    let q = q.split("\n\n```part ").next()?;
    let next = max::part(b, q).split_once("Use:")?.1.split(" then ").nth(found(b).len()).filter(|_| may)?;
    let mut out: Vec<Line> = words("Let me look. ").collect();
    out.extend(next.split(" + ").enumerate().map(|(n, c)| {
        let (name, inputs) = c.trim().trim_start_matches("cut ").split_once(' ').unwrap_or((c.trim(), ""));
        Line::Call(n, name.into(), inputs.into())
    }));
    out.push(Line::End(if next.contains("cut ") { "length" } else { "tool_calls" }));
    Some(out)
}

fn answer(b: &Value, thinks: bool, state: &Shared) -> (Vec<Line>, u64) {
    let q = last_question(b);
    if let Some(said) = max::said(b, &q, state) {
        return (vec![Line::Think("I look closely.".into()), Line::Text(said), Line::End("stop")], if q.contains("slowly") { 400 } else { 1 });
    }
    if q.contains("Name this conversation") {
        return (vec![Line::Text("\"Softer water waves\"".into()), Line::End("stop")], 1);
    }
    if is_learning(b) {
        let found = q.split_once("Learn this:").map_or("none", |(_, rest)| rest.lines().next().unwrap_or(""));
        return (vec![Line::Text(found.replace('|', "\n")), Line::End("stop")], if q.contains("ponder") { 1500 } else { 1 });
    }
    let mut out = vec![];
    if thinks && q.contains("think hard") {
        out.extend((1..=60).map(|n| Line::Think(format!("Thought {n}.\n"))));
    } else if thinks {
        out.extend("The person wants a clear answer. I will keep it short.".split_inclusive(' ').map(|w| Line::Think(w.into())));
    }
    let slow = q.contains("slowly");
    if let Some(calls) = uses(b, &q) {
        out.extend(calls);
        return (out, 5);
    }
    match () {
        _ if q.contains("Where do I live today?") && b.to_string().contains("Sampletown867") => out.extend(words("You live in Sampletown867.")),
        _ if !found(b).is_empty() && q.contains("silent") && !b["messages"].as_array().unwrap().iter().any(is_aside) => {}
        _ if !found(b).is_empty() => {
            let all = format!("I found: {}", found(b).concat());
            if all.len() > 2000 { out.push(Line::Text(all)) } else { out.extend(words(&all)) }
        }
        _ if q.contains("Write this:") => out.extend(words(q.split_once("Write this:").unwrap().1.trim_start())),
        _ if q.starts_with("nothing") => {}
        _ if q.contains("code") => out.extend(words(CODE)),
        _ if q.contains("break") => {
            out.extend(words("Half of an answer that "));
            out.push(Line::Lost);
            return (out, 5);
        }
        _ if slow => (1..=60).for_each(|n| out.push(Line::Text(format!("word{n} ")))),
        // Windows cannot pause for less than 15 ms, so a long text word by word would take forever
        _ if q.len() > 2000 => out.push(Line::Text(format!("You said: {q}"))),
        _ => out.extend(words(&format!("You said: {q}"))),
    }
    out.push(Line::End(if q.contains("toolong") { "length" } else { "stop" }));
    (out, if slow { 50 } else { 5 })
}

/// Writes the answer in the app's own format.
pub fn reply(state: &Shared, app: &str, b: Value, thinks: bool, format: fn(Line) -> String) -> Response {
    state.asked.lock().unwrap().push((app.into(), b.clone()));
    if last_question(&b).contains("busy") && !is_learning(&b) {
        return (StatusCode::TOO_MANY_REQUESTS, Json(json!({ "error": { "message": "Too many requests today" } }))).into_response();
    }
    let (lines, pause) = answer(&b, thinks, state);
    let writing = Writing::new(state.clone());
    let parts = futures_util::stream::iter(lines).then(move |l| {
        let _ = &writing;
        async move {
            // thinking is slow enough to be seen
            let pause = if matches!(l, Line::Think(_)) { 40 } else { pause };
            tokio::time::sleep(Duration::from_millis(pause)).await;
            match l {
                Line::Lost => Err(std::io::Error::other("lost")),
                l => Ok(format(l)),
            }
        }
    });
    Body::from_stream(parts).into_response()
}

/// The way most apps write: one `data:` line at a time.
pub fn openai(l: Line) -> String {
    let event = |delta: Value, end: Value| format!("data: {}\n\n", json!({ "choices": [{ "delta": delta, "finish_reason": end }] }));
    match l {
        Line::Think(t) => event(json!({ "reasoning_content": t }), Value::Null),
        Line::Text(t) => event(json!({ "content": t }), Value::Null),
        // in bits, the way real ones do
        Line::Call(n, name, inputs) => {
            let (a, b) = inputs.split_at(inputs.len() / 2);
            let bit = |call: Value| event(json!({ "tool_calls": [call] }), Value::Null);
            bit(json!({ "index": n, "id": format!("call{n}"), "type": "function", "function": { "name": name, "arguments": a } })) + &bit(json!({ "index": n, "function": { "arguments": b } }))
        }
        Line::End(why) => event(json!({}), json!(why)) + "data: [DONE]\n\n",
        Line::Lost => unreachable!(),
    }
}

pub fn thinks(b: &Value) -> bool {
    let effort = b["reasoning_effort"].as_str().or(b["reasoning"]["effort"].as_str());
    effort.is_some_and(|e| e != "none") || b["reasoning"]["enabled"] == true
}

pub fn has_key(h: &HeaderMap, key: &str) -> bool {
    h.get(AUTHORIZATION).is_some_and(|v| v == &format!("Bearer {key}"))
}

pub fn refuse_key() -> Response {
    (StatusCode::UNAUTHORIZED, Json(json!({ "error": { "message": "Wrong key" } }))).into_response()
}

pub fn no_model() -> Response {
    (StatusCode::NOT_FOUND, Json(json!({ "error": { "message": "No such model" } }))).into_response()
}

impl State {
    pub fn is_ready(&self, app: &str, b: &Value) -> bool {
        self.is_loaded(app, b["model"].as_str().unwrap_or(""))
    }
}


//! A small, closed place where a model can calculate, count and try things out in JavaScript. Small models get
//! numbers, dates and letters wrong in their head, and this right. It reaches no files, no internet and no
//! programs, and has little time and memory, so nobody has to be asked.

use super::{At, Deed, Outcome, Tool, ToolSpec};
use async_trait::async_trait;
use rquickjs::context::EvalOptions;
use rquickjs::{CatchResultExt, Context, Ctx, Function, Runtime, Value as Js};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

pub const CALCULATE: &str = "calculate";

const TIME: Duration = Duration::from_secs(10);
const MEMORY: usize = 256 << 20;
const STACK: usize = 512 << 10;
/// What a model gets to read of it, in letters.
const LONGEST: usize = 4000;

pub struct Calculate;

/// Runs a script to its end. `Err` holds what was printed, and why it stopped.
pub fn run(code: &str) -> Result<String, String> {
    let room = || -> rquickjs::Result<(Runtime, Context)> {
        let runtime = Runtime::new()?;
        runtime.set_memory_limit(MEMORY);
        runtime.set_max_stack_size(STACK);
        let end = Instant::now() + TIME;
        runtime.set_interrupt_handler(Some(Box::new(move || Instant::now() > end)));
        let context = Context::full(&runtime)?;
        Ok((runtime, context))
    };
    let (_runtime, context) = room().map_err(|e| e.to_string())?;
    context.with(|c| {
        c.eval::<(), _>(include_str!("calculate.js")).catch(&c).map_err(|e| e.to_string())?;
        let mut how = EvalOptions::default();
        // models leave out "let" now and then
        how.strict = false;
        let ended = c.eval_with_options::<Js, _>(code, how).catch(&c);
        let (last, why) = match ended {
            Ok(v) => (v, None),
            Err(e) => (Js::new_undefined(c.clone()), Some(first_lines(&e.to_string()))),
        };
        let said = printed(&c, last).unwrap_or_default();
        match why {
            None => Ok(said),
            Some(why) => Err(if said.is_empty() { why } else { format!("{said}\n{why}") }),
        }
    })
}

/// What was printed, or else the value of the last line.
fn printed<'js>(c: &Ctx<'js>, last: Js<'js>) -> rquickjs::Result<String> {
    c.globals().get::<_, Function>("__said")?.call((last,))
}

/// The first line says what went wrong, the next one where.
fn first_lines(why: &str) -> String {
    let why = why.replace("interrupted", "it took longer than 10 seconds");
    why.lines().map(str::trim).filter(|l| !l.is_empty()).take(2).collect::<Vec<_>>().join(" ").replace("eval_script:", "line ")
}

fn code_in(inputs: &Value) -> &str {
    inputs["javascript"].as_str().unwrap_or("")
}

#[async_trait]
impl Tool for Calculate {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: CALCULATE,
            about: "Runs JavaScript and returns what it prints. Use it for every calculation, date, count and order of letters or words, and to try out code or go through all cases, because that goes wrong in your head.".into(),
            inputs: json!({ "type": "object", "required": ["javascript"], "properties": {
                "javascript": { "type": "string", "description": "The code, in JavaScript and not in Python. It prints with console.log and has no imports, files or web page." } } }),
        }
    }

    fn rounds(&self) -> usize {
        12
    }

    fn deed(&self) -> Deed {
        Deed::Looked
    }

    fn starting(&self, inputs: &Value) -> Value {
        json!({ "code": code_in(inputs) })
    }

    async fn run(&self, inputs: Value, at: &At<'_>) -> Outcome {
        let mut shown = self.starting(&inputs);
        let code = code_in(&inputs).to_string();
        if code.trim().is_empty() {
            return Outcome::failed("Nothing was calculated: \"javascript\" was empty.", shown);
        }
        let done = tokio::task::spawn_blocking(move || run(&code)).await.unwrap_or_else(|e| Err(e.to_string()));
        let (Ok(said) | Err(said)) = &done;
        let said = crate::chat::cut(said, LONGEST.min(at.room));
        shown["result"] = json!(said);
        match done {
            Ok(_) if said.is_empty() => Outcome::done("It ran, but printed nothing. Use console.log to see a result.", shown),
            Ok(_) => Outcome::done(said, shown),
            Err(_) => Outcome::failed(format!("It stopped with an error. Only plain JavaScript runs here.\n{said}"), shown),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_calculates_and_says_what_went_wrong() {
        assert_eq!(run("387 * 846 - 9999").as_deref(), Ok("317403"));
        assert_eq!(run("console.log([...'strawberry'].filter(c => c == 'r').length, {a: 1n}); 5").as_deref(), Ok("3 {\"a\":\"1\"}"));
        assert_eq!(run("total = 0; for (const n of [1, 2]) total += n; print(total)").as_deref(), Ok("3"));
        assert_eq!(run("new Date(2019, 2, 14).getDay()").as_deref(), Ok("4"));
        assert_eq!(run("").as_deref(), Ok(""));
        let said = run("print('before'); nothing.here").unwrap_err();
        assert!(said.starts_with("before\n") && said.contains("nothing is not defined"), "{said}");
        assert!(run("new Date().toLocaleDateString('en', { weekday: 'long' })").unwrap_err().contains("getDay"));
        assert!(run("require('fs')").is_err() && run("fetch('http://a.org')").is_err());
    }

    #[test]
    fn a_script_can_neither_take_forever_nor_all_the_memory() {
        let since = Instant::now();
        assert!(run("while (true) {}").unwrap_err().contains("longer than 10 seconds"));
        assert!(since.elapsed() < TIME * 3);
        assert!(run("const all = []; for (;;) all.push('x'.repeat(1e6) + all.length)").unwrap_err().contains("memory"));
        assert!(run("const f = () => f() + 1; f()").is_err());
        assert!(run("for (let n = 0; n < 1e6; n++) print('many words')").unwrap().len() < 200_000);
    }
}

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

const MONTHS: &str = "(Months begin with 0 here: getMonth() is 0 in January and 11 in December.)";
/// Small models write Python however often they are told not to, and repeat it after an error. An example helps.
const PYTHON: &str = "This is Python, but only JavaScript runs here. Write the same in JavaScript. An example, 10 days after 1 March 2024:
const d = new Date(2024, 2, 1); d.setDate(d.getDate() + 10); console.log(d.getFullYear(), d.getMonth() + 1, d.getDate(), 'weekday', d.getDay())";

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
            Err(e) => (Js::new_undefined(c.clone()), Some(what_and_where(&e.to_string(), code))),
        };
        let said = printed(&c, last).unwrap_or_default();
        match why {
            None => Ok(said),
            Some(why) => Err(if said.is_empty() { why } else { format!("{said}\n{why}") }),
        }
    })
}

/// The same, but as kind as the console of a browser: a name may be declared twice, and `return` gives the result. Small
/// models write both, and do it again after an error.
fn run_kindly(code: &str) -> Result<String, String> {
    let mut code = code.to_string();
    for _ in 0..2 {
        let why = match run(&code) {
            Err(why) if why.contains("return not in a function") => why,
            Err(why) if why.contains("redefinition of lexical identifier") => why,
            done => return done,
        };
        // neither can be read as a program at all, so nothing of it was done yet
        code = if why.contains("return not in") { format!("(() => {{\n{code}\n}})()") } else { code.lines().map(with_var).collect::<Vec<_>>().join("\n") };
    }
    run(&code)
}

fn with_var(line: &str) -> String {
    ["const ", "let "].iter().find_map(|w| line.strip_prefix(w)).map_or(line.into(), |rest| format!("var {rest}"))
}

/// What was printed, or else the value of the last line.
fn printed<'js>(c: &Ctx<'js>, last: Js<'js>) -> rquickjs::Result<String> {
    c.globals().get::<_, Function>("__said")?.call((last,))
}

/// The first line says what went wrong, the next one where. A small model finds the place only when it sees it.
fn what_and_where(why: &str, code: &str) -> String {
    let why = why.replace("interrupted", "it took longer than 10 seconds");
    let said = why.lines().map(str::trim).filter(|l| !l.is_empty()).take(2).collect::<Vec<_>>().join(" ").replace("eval_script:", "line ");
    let number = said.rsplit_once("line ").and_then(|(_, at)| at.split(':').next()?.parse::<usize>().ok());
    let line = number.and_then(|n| code.lines().nth(n.checked_sub(1)?)).map(|l| format!("\nThat line is: {}", l.trim())).unwrap_or_default();
    let hint = if said.contains("for control") { "\nA loop is written like this: for (let n = 0; n <= 8; n++)" } else { "" };
    format!("{said}{line}{hint}")
}

/// Months begin with 0 in JavaScript, and small models forget it.
fn forgets_the_months(code: &str) -> bool {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    code.contains("getMonth()") && !code.contains("getMonth()+1") && !code.contains("[")
}

/// A small model that reads "4" takes it for any day.
fn day_in(code: &str, said: &str) -> Option<String> {
    const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    // with a list of names the code says the day itself
    if !code.contains("getDay()") || code.contains('[') {
        return None;
    }
    let day = said.trim().parse::<usize>().ok().and_then(|n| DAYS.get(n));
    Some(day.map_or(format!("(getDay() counts from 0: {}.)", DAYS.join(", ")), |day| format!("(getDay() is {} on a {day}.)", said.trim())))
}

fn is_python(code: &str) -> bool {
    code.lines().map(str::trim).any(|l| {
        ["import ", "from ", "def ", "print(f\"", "print(f'"].iter().any(|w| l.starts_with(w)) || (["for ", "if ", "while ", "else", "elif "].iter().any(|w| l.starts_with(w)) && l.ends_with(':'))
    })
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
                "javascript": { "type": "string", "description": "The code, in JavaScript and not in Python. It prints with console.log and has no imports, files or web page. Months begin with 0. To add days: const d = new Date('2024-03-01'); d.setDate(d.getDate() + 10); console.log(d)" } } }),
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
        let (python, months) = (is_python(&code), forgets_the_months(&code));
        let (done, day) = tokio::task::spawn_blocking(move || {
            let done = run_kindly(&code);
            let day = done.as_ref().ok().and_then(|said| day_in(&code, said));
            (done, day)
        })
        .await
        .unwrap_or_else(|e| (Err(e.to_string()), None));
        let (Ok(said) | Err(said)) = &done;
        let said = crate::chat::cut(said, LONGEST.min(at.room));
        shown["result"] = json!(said);
        match done {
            Ok(_) if said.is_empty() => Outcome::done("It ran, but printed nothing. Use console.log to see a result.", shown),
            Ok(_) if day.is_some() => Outcome::done(format!("{said}\n{}", day.unwrap_or_default()), shown),
            Ok(_) if months => Outcome::done(format!("{said}\n{MONTHS}"), shown),
            Ok(_) => Outcome::done(said, shown),
            Err(_) if python => Outcome::failed(PYTHON, shown),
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
        let said = run("let a = 1;\nfor (y from 0 to 8) {}").unwrap_err();
        assert!(said.contains("That line is: for (y from 0 to 8) {}\nA loop is written like this"), "{said}");
        assert!(run("require('fs')").is_err() && run("fetch('http://a.org')").is_err());
    }

    #[test]
    fn a_day_stays_the_same_day_in_every_time_zone() {
        let is = |code: &str, day: &str| assert_eq!(run(code).as_deref(), Ok(day), "{code}");
        is("const d = new Date(2025, 10, 5); d.setDate(d.getDate() + 200); d.toISOString().slice(0, 10)", "2026-05-24");
        is("const d = new Date('2025-11-05'); d.setDate(d.getDate() + 200); d", "Sunday, May 24, 2026, 00:00:00");
        is("new Date('March 14, 2019').toLocaleDateString('en-US', { weekday: 'long' })", "Thursday");
        is("new Date('2019-03-14T23:30').toISOString()", "2019-03-14T23:30:00.000Z");
        is("new Date(2019, 2, 14).toLocaleDateString()", "2019-03-14");
        is("(new Date(2025, 2, 31) - new Date(2025, 2, 29)) / 864e5", "2");
        is("[new Date() instanceof Date, typeof Date(), new Date('no') + '', Date.UTC(1970, 0, 2)]", r#"[true,"string","Invalid Date",86400000]"#);
        is("JSON.stringify({ d: new Date(2024, 0, 1) })", r#"{"d":"2024-01-01T00:00:00.000Z"}"#);
        assert_eq!(day_in("new Date(2019, 2, 14).getDay()", "4").as_deref(), Some("(getDay() is 4 on a Thursday.)"));
        assert!(day_in("print(d.getDay(), 1)", "4 1").unwrap().contains("0: Sunday, Monday"));
        assert_eq!((day_in("2 + 2", "4"), day_in("names[d.getDay()]", "Friday")), (None, None));
        assert!(forgets_the_months("d.getMonth() + '-'") && !forgets_the_months("d.getMonth() + 1"));
    }

    #[test]
    fn a_name_twice_and_a_return_are_forgiven() {
        let code = "const year = 2025;\nconst year = year + 1;\nreturn `It is ${year}`;";
        assert!(run(code).is_err());
        assert_eq!(run_kindly(code).as_deref(), Ok("It is 2026"));
        assert_eq!(run_kindly("return 2 + 2").as_deref(), Ok("4"));
        assert!(run_kindly("let a = 1;\nnothing.here").unwrap_err().contains("not defined"));
    }

    #[test]
    fn python_is_told_apart() {
        assert!(is_python("from datetime import datetime\nprint(1)") && is_python("x = 1\nfor i in range(3):\n    x += i"));
        assert!(!is_python("for (const n of [1, 2]) {\n  if (n) print(n)\n}\nconst from = 1") && !is_python("387 * 846"));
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

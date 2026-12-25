//! Running the little programs an answer holds. Models write one to find a result, and small ones then guess what it
//! would print instead of calculating with it. So they are told what it really prints, and say their answer again.
//! Whoever judges an answer is told as well.

use crate::chat::cut;
use crate::tools::calculate;
use std::collections::HashSet;

/// Programs looked at in one answer, and how much of what each prints is told, in letters.
const MOST: usize = 3;
const LONGEST: usize = 500;
/// These need a page or a computer around them.
const NOT_ALONE: [&str; 7] = ["document", "window", "require(", "import ", "process.", "fetch(", "prompt("];

fn programs(answer: &str) -> Vec<&str> {
    answer
        .split("```")
        .skip(1)
        .step_by(2)
        .filter_map(|b| b.split_once('\n'))
        .filter(|(name, code)| ["js", "javascript"].contains(&name.trim().to_lowercase().as_str()) && code.contains("console.log") && !NOT_ALONE.iter().any(|w| code.contains(w)))
        .map(|(_, code)| code)
        .take(MOST)
        .collect()
}

/// What they print, or that one can't run at all. None when there is nothing to tell.
pub fn ran(answer: &str) -> Option<String> {
    let said: Vec<String> = programs(answer)
        .into_iter()
        .filter_map(|code| match calculate::run(code) {
            Ok(said) if !said.is_empty() => Some(format!("Its JavaScript was run and really prints:\n{}", cut(&said, LONGEST))),
            // it fails also where none of it is used, so it is not written right. Anything else can come from what this
            // place doesn't have.
            Err(why) if calculate::run(&format!("if (false) {{\n{code}\n}}")).is_err() => Some(format!("Its JavaScript was run and stopped at once: {}", cut(&why, LONGEST))),
            _ => None,
        })
        .collect();
    (!said.is_empty()).then(|| said.join("\n"))
}

/// What the programs print that the answer doesn't say anywhere else.
pub fn unsaid(answer: &str) -> Option<String> {
    let words = |t: &str| t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect::<HashSet<_>>();
    let said: Vec<String> = programs(answer)
        .into_iter()
        .filter_map(|code| Some((code, calculate::run(code).ok().filter(|s| !s.trim().is_empty())?)))
        .filter(|(code, said)| !words(said).is_subset(&words(&answer.replacen(code, "", 1))))
        .map(|(_, said)| cut(&said, LONGEST).to_string())
        .collect();
    (!said.is_empty()).then(|| said.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_program_prints_is_told_and_not_what_was_guessed() {
        let answer = "Counting:\n```js\nlet n = 0;\nfor (const c of 'between trees') if (c === 'e') n++;\nconsole.log(n);\n```\nAnswer: 7";
        assert_eq!(ran(answer).as_deref(), Some("Its JavaScript was run and really prints:\n5"));
        assert_eq!(unsaid(answer).as_deref(), Some("5"));
        assert_eq!(unsaid(&answer.replace("Answer: 7", "Answer: **5**")), None);
        assert!(ran("```javascript\nconsole.log(1\n```").unwrap().contains("stopped at once: "));
        let other = "```js\nconsole.log(document.title)\n```\n```python\nprint(1)\n```\n```js\nconsole.log(notHere)\n```";
        assert_eq!((ran(other), unsaid(other), ran("No code.")), (None, None, None));
    }
}

//! What a model is told while it works on an answer with Max. Measured on a real small model: try any change to
//! these words there as well.

/// Ways to go at a question again. Most tries are without any, the way a model answers best: it never writes the same
/// twice. More words here made a small model forget its calculator, and be right less often. The few there are lead
/// somewhere else, for a question where the first idea is always the same wrong one.
pub const WAYS: [&str; 7] = [
    "",
    "First decide what a perfect answer would have to contain, as an expert who does this every day. Then write exactly that.",
    "",
    "First find what is easy to get wrong here: a trap in the words, a special case, something people overlook. Then answer.",
    "",
    "Do it in another way than most people would. Then hold the result against the question, word by word.",
    "",
];

/// Added to each try and each look at an answer, for a model that can use tools. Small ones stay in their head otherwise.
pub const TOOL: &str = "\n\nUse calculate for every number, count, date and order, and to run code. Don't do any of that in your head, also when it looks easy.";

pub fn again(way: &str) -> String {
    if way.is_empty() {
        return String::new();
    }
    format!("\n\n[How to go at it this time: {way} Then give the whole answer, as if it were your only one, without a word about this note.]")
}

pub fn found(what: &str) -> String {
    format!("\n\n[This was looked up for it:\n{what}\n]")
}

/// What opening a page showed, see open.rs.
pub fn opened(trouble: &[String]) -> String {
    match trouble {
        [] => "It was opened and its buttons and keys were pressed, and no errors came up.".into(),
        all => format!("It was opened and its buttons and keys were pressed, and this went wrong:\n- {}", all.join("\n- ")),
    }
}

/// Said when a model wrote a program and guessed what comes out, see ran.rs.
pub fn prints(what: &str) -> String {
    format!("Your JavaScript was run now, and this is what it really prints:\n{what}\n\nSay your whole answer again with that instead of what you guessed, as if it were the first time.")
}

/// Answers are called by letters. With numbers, a small model that found "16" said that answer 16 is the best.
fn letter(n: usize) -> char {
    (b'A' + n as u8) as char
}

/// Several answers side by side, each with what is known about it.
pub fn compare(answers: &[(&str, Option<String>)]) -> String {
    let all: String = answers.iter().enumerate().map(|(n, (a, known))| format!("\n\n=== Answer {} ===\n{a}{}", letter(n), known.as_ref().map(|k| format!("\n(About answer {}: {k})", letter(n))).unwrap_or_default())).collect();
    format!(
        "\n\n[Don't answer this yourself now. Here are {} answers that were written to it, each without knowing the others.{all}\n\n=== End ===\n\nFind the best one. Any of them can be wrong, also when several say the same.\n1. Where do they differ in what they say or do? Work out yourself, step by step, who is right in each of these places.\n2. Which one does everything that was asked, in the way it was asked? A right answer goes before one that only looks better, and more than was asked is not better.\nEnd with a line that holds only \"Best:\" and its letter.]",
        answers.len()
    )
}

/// What was said while comparing, for whoever repairs the best of them and doesn't see the others.
pub fn judged(n: usize, said: &str) -> String {
    format!("(It was compared with others. In these notes it is called Answer {}.)\n\n{said}", letter(n))
}

/// Looking for mistakes, each time with other eyes.
pub const EYES: [&str; 3] = [
    "Solve it yourself first, from scratch, without looking at the answer. Then compare. Work out every number, date, count and claim in the answer again, and follow any code with a real example.",
    "List everything that was asked for, also the small things: each part, the form, the length, the language, what it must not do. Then look for each one whether the answer really does it.",
    "Take the answer as the person who asked and will now rely on it. What goes wrong when they use it? Is something missing, unclear or not true? In a page, a game or a program, go through every button, key and case.",
];

pub fn check(answer: &str, eyes: &str, known: Option<&str>) -> String {
    let known = known.map(|k| format!("\n(About this answer: {k})")).unwrap_or_default();
    format!(
        "\n\n[This answer is about to be given:\n\n=== Answer ===\n{answer}{known}\n=== End ===\n\nLook for real mistakes in it. {eyes}\nOnly what is wrong or missing counts, not what could be said in another way. When you find something, say exactly where, why it is wrong, and what is right.\nEnd with a line that holds only \"Verdict: fine\" or \"Verdict: repair\".]"
    )
}

pub fn better(answer: &str, notes: &str) -> String {
    format!(
        "\n\n[This is the best answer so far:\n\n=== Answer ===\n{answer}\n=== End ===\n\nThis was said about it, and can be wrong itself:\n\n{notes}\n\n=== End ===\n\nWrite the final answer. Work out yourself whether each of these points is right. Repair what is really wrong, add what is really missing, and leave the rest as it is, just as complete as before. Write only the answer itself, not a word about this note or about what you changed.]"
    )
}

/// Going over work in the project's folder again. Prometheus says these itself, one after the other.
pub const REVIEWS: [&str; 3] = [
    "Now look at your work as a strict stranger who has to find what is wrong with it. Open every file you changed again and read it line by line. Compare it with everything I asked for. Repair each mistake and each missing thing you find, with your tools.",
    "Now test your work. Run the tests, the build or the program itself if you can, also with unusual inputs and empty ones. If you can't, follow the code by hand with real examples. Repair everything that goes wrong, with your tools, and test again.",
    "Now think of the person who will use this. Go through every button, key, file and case, the first time it is opened and the hundredth. Repair what would disappoint or confuse them, with your tools. Don't add what I didn't ask for.",
];
pub const REVIEWED: &str = " If everything is right already, change nothing and say so in one sentence.";
pub const TELL: &str = "All of the work is done now. Write your last message to me about the whole task: what you made or changed, how I can try it, and what you could not check. Say it as if this were your first message to me, without a word about looking it over.";

/// Asked before all of this, of short messages only.
pub fn is_talk(words: &str) -> String {
    format!("Somebody writes this in a chat: \"{words}\"\n\nIs it only a greeting, thanks, praise or small talk? It is not when there is something to answer, find out or do. It is also not when it says yes or tells to go on, as in \"yes\", \"ok\", \"do it\" or \"continue\". Reply with yes or no.")
}

/// The first letter after the last "Best", or the last one in the last line.
pub fn best_in(said: &str, of: usize) -> Option<usize> {
    let lines: Vec<&str> = said.lines().filter(|l| !l.trim().is_empty()).collect();
    let name = |word: &&str| matches!(word.as_bytes(), [b'A'..=b'Z']);
    let words = |t: &str| t.split(|c: char| !c.is_alphanumeric()).filter(name).map(|w| (w.as_bytes()[0] - b'A') as usize).collect::<Vec<_>>();
    let after = lines.iter().rev().find_map(|l| {
        let at = ["Best", "best", "BEST"].iter().filter_map(|w| l.rfind(w)).max()?;
        words(&l[at..]).first().copied()
    });
    let last = lines.last().and_then(|l| words(l).pop());
    after.or(last).filter(|n| *n < of)
}

/// What it found, when it says that there is something to repair.
pub fn wrong_in(said: &str) -> Option<&str> {
    let low = said.to_lowercase();
    let at = low.rfind("verdict")?;
    let verdict = &low[at..];
    if !verdict.contains("repair") || verdict.contains("no repair") || verdict.contains("nothing to repair") {
        return None;
    }
    // some letters change their length when they are made small
    let what = said.get(..at).unwrap_or(said).trim_end_matches(|c: char| c.is_whitespace() || "*#_\"".contains(c));
    Some(what).filter(|w| !w.trim().is_empty())
}

/// Two answers that only differ in spaces and in what makes words bold are the same.
pub fn same(a: &str, b: &str) -> bool {
    let bare = |t: &str| t.chars().filter(|c| !c.is_whitespace() && !"*_`#".contains(*c)).flat_map(char::to_lowercase).collect::<String>();
    bare(a) == bare(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_is_found_however_it_is_written() {
        assert_eq!(best_in("Answer A is wrong.\n\n**Best: C**", 4), Some(2));
        assert_eq!(best_in("The best is hard to say.\nBest: Answer B", 4), Some(1));
        assert_eq!(best_in("Best: A\n\n", 4), Some(0));
        assert_eq!(best_in("I take\nAnswer D", 4), Some(3));
        assert_eq!(best_in("**BEST:** B.", 4), Some(1));
        // the result, a letter that nobody has, and no choice at all
        assert_eq!(best_in("Best: 3", 4), None);
        assert_eq!(best_in("Best: K", 4), None);
        assert_eq!(best_in("None of them.", 4), None);
    }

    #[test]
    fn a_verdict_is_only_believed_when_it_is_clear() {
        assert_eq!(wrong_in("The sum is 12, not 13.\n\n**Verdict: repair**"), Some("The sum is 12, not 13."));
        assert_eq!(wrong_in("All good.\nVerdict: fine"), None);
        assert_eq!(wrong_in("Verdict: nothing to repair"), None);
        assert_eq!(wrong_in("The verdict was hard. It has a mistake."), None);
        assert_eq!(wrong_in("Verdict: repair"), None);
    }

    #[test]
    fn answers_are_the_same_without_their_marks() {
        assert!(same("**Paris** is it.", "Paris  is it."));
        assert!(!same("It is 5.", "It is -5."));
    }
}

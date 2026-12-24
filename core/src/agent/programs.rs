//! The programs of one answer. A program that takes long, or never ends by itself such as a web server,
//! goes on while the model does something else, and ends with the answer at the latest.

use crate::problem::{Problem, Result};
use regex::Regex;
use std::process::Stdio;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

/// How much of what a program writes is kept: the beginning, and the latest.
const HEAD: usize = 20_000;
const TAIL: usize = 100_000;

#[derive(Default)]
struct Written {
    head: String,
    tail: String,
    lost: bool,
    /// How much of all that was written has been told to the model.
    total: usize,
    told: usize,
}

impl Written {
    fn add(&mut self, new: &str) {
        self.total += new.len();
        let room = HEAD.saturating_sub(self.head.len());
        let at = floor(new, if self.tail.is_empty() && !self.lost { room } else { 0 });
        self.head.push_str(&new[..at]);
        self.tail.push_str(&new[at..]);
        if self.tail.len() > TAIL * 2 {
            let from = floor(&self.tail, self.tail.len() - TAIL);
            self.tail.drain(..from);
            self.lost = true;
        }
    }

    /// What was not told yet.
    fn news(&mut self) -> String {
        let new = self.total - self.told;
        self.told = self.total;
        let gap = if self.lost && new > self.tail.len() { "\n[... left out ...]\n" } else { "" };
        let all = format!("{}{gap}{}", self.head, self.tail);
        let from = floor(&all, all.len().saturating_sub(if gap.is_empty() { new } else { all.len() }));
        all[from..].into()
    }

    fn end(&self, letters: usize) -> String {
        let all = format!("{}{}", self.head, self.tail);
        all[floor(&all, all.len().saturating_sub(letters))..].into()
    }
}

/// The nearest place at or before `at` where a letter begins.
fn floor(s: &str, at: usize) -> usize {
    (0..=at.min(s.len())).rev().find(|n| s.is_char_boundary(*n)).unwrap_or(0)
}

#[derive(Clone)]
struct One {
    written: Arc<Mutex<Written>>,
    /// The exit code once it has ended, -1 when it was stopped.
    ended: watch::Receiver<Option<i32>>,
    stop: CancellationToken,
    started: Instant,
}

/// Where a program is now.
pub struct Now {
    /// What it wrote since the last look.
    pub news: String,
    pub code: Option<i32>,
    pub ran: Duration,
}

#[derive(Default)]
pub struct Programs(Mutex<Vec<One>>);

impl Programs {
    /// Returns its number.
    pub fn start(&self, mut command: Command) -> Result<usize> {
        command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
        let mut child = command.spawn().map_err(|e| Problem::new("cannot_run").detail(e.to_string()))?;
        let written = Arc::<Mutex<Written>>::default();
        let stop = CancellationToken::new();
        let (tell, ended) = watch::channel(None);
        let readers = [child.stdout.take().map(|o| read(o, written.clone())), child.stderr.take().map(|o| read(o, written.clone()))];
        let stopped = stop.clone();
        tokio::spawn(async move {
            let code = tokio::select! {
                end = child.wait() => end.ok().and_then(|s| s.code()).unwrap_or(-1),
                _ = stopped.cancelled() => {
                    let _ = child.kill().await;
                    -1
                }
            };
            // the last words can come after the end, but something it left behind may hold the line open
            for r in readers.into_iter().flatten() {
                let _ = tokio::time::timeout(Duration::from_millis(500), r).await;
            }
            let _ = tell.send(Some(code));
        });
        let mut all = self.0.lock().unwrap();
        all.push(One { written, ended, stop, started: Instant::now() });
        Ok(all.len())
    }

    fn one(&self, number: usize) -> Option<One> {
        self.0.lock().unwrap().get(number.checked_sub(1)?).cloned()
    }

    /// Waits until it ends, but not longer than `most`. `show` gets its latest words while it runs.
    pub async fn wait(&self, number: usize, most: Duration, mut show: impl FnMut(String)) -> Option<Now> {
        let mut one = self.one(number)?;
        let from = Instant::now();
        let mut shown = 0;
        loop {
            let left = most.saturating_sub(from.elapsed());
            tokio::select! {
                end = one.ended.wait_for(Option::is_some) => { let _ = end; break }
                _ = tokio::time::sleep(left.min(Duration::from_secs(1))) => {}
            }
            if left.is_zero() {
                break;
            }
            let w = one.written.lock().unwrap();
            if w.total != shown {
                shown = w.total;
                let end = tidy(&w.end(2000));
                drop(w);
                show(end);
            }
        }
        let code = *one.ended.borrow();
        let news = tidy(&one.written.lock().unwrap().news());
        Some(Now { news, code, ran: one.started.elapsed() })
    }

    /// Waits for the end of the first one. Its exit code, and what it wrote last.
    pub async fn over(&self) -> Option<(i32, String)> {
        let mut one = self.one(1)?;
        let code = one.ended.wait_for(Option::is_some).await.ok().and_then(|c| *c).unwrap_or(-1);
        Some((code, self.last_words(3000)))
    }

    pub fn last_words(&self, letters: usize) -> String {
        self.one(1).map(|o| tidy(&o.written.lock().unwrap().end(letters))).unwrap_or_default()
    }

    pub async fn stop(&self, number: usize) -> Option<Now> {
        self.one(number)?.stop.cancel();
        self.wait(number, Duration::from_secs(10), |_| {}).await
    }

    pub async fn stop_all(&self) {
        let all: Vec<One> = self.0.lock().unwrap().clone();
        all.iter().for_each(|o| o.stop.cancel());
        for mut o in all {
            let _ = tokio::time::timeout(Duration::from_secs(10), o.ended.wait_for(Option::is_some)).await;
        }
    }
}

fn read(mut from: impl AsyncRead + Unpin + Send + 'static, to: Arc<Mutex<Written>>) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut data = vec![0u8; 8192];
        let mut kept = 0;
        while let Ok(n) = from.read(&mut data[kept..]).await {
            if n == 0 {
                break;
            }
            let have = kept + n;
            // a letter can be cut in two at the end of a piece
            let whole = match std::str::from_utf8(&data[..have]) {
                Err(e) if e.error_len().is_none() => e.valid_up_to(),
                _ => have,
            };
            to.lock().unwrap().add(&String::from_utf8_lossy(&data[..whole]));
            data.copy_within(whole..have, 0);
            kept = have - whole;
        }
        to.lock().unwrap().add(&String::from_utf8_lossy(&data[..kept]));
    })
}

/// Takes out colours, and progress bars that were drawn over each other.
fn tidy(text: &str) -> String {
    static SIGNS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\x1b\[[0-9;?]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b.|[\x00-\x08\x0b\x0c\x0e-\x1a]").unwrap());
    let plain = SIGNS.replace_all(text, "").replace("\r\n", "\n");
    let lines: Vec<&str> = plain.split('\n').map(|l| l.trim_end_matches('\r').rsplit('\r').next().unwrap_or("").trim_end()).collect();
    lines.join("\n").trim_end().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_and_progress_bars_are_taken_out() {
        assert_eq!(tidy("\x1b[32mok\x1b[0m\r\n10%\r50%\r100%\r\ndone\n"), "ok\n100%\ndone");
    }

    #[test]
    fn a_flood_keeps_its_beginning_and_its_end() {
        let mut w = Written::default();
        w.add("first é\n");
        for n in 0..100_000 {
            w.add(&format!("line {n}\n"));
        }
        let news = w.news();
        assert!(news.starts_with("first é\nline 0\n") && news.ends_with("line 99999\n") && news.contains("left out"));
        assert!(news.len() < HEAD + TAIL * 2 + 100);
        w.add("more\n");
        assert_eq!((w.news().as_str(), w.news().as_str()), ("more\n", ""));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_program_can_go_on_and_be_stopped() {
        let p = Programs::default();
        let sh = |line: &str| { let mut c = Command::new("sh"); c.args(["-c", line]); c };
        let one = p.start(sh("echo hi; echo oh >&2; exit 3")).unwrap();
        let now = p.wait(one, Duration::from_secs(5), |_| {}).await.unwrap();
        assert_eq!((now.code, now.news.contains("hi"), now.news.contains("oh")), (Some(3), true, true));
        let two = p.start(sh("echo ready; exec sleep 60")).unwrap();
        let now = p.wait(two, Duration::from_millis(300), |_| {}).await.unwrap();
        assert_eq!((now.code, now.news.as_str()), (None, "ready"));
        assert_eq!(p.stop(two).await.unwrap().code, Some(-1));
        assert!(p.wait(9, Duration::ZERO, |_| {}).await.is_none());
    }
}

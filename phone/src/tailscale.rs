//! Reaches the phone through Tailscale: a private network of the person's own devices, encrypted from
//! end to end. `tailscale serve` gives the door a real https address that only those devices can open.
//!
//! Never `tailscale funnel`, which would put it on the public internet. Funnel only works on the ports
//! 443, 8443 and 10000, so ours can't be turned into one by mistake, and the door refuses it as well.

use crate::link::{Link, Reach};
use async_trait::async_trait;
use prometheus_core::problem::Problem;
use serde_json::Value;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::Command;
use tokio::time::timeout;

/// Not 443, so that anything else the person serves there stays as it is.
const PORT: u16 = 4747;
const QUICK: Duration = Duration::from_secs(15);

pub struct Tailscale {
    program: PathBuf,
}

impl Default for Tailscale {
    fn default() -> Self {
        let folder = std::env::var_os("ProgramFiles").map_or_else(|| PathBuf::from(r"C:\Program Files"), PathBuf::from);
        Tailscale { program: folder.join("Tailscale").join("tailscale.exe") }
    }
}

impl Tailscale {
    #[cfg(test)]
    fn at(program: PathBuf) -> Self {
        Tailscale { program }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(&self.program);
        c.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
        // no black window for a moment
        #[cfg(windows)]
        c.creation_flags(0x0800_0000);
        c
    }

    /// This PC's name in the private network, such as "pc.name.ts.net".
    async fn name(&self) -> Result<String, Reach> {
        let output = match timeout(QUICK, self.command(&["status", "--json", "--peers=false"]).output()).await {
            Ok(Ok(o)) => o,
            Ok(Err(e)) => return Err(trouble(e.to_string())),
            Err(_) => return Err(trouble("status")),
        };
        // when its service is stopped, there is only a message
        let Ok(now) = serde_json::from_slice::<Value>(&output.stdout) else { return Err(Reach::SignedOut) };
        match now["BackendState"].as_str() {
            Some("Running") => {}
            Some("Starting") => return Err(Reach::Starting),
            _ => return Err(Reach::SignedOut),
        }
        let name = now["Self"]["DNSName"].as_str().unwrap_or_default().trim_end_matches('.').to_lowercase();
        if name.is_empty() { Err(Reach::Trouble { problem: Problem::new("phone_no_name") }) } else { Ok(name) }
    }

    async fn serve(&self, port: u16, say: &(dyn Fn(Reach) + Send + Sync)) -> Result<(), Reach> {
        let (at, to) = (format!("--https={PORT}"), format!("http://127.0.0.1:{port}"));
        let mut child = self.command(&["serve", "--bg", &at, &to]).spawn().map_err(|e| trouble(e.to_string()))?;
        let mut lines = BufReader::new(child.stdout.take().expect("piped")).lines();
        let mut errors = child.stderr.take().expect("piped");
        let (mut told, mut asked) = (String::new(), None);
        let reading = async {
            // it waits here by itself until the person has allowed it on that page
            while let Ok(Some(line)) = lines.next_line().await {
                if let Some(url) = to_allow(&line) {
                    let page = Reach::Allow { url: url.into() };
                    say(page.clone());
                    asked = Some(page);
                }
            }
        };
        let telling = errors.read_to_string(&mut told);
        // a page nobody opens must not hold this forever: it is asked for again
        let ended = timeout(Duration::from_secs(600), async { tokio::join!(reading, telling, child.wait()).2 }).await;
        match (ended, asked) {
            // allowed by now, or it did not wait for that: the next try tells
            (_, Some(page)) => Err(page),
            (Ok(Ok(status)), None) if status.success() => Ok(()),
            (Ok(Ok(_)), None) => Err(trouble(told)),
            (Ok(Err(e)), None) => Err(trouble(e.to_string())),
            (Err(_), None) => Err(trouble("serve")),
        }
    }
}

/// The page where the person allows this. Only one of Tailscale itself is ever shown.
fn to_allow(line: &str) -> Option<&str> {
    let line = line.trim();
    (line.starts_with("https://login.tailscale.com/") && !line.contains(char::is_whitespace)).then_some(line)
}

fn trouble(detail: impl Into<String>) -> Reach {
    Reach::Trouble { problem: Problem::new("phone_link").app("Tailscale").detail(detail) }
}

#[async_trait]
impl Link for Tailscale {
    async fn up(&self, port: u16, say: &(dyn Fn(Reach) + Send + Sync)) -> Reach {
        if !self.program.exists() {
            return Reach::Missing;
        }
        let name = match self.name().await {
            Ok(name) => name,
            Err(why) => return why,
        };
        match self.serve(port, say).await {
            Ok(()) => Reach::Ready { address: format!("https://{name}:{PORT}") },
            Err(why) => why,
        }
    }

    async fn down(&self) {
        if self.program.exists() {
            let _ = timeout(QUICK, self.command(&["serve", &format!("--https={PORT}"), "off"]).output()).await;
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Mutex;

    /// A pretend tailscale: `status` and `serve` do what these lines say, and every use is written down.
    fn pretend(status: &str, serve: &str) -> (tempfile::TempDir, Tailscale) {
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join("tailscale");
        std::fs::write(&at, format!("#!/bin/sh\necho \"$@\" >> \"{}/log\"\ncase \"$1\" in status) {status};; serve) {serve};; esac\n", dir.path().display())).unwrap();
        std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).unwrap();
        (dir, Tailscale::at(at))
    }
    const RUNNING: &str = r#"echo '{"BackendState":"Running","Self":{"DNSName":"My-PC.tail1.ts.net."}}'"#;

    async fn up(t: &Tailscale) -> (Reach, Vec<Reach>) {
        let said = Mutex::new(vec![]);
        let end = t.up(5000, &|r| said.lock().unwrap().push(r)).await;
        (end, said.into_inner().unwrap())
    }

    #[tokio::test]
    async fn gives_an_address_and_takes_it_back() {
        let (dir, t) = pretend(RUNNING, "true");
        assert_eq!(up(&t).await.0, Reach::Ready { address: "https://my-pc.tail1.ts.net:4747".into() });
        t.down().await;
        let log = std::fs::read_to_string(dir.path().join("log")).unwrap();
        assert_eq!(log.lines().collect::<Vec<_>>(), ["status --json --peers=false", "serve --bg --https=4747 http://127.0.0.1:5000", "serve --https=4747 off"]);
    }

    #[tokio::test]
    async fn says_what_is_missing() {
        assert_eq!(up(&Tailscale::at("/nowhere/tailscale".into())).await.0, Reach::Missing);
        for status in ["echo stopped >&2; exit 1", r#"echo '{"BackendState":"NeedsLogin","Self":{}}'"#, r#"echo '{"BackendState":"Stopped"}'"#] {
            assert_eq!(up(&pretend(status, "true").1).await.0, Reach::SignedOut, "{status}");
        }
        let (_dir, t) = pretend(r#"echo '{"BackendState":"Running","Self":{"DNSName":""}}'"#, "true");
        assert!(matches!(up(&t).await.0, Reach::Trouble { problem } if problem.code == "phone_no_name"));
        let (_dir, t) = pretend(RUNNING, "echo 'not today' >&2; exit 1");
        assert!(matches!(up(&t).await.0, Reach::Trouble { problem } if problem.detail.as_deref() == Some("not today")));
    }

    #[tokio::test]
    async fn shows_the_page_where_it_is_allowed() {
        let page = "https://login.tailscale.com/f/serve?node=abc";
        let (_dir, t) = pretend(RUNNING, &format!("echo; echo 'To enable, visit:'; echo; echo '         {page}'; echo 'https://elsewhere.example/'; sleep 0.2; echo Success."));
        let (end, said) = up(&t).await;
        assert_eq!(said, [Reach::Allow { url: page.into() }]);
        // only the next try knows whether it was allowed
        assert_eq!(end, said[0]);
    }
}

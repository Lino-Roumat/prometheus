//! Phones that were added in 1.6.0 come through Tailscale: a private network of the person's own devices.
//! `tailscale serve` gives the door an https address that only those devices can open. This goes away
//! once nobody needs it: new phones have the app, which brings a line of its own.
//!
//! Never `tailscale funnel`, which would put it on the public internet. Funnel only works on the ports
//! 443, 8443 and 10000, so ours can't be turned into one by mistake, and the door refuses it as well.

use crate::link::OldRoad;
use async_trait::async_trait;
use serde_json::Value;
use std::path::PathBuf;
use std::process::{Output, Stdio};
use std::time::Duration;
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

    async fn run(&self, args: &[&str]) -> Option<Output> {
        let mut c = Command::new(&self.program);
        c.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
        // no black window for a moment
        #[cfg(windows)]
        c.creation_flags(0x0800_0000);
        timeout(QUICK, c.output()).await.ok()?.ok().filter(|o| o.status.success())
    }

    /// This PC's name in the private network, such as "pc.name.ts.net".
    async fn name(&self) -> Option<String> {
        let now: Value = serde_json::from_slice(&self.run(&["status", "--json", "--peers=false"]).await?.stdout).ok()?;
        let name = now["Self"]["DNSName"].as_str()?.trim_end_matches('.').to_lowercase();
        (now["BackendState"] == "Running" && !name.is_empty()).then_some(name)
    }
}

#[async_trait]
impl OldRoad for Tailscale {
    async fn up(&self, port: u16) -> Option<String> {
        let name = self.name().await?;
        self.run(&["serve", "--bg", &format!("--https={PORT}"), &format!("http://127.0.0.1:{port}")]).await?;
        Some(format!("https://{name}:{PORT}"))
    }

    async fn down(&self) {
        self.run(&["serve", &format!("--https={PORT}"), "off"]).await;
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// A pretend tailscale: `status` and `serve` do what these lines say, and every use is written down.
    fn pretend(status: &str, serve: &str) -> (tempfile::TempDir, Tailscale) {
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join("tailscale");
        std::fs::write(&at, format!("#!/bin/sh\necho \"$@\" >> \"{}/log\"\ncase \"$1\" in status) {status};; serve) {serve};; esac\n", dir.path().display())).unwrap();
        std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).unwrap();
        (dir, Tailscale::at(at))
    }
    const RUNNING: &str = r#"echo '{"BackendState":"Running","Self":{"DNSName":"My-PC.tail1.ts.net."}}'"#;

    #[tokio::test]
    async fn gives_an_address_and_takes_it_back() {
        let (dir, t) = pretend(RUNNING, "true");
        assert_eq!(t.up(5000).await.unwrap(), "https://my-pc.tail1.ts.net:4747");
        t.down().await;
        let log = std::fs::read_to_string(dir.path().join("log")).unwrap();
        assert_eq!(log.lines().collect::<Vec<_>>(), ["status --json --peers=false", "serve --bg --https=4747 http://127.0.0.1:5000", "serve --https=4747 off"]);
    }

    #[tokio::test]
    async fn gives_none_when_it_is_not_there() {
        assert_eq!(Tailscale::at("/nowhere/tailscale".into()).up(1).await, None);
        for status in ["echo stopped >&2; exit 1", r#"echo '{"BackendState":"NeedsLogin","Self":{}}'"#, r#"echo '{"BackendState":"Stopped"}'"#, r#"echo '{"BackendState":"Running","Self":{"DNSName":""}}'"#] {
            assert_eq!(pretend(status, "true").1.up(1).await, None, "{status}");
        }
        assert_eq!(pretend(RUNNING, "exit 1").1.up(1).await, None);
    }
}

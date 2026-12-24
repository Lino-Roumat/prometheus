//! Manual updates. Only native code chooses the release, download URL and installer path.
//! Trust GitHub's HTTPS API and the project's release workflow, never a URL from a chat.
use crate::problem::{Problem, Result};
use reqwest::{redirect, Client};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::Path;
use std::time::Duration;

const API: &str = "https://api.github.com/repos/Lino-Roumat/prometheus";
const DOWNLOAD: &str = "https://github.com/Lino-Roumat/prometheus/releases/download";
const ACTIONS: u64 = 41898282;
const MAX_SIZE: u64 = 256 * 1024 * 1024;
const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// Whether new versions of this app come from a repository.
pub(crate) fn comes_from(repo: &str) -> bool {
    API.rsplit("/repos/").next().is_some_and(|ours| ours.eq_ignore_ascii_case(repo))
}

fn invalid() -> Problem { Problem::new("update_unverified") }
fn network(_: reqwest::Error) -> Problem { Problem::new("update_network") }

fn version(s: &str) -> Result<[u32; 3]> {
    let mut parts = s.split('.');
    let mut numbers = [0; 3];
    for n in &mut numbers {
        let p = parts.next().ok_or_else(invalid)?;
        *n = p.parse().map_err(|_| invalid())?;
        if p != n.to_string() { return Err(invalid()); }
    }
    if parts.next().is_some() { return Err(invalid()); }
    Ok(numbers)
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Release {
    pub version: String,
    size: u64,
    #[serde(skip)]
    commit: String,
    #[serde(skip)]
    digest: String,
}

fn actions(user: &Value) -> bool {
    user["id"] == ACTIONS && user["login"] == "github-actions[bot]"
}

fn release(data: &Value, current: &str) -> Result<Option<Release>> {
    let tag = data["tag_name"].as_str().and_then(|v| v.strip_prefix('v')).ok_or_else(invalid)?;
    if data["draft"] != false || data["prerelease"] != false { return Err(invalid()); }
    if version(tag)? <= version(current)? { return Ok(None); }
    let commit = data["target_commitish"].as_str().ok_or_else(invalid)?;
    if !actions(&data["author"]) || commit.len() != 40 || !commit.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(invalid());
    }
    let name = format!("Prometheus_{tag}_x64-setup.exe");
    let mut assets = data["assets"].as_array().ok_or_else(invalid)?.iter().filter(|a| a["name"] == name);
    let asset = assets.next().ok_or_else(invalid)?;
    let size = asset["size"].as_u64().ok_or_else(invalid)?;
    let digest = asset["digest"].as_str().and_then(|s| s.strip_prefix("sha256:")).ok_or_else(invalid)?;
    if assets.next().is_some() || !actions(&asset["uploader"]) || asset["state"] != "uploaded"
        || !(1..=MAX_SIZE).contains(&size) || digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit())
        || asset["browser_download_url"] != format!("{DOWNLOAD}/v{tag}/{name}") {
        return Err(invalid());
    }
    Ok(Some(Release { version: tag.into(), size, commit: commit.into(), digest: digest.into() }))
}

fn client() -> Result<Client> {
    Client::builder().user_agent("Prometheus-Updater").https_only(true).connect_timeout(Duration::from_secs(12))
        .redirect(redirect::Policy::custom(|step| {
            let from = step.previous().first().and_then(|u| u.host_str());
            let to = step.url();
            if step.previous().len() <= 2 && from == Some("github.com") && to.scheme() == "https"
                && to.port().is_none() && to.host_str() == Some("release-assets.githubusercontent.com") {
                step.follow()
            } else {
                step.stop()
            }
        })).build().map_err(network)
}

async fn get(c: &Client, path: &str) -> Result<Value> {
    let mut response = c.get(format!("{API}/{path}")).timeout(Duration::from_secs(25)).send().await.map_err(network)?;
    if !response.status().is_success() { return Err(Problem::new("update_network")); }
    let mut bytes = vec![];
    while let Some(chunk) = response.chunk().await.map_err(network)? {
        if bytes.len() + chunk.len() > 2 * 1024 * 1024 { return Err(invalid()); }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| invalid())
}

pub async fn check() -> Result<Option<Release>> {
    release(&get(&client()?, "releases/latest").await?, CURRENT)
}

impl Release {
    fn run(&self, data: &Value) -> Result<u64> {
        data["workflow_runs"].as_array().ok_or_else(invalid)?.iter()
            .find(|r| r["path"] == ".github/workflows/release.yml" && r["head_branch"] == "main"
                && r["event"] == "workflow_dispatch" && r["head_sha"] == self.commit && r["conclusion"] == "success")
            .and_then(|r| r["id"].as_u64()).ok_or_else(invalid)
    }

    fn published(&self, jobs: &Value) -> bool {
        let expected = format!("Publish v{} SHA256 {}", self.version, self.digest);
        jobs["jobs"].as_array().is_some_and(|jobs| jobs.iter().any(|j| j["name"] == expected && j["conclusion"] == "success"))
    }

    fn verified(&self, received: u64, hash: Sha256) -> Result<()> {
        if received != self.size || hex(&hash.finalize()) != self.digest { return Err(invalid()); }
        Ok(())
    }

    /// The release job records the Windows build's hash separately from the mutable release asset.
    /// No OAuth token, local paths, model information or chat content goes in these requests.
    pub async fn download(&self, cache: &Path) -> Result<Installer> {
        let c = client()?;
        if release(&get(&c, "releases/latest").await?, CURRENT)?.as_ref() != Some(self) { return Err(invalid()); }
        let runs = format!("actions/workflows/release.yml/runs?head_sha={}&event=workflow_dispatch&branch=main&status=success", self.commit);
        let id = self.run(&get(&c, &runs).await?)?;
        if !self.published(&get(&c, &format!("actions/runs/{id}/jobs")).await?) { return Err(invalid()); }

        let url = format!("{DOWNLOAD}/v{0}/Prometheus_{0}_x64-setup.exe", self.version);
        let mut response = c.get(url).timeout(Duration::from_secs(300)).send().await.map_err(network)?;
        if response.status() != reqwest::StatusCode::OK { return Err(Problem::new("update_network")); }
        std::fs::create_dir_all(cache)?;
        let dir = tempfile::Builder::new().prefix("update-").tempdir_in(cache)?;
        let path = dir.path().join("Prometheus-setup.exe");
        let mut out = std::fs::File::create_new(&path)?;
        let mut hash = Sha256::new();
        let mut received = 0;
        while let Some(chunk) = response.chunk().await.map_err(network)? {
            received += chunk.len() as u64;
            if received > self.size { return Err(invalid()); }
            out.write_all(&chunk)?;
            hash.update(&chunk);
        }
        self.verified(received, hash)?;
        out.sync_all()?;
        Ok(Installer { _folder: dir })
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub struct Installer {
    _folder: tempfile::TempDir,
}

/// A running Windows installer cannot delete itself. Clean only our setup file at next startup.
pub fn clean(cache: &Path) {
    for entry in std::fs::read_dir(cache).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with("update-") && entry.file_type().is_ok_and(|t| t.is_dir()) {
            let _ = std::fs::remove_file(entry.path().join("Prometheus-setup.exe"));
            let _ = std::fs::remove_dir(entry.path());
        }
    }
}

impl Installer {
    /// Recheck the file under a Windows lock after backup, then start the interactive wizard.
    #[cfg(not(windows))]
    pub fn launch(self, _: &Release) -> Result<()> {
        Err(Problem::new("update_launch"))
    }

    #[cfg(windows)]
    pub fn launch(self, release: &Release) -> Result<()> {
        use std::os::windows::fs::OpenOptionsExt;
        use std::io::Read;
        let path = self._folder.path().join("Prometheus-setup.exe");
        let mut file = std::fs::OpenOptions::new().read(true).share_mode(1).open(&path)?;
        let mut hash = Sha256::new();
        let mut buf = [0; 65536];
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 { break; }
            hash.update(&buf[..n]);
        }
        release.verified(file.metadata()?.len(), hash)?;
        std::process::Command::new(&path).arg("/UPDATE").current_dir(self._folder.path()).spawn()
            .map_err(|_| Problem::new("update_launch"))?;
        // Windows holds the executable open while the wizard runs.
        let _ = self._folder.keep();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn metadata() -> Value {
        let bot = json!({"login": "github-actions[bot]", "id": ACTIONS});
        let digest = hex(&Sha256::digest(b"abc"));
        json!({
            "author": bot, "tag_name":"v1.10.0", "target_commitish":"a".repeat(40),
            "draft":false, "prerelease":false,
            "assets":[{"state":"uploaded","size":3,"name":"Prometheus_1.10.0_x64-setup.exe",
                "uploader":bot, "digest":format!("sha256:{digest}"),
                "browser_download_url":format!("{DOWNLOAD}/v1.10.0/Prometheus_1.10.0_x64-setup.exe")}]
        })
    }

    #[test]
    fn only_a_newer_stable_release_from_actions_is_offered() {
        let data = metadata();
        let new = |v: &Value| release(v, "1.9.9");
        let offer = new(&data).unwrap().unwrap();
        assert_eq!(serde_json::to_value(offer).unwrap(), json!({"version":"1.10.0","size":3}));
        assert_eq!(release(&data, "1.10.0").unwrap(), None);
        assert_eq!(release(&data, "2.0.0").unwrap(), None);
        for (path, value) in [
            ("/tag_name",json!("v1.11.0-beta")), ("/tag_name",json!("v01.10.0")), ("/draft",json!(true)),
            ("/prerelease",json!(true)), ("/author/id",json!(0)), ("/assets/0/uploader/id",json!(0)),
            ("/assets/0/size",json!(MAX_SIZE + 1)), ("/assets/0/browser_download_url",json!("https://example.com")),
            ("/assets/0/digest",Value::Null), ("/assets/0/name",json!("other.exe"))
        ] {
            let mut bad = data.clone();
            *bad.pointer_mut(path).unwrap() = value;
            assert_eq!(new(&bad).unwrap_err(), invalid(), "{path}");
        }
    }

    #[test]
    fn release_job_and_download_must_agree() {
        let offer = release(&metadata(), "1.0.0").unwrap().unwrap();
        let mut runs = json!({"workflow_runs":[{"id":42,"head_branch":"main","head_sha":offer.commit,
            "path":".github/workflows/release.yml","event":"workflow_dispatch","conclusion":"success"}]});
        assert_eq!(offer.run(&runs), Ok(42));
        runs["workflow_runs"][0]["head_branch"] = json!("other");
        assert_eq!(offer.run(&runs), Err(invalid()));
        let mut jobs = json!({"jobs":[{"name": format!("Publish v1.10.0 SHA256 {}",offer.digest), "conclusion":"success"}]});
        assert!(offer.published(&jobs));
        jobs["jobs"][0]["name"] = json!("Publish v1.10.0 SHA256 wrong");
        assert!(!offer.published(&jobs));
        assert!(offer.verified(3, Sha256::new().chain_update(b"abc")).is_ok());
        assert!(offer.verified(3, Sha256::new().chain_update(b"abd")).is_err());
        assert!(offer.verified(2, Sha256::new().chain_update(b"abc")).is_err());
    }
}

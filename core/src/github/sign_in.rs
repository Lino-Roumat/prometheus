//! Signing in: the person types a short code on GitHub, and GitHub hands this app a key for the repositories
//! they chose. The key lasts a few hours and is exchanged for a new one by itself.

use super::Site;
use crate::problem::{Problem, Result};
use crate::secrets::Secrets;
use crate::store::now;
use crate::wire::http;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::{sleep, Instant};
use tokio_util::sync::CancellationToken;

/// Its name in the password store.
const KEY: &str = "github";
const LIMIT: Duration = Duration::from_secs(30);
/// A key this close to its end is exchanged first, so it can't end in the middle of something.
const EARLY: i64 = 10 * 60 * 1000;

#[derive(Serialize, Deserialize)]
struct Keys {
    access: String,
    /// Gets the next key. Works once.
    refresh: Option<String>,
    until: Option<i64>,
}

/// What the person types on GitHub, and where.
#[derive(Serialize, Clone, Debug)]
pub struct Code {
    pub code: String,
    pub url: String,
}

#[derive(Clone)]
struct Asked {
    device: String,
    pause: Duration,
    until: Instant,
    stop: CancellationToken,
}

pub struct SignIn {
    site: Site,
    secrets: Arc<dyn Secrets>,
    asked: Mutex<Option<Asked>>,
    /// Two exchanges at once would spoil each other.
    one: tokio::sync::Mutex<()>,
}

impl SignIn {
    pub fn new(site: Site, secrets: Arc<dyn Secrets>) -> SignIn {
        SignIn { site, secrets, asked: Mutex::default(), one: Default::default() }
    }

    fn keys(&self) -> Result<Option<Keys>> {
        Ok(self.secrets.get(KEY)?.and_then(|k| serde_json::from_str(&k).ok()))
    }

    pub fn has_key(&self) -> bool {
        self.keys().is_ok_and(|k| k.is_some())
    }

    async fn post(&self, path: &str, form: &[(&str, &str)]) -> Result<Value> {
        let url = format!("{}{path}", self.site.web);
        let sent = http::client(&url, Some(LIMIT))?.post(&url).header("accept", "application/json").header("user-agent", super::AGENT).form(form).send().await;
        let reply = sent.map_err(super::silent)?;
        let status = reply.status();
        let text = reply.text().await.map_err(super::silent)?;
        // refusals come in the same form, some with status 200
        match serde_json::from_str::<Value>(&text) {
            Ok(v) if status.is_success() || v["error"].is_string() => Ok(v),
            _ => Err(http::explain(status, &text).app("GitHub")),
        }
    }

    pub async fn begin(&self) -> Result<Code> {
        self.cancel();
        let v = self.post("/login/device/code", &[("client_id", &self.site.client)]).await?;
        if v["error"].is_string() {
            // codes are turned off for this app at GitHub, or it is gone there
            return Err(Problem::new("github_app").detail(v["error_description"].as_str().unwrap_or("")));
        }
        let word = |name: &str| v[name].as_str().map(String::from).ok_or_else(|| Problem::new("github_trouble"));
        let seconds = |name: &str, or: u64| Duration::from_secs(v[name].as_u64().unwrap_or(or));
        let (device, code) = (word("device_code")?, Code { code: word("user_code")?, url: word("verification_uri")? });
        let asked = Asked { device, pause: seconds("interval", 5), until: Instant::now() + seconds("expires_in", 900), stop: CancellationToken::new() };
        *self.asked.lock().unwrap() = Some(asked);
        Ok(code)
    }

    /// The person closed the window with the code.
    pub fn cancel(&self) {
        if let Some(a) = self.asked.lock().unwrap().take() {
            a.stop.cancel();
        }
    }

    /// Waits until the person typed the code, then keeps the key.
    pub async fn wait(&self) -> Result<()> {
        let mut a = self.asked.lock().unwrap().clone().ok_or_else(|| Problem::new("github_code_old"))?;
        let form = [("client_id", self.site.client.as_str()), ("device_code", &a.device.clone()), ("grant_type", "urn:ietf:params:oauth:grant-type:device_code")];
        while Instant::now() < a.until {
            tokio::select! {
                _ = sleep(a.pause) => {}
                _ = a.stop.cancelled() => return Err(Problem::new("stopped")),
            }
            let v = match self.post("/login/oauth/access_token", &form).await {
                // the connection may be away for a moment while the person types
                Err(p) if p.code == "unreachable" => continue,
                v => v?,
            };
            match v["error"].as_str() {
                None => {
                    // closed at the very moment it came
                    if a.stop.is_cancelled() {
                        return Err(Problem::new("stopped"));
                    }
                    let _one = self.one.lock().await;
                    return self.keep(&v);
                }
                Some("authorization_pending") => {}
                Some("slow_down") => a.pause = v["interval"].as_u64().map_or(a.pause + Duration::from_secs(5), Duration::from_secs),
                Some("access_denied") => return Err(Problem::new("github_denied")),
                Some("expired_token") => break,
                Some(e) => return Err(Problem::new("github_trouble").detail(v["error_description"].as_str().unwrap_or(e))),
            }
        }
        Err(Problem::new("github_code_old"))
    }

    fn keep(&self, v: &Value) -> Result<()> {
        let access = v["access_token"].as_str().ok_or_else(|| Problem::new("github_trouble"))?;
        let keys = Keys { access: access.into(), refresh: v["refresh_token"].as_str().map(String::from), until: v["expires_in"].as_i64().map(|s| now() + s * 1000) };
        self.secrets.set(KEY, &serde_json::to_string(&keys)?)
    }

    pub fn forget(&self) -> Result<()> {
        self.cancel();
        self.secrets.remove(KEY)
    }

    /// A key that works. `refused` is one GitHub no longer took.
    pub async fn key(&self, refused: Option<&str>) -> Result<String> {
        let _one = self.one.lock().await;
        let keys = self.keys()?.ok_or_else(|| Problem::new("github_not_connected"))?;
        let ended = keys.until.is_some_and(|u| u - EARLY < now());
        if !ended && refused != Some(keys.access.as_str()) {
            return Ok(keys.access);
        }
        let again = || Problem::new("github_signed_out");
        let refresh = keys.refresh.ok_or_else(again)?;
        let form = [("client_id", self.site.client.as_str()), ("grant_type", "refresh_token"), ("refresh_token", refresh.as_str())];
        let v = self.post("/login/oauth/access_token", &form).await.map_err(|p| p.hide(Some(&refresh)))?;
        if v["error"].is_string() {
            // it ended after half a year, or the person took it back on GitHub
            self.secrets.remove(KEY)?;
            return Err(again());
        }
        self.keep(&v)?;
        Ok(self.keys()?.ok_or_else(again)?.access)
    }
}

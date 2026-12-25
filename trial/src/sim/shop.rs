//! The place that publishes new versions of Prometheus.

use async_trait::async_trait;
use prometheus_core::problem::Problem;
use prometheus_core::update::{Release, Source};
use std::path::Path;
use std::time::Duration;

/// Has one newer Prometheus, 99.0.0, or none. Its installer is only words, so it never starts.
pub struct Shop(pub bool);

#[async_trait]
impl Source for Shop {
    async fn latest(&self) -> Result<Option<Release>, Problem> {
        let digest = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
        Ok(self.0.then(|| Release { version: "99.0.0".into(), size: 5, commit: "a".repeat(40), digest: digest.into() }))
    }

    async fn fetch(&self, _: &Release, to: &Path, got: &(dyn Fn(u64) + Send + Sync)) -> Result<(), Problem> {
        got(2);
        // long enough to see it
        tokio::time::sleep(Duration::from_millis(800)).await;
        Ok(std::fs::write(to, "hello")?)
    }
}

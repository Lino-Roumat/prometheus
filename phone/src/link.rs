//! How far phones can get, and the road that phones took before there was an app.

use async_trait::async_trait;
use prometheus_core::problem::Problem;
use serde::Serialize;

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Reach {
    #[default]
    Off,
    Starting,
    Ready,
    Trouble { problem: Problem },
}

/// The road of phones that were added in 1.6.0. New ones can't be added on it, and nothing of it starts
/// when there are none. See `tailscale.rs`; the tests have a pretend one.
#[async_trait]
pub trait OldRoad: Send + Sync {
    /// Makes the door at this port of the PC reachable and returns its address, such as
    /// "https://pc.name.ts.net:4747". Doing it again changes nothing.
    async fn up(&self, port: u16) -> Option<String>;
    async fn down(&self);
}

//! The private road between this PC and the person's phone. Prometheus doesn't build it itself:
//! see `tailscale.rs`. The tests have a pretend one.

use async_trait::async_trait;
use prometheus_core::problem::Problem;
use serde::Serialize;

/// How far a phone can get.
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Reach {
    #[default]
    Off,
    Starting,
    /// The program that makes the road isn't on this PC.
    Missing,
    /// It is, but nobody is signed in, or it was turned off.
    SignedOut,
    /// The person has to allow it once, on this page.
    Allow { url: String },
    /// Phones come in at this address, such as "https://pc.name.ts.net:4747".
    Ready { address: String },
    Trouble { problem: Problem },
}

#[async_trait]
pub trait Link: Send + Sync {
    /// Makes the door at this port of the PC reachable, or finds out why it isn't. `say` hears what
    /// the person has to do meanwhile. Doing it again changes nothing.
    async fn up(&self, port: u16, say: &(dyn Fn(Reach) + Send + Sync)) -> Reach;
    async fn down(&self);
}
